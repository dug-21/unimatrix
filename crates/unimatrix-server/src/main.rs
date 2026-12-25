//! Unimatrix knowledge engine entry point.

// vnc-034 Sub-wave 3: HTTP listener provisioning glue (cert/TLS + StoreResolver
// seam construction) lives in a sibling binary-crate module to keep main.rs
// focused and avoid growing it further.
mod http_provision;

use std::collections::HashSet;
use std::io::Read as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use clap::{Parser, Subcommand};
use rmcp::ServiceExt;
use sha2::{Digest, Sha256};
use unimatrix_adapt::{AdaptConfig, AdaptationService};
use unimatrix_core::async_wrappers::AsyncVectorStore;
use unimatrix_core::{CoreError, EmbedConfig, Store, VectorAdapter, VectorConfig, VectorIndex};
use unimatrix_embed::NliModel;
use unimatrix_engine::confidence::ConfidenceParams;
use unimatrix_observe::domain::{DomainPack, DomainPackRegistry};
use unimatrix_server::error::ServerError;
use unimatrix_server::infra::audit::AuditLog;
use unimatrix_server::infra::categories::CategoryAllowlist;
use unimatrix_server::infra::config::{
    ConfigProvenance, DomainPackConfig, SourceStatus, UnimatrixConfig, load_config,
    resolve_confidence_params, write_default_config_if_absent,
};
use unimatrix_server::infra::embed_handle::EmbedServiceHandle;
use unimatrix_server::infra::nli_handle::{NliConfig, NliServiceHandle};
use unimatrix_server::infra::pidfile;
use unimatrix_server::infra::rayon_pool::RayonPool;
use unimatrix_server::infra::registry::{AgentRegistry, Capability};
use unimatrix_server::infra::shutdown::{self, LifecycleHandles};
use unimatrix_server::infra::usage_dedup::UsageDedup;
use unimatrix_server::project;
use unimatrix_server::server::{PendingEntriesAnalysis, UnimatrixServer};
use unimatrix_server::uds_listener;

/// Timeout for waiting on a stale process to exit after SIGTERM.
/// Increased from 5s to 10s to accommodate heavier shutdown since vnc-006 (#92).
const STALE_PROCESS_TIMEOUT: Duration = Duration::from_secs(10);

/// Convert a TOML `DomainPackConfig` to a `DomainPack`.
///
/// The `rule_file` field is not yet implemented (W1-5 scope: built-in claude-code rules only).
/// External rule files will be supported in a follow-on feature.
fn domain_pack_from_config(cfg: &DomainPackConfig) -> DomainPack {
    DomainPack {
        source_domain: cfg.source_domain.clone(),
        event_types: cfg.event_types.clone(),
        categories: cfg.categories.clone(),
        rules: vec![], // External rule files not yet supported (W1-5 scope).
    }
}

/// crt-054 (ADR-002): validate `[transcript_signals]` LOUDLY then compile the
/// shared scanner ONCE from the validated, enabled patterns (config order).
/// Called on both server-construction paths before the registry is built.
/// Either failure aborts startup (no silent "no scanning" fallback, R-10).
fn build_signature_scanner(
    config: &UnimatrixConfig,
    config_path: &Path,
) -> Result<unimatrix_server::infra::transcript_activity::SignatureScanner, ServerError> {
    config
        .transcript_signals
        .validate(config_path)
        .map_err(|e| ServerError::Config(e.to_string()))?;
    unimatrix_server::infra::transcript_activity::SignatureScanner::compile(
        &config.transcript_signals.enabled_patterns(),
    )
    .map_err(|e| ServerError::Config(e.to_string()))
}

/// crt-054 Wave B startup precondition (ADR-010): Surface B (the activity fold's
/// survival across the crt-052 hold) requires the `HeldBufferScan` handle to be
/// wired into the registry. Fail LOUD now rather than silently read 0 at review.
/// Called on BOTH construction paths via this shared helper so neither path can
/// be left silently unguarded.
fn assert_wave_b_precondition(
    registry: &unimatrix_server::infra::session::SessionRegistry,
    config: &UnimatrixConfig,
) -> Result<(), ServerError> {
    if !registry.has_transcript_hold() {
        return Err(ServerError::Config(
            "crt-054 Wave B precondition: transcript hold (HeldBufferScan) is not wired into the \
             SessionRegistry; Surface B (activity fold) cannot survive to review"
                .to_string(),
        ));
    }
    // Re-affirm the hold is ON / non-disableable. crt-052 forbids
    // transcript_hold_max_sessions == 0 in RetentionConfig::validate(); this is
    // belt-and-suspenders so a regression bypassing that validate still fails
    // loud for Surface B's sake (NFR-7).
    if config.retention.transcript_hold_max_sessions == 0 {
        return Err(ServerError::Config(
            "crt-054 Wave B precondition: transcript_hold_max_sessions == 0 disables the hold; \
             Surface B (activity fold) would be purged before review"
                .to_string(),
        ));
    }
    Ok(())
}

/// vnc-046 Wave 4 (ADR-003, OQ-1): per-slug isolation probe.
///
/// Cheap `Arc` clones captured off each built `UnimatrixServer` in the pre-move
/// boot loop — WHILE this slug's resolved config is still in scope and BEFORE the
/// inputs move into `MultiProjectRouter::from_servers`. `assert_per_slug_isolation`
/// checks each probe against the BUILT resolver, so a wiring split (the write-path
/// instance != the read-path instance) fails LOUD at boot.
///
/// The literal ADR-003 signature (`&ProjectServerInput`) is impossible: the
/// `Arc::ptr_eq` convergence check needs the resolver, which does not exist until
/// `from_servers` has already consumed the inputs. This probe is the ratified
/// param-type refinement (OQ-1) — the `ptr_eq` handles are the same instances,
/// captured before the move and compared after the resolver exists.
#[derive(Clone)]
struct IsolationProbe {
    /// The slug this probe covers (route key).
    slug: unimatrix_server::http::ProjectSlug,
    /// The `SessionRegistry` instance the server holds — must be the SAME instance
    /// the resolver hands the write path (`Arc::ptr_eq` convergence, P1).
    session_registry: Arc<unimatrix_server::infra::session::SessionRegistry>,
    /// The pending-entries buffer the server holds (P1 convergence).
    pending: Arc<Mutex<PendingEntriesAnalysis>>,
    /// Whether the server's registry carried a wired transcript hold at capture
    /// time (F1/SR-03 pairing — registry-alone splits the purge gate).
    has_hold: bool,
    /// THIS slug's RESOLVED `transcript_hold_max_sessions` (the project-wins merge
    /// output, config.rs:4332) — the exact value the hold was built from
    /// (`slug_retention_config.transcript_hold_max_sessions`). Captured per-slug so
    /// the zero-check matches the constructed hold: a slug overlaying `0` while the
    /// global is non-zero must still fail loud (vnc-046 PR #936 Finding 1, #934).
    transcript_hold_max_sessions: usize,
    /// The per-slug enabled signal class names the server holds (P3 sentinel).
    signal_class_names: Arc<Vec<String>>,
    /// Whether THIS slug's resolved config declared `[transcript_signals]`. Derived
    /// from the config (independent of the server field) so the hollow-counts guard
    /// can catch "declared but empty" — the constructor default never overwritten.
    declares_signals: bool,
}

impl std::fmt::Debug for IsolationProbe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IsolationProbe")
            .field("slug", &self.slug)
            .field("has_hold", &self.has_hold)
            .field(
                "transcript_hold_max_sessions",
                &self.transcript_hold_max_sessions,
            )
            .field("declares_signals", &self.declares_signals)
            .field("signal_class_names", &self.signal_class_names)
            .finish_non_exhaustive()
    }
}

/// vnc-046 Wave 4 (ADR-003, FR-13, AC-08) Guard 1: per-slug isolation boot assertion.
///
/// Generalizes `assert_wave_b_precondition` from the single global registry to
/// EVERY built slug. Called once per slug AFTER the resolver is built; asserts the
/// write-path instance the resolver resolves IS the read-path instance the slug's
/// server holds (`Arc::ptr_eq` convergence, P1), the transcript hold is paired
/// (F1/SR-03), the service layer resolves (P2), and declared signal classes are
/// non-empty (P3 hollow-counts guard).
///
/// A REAL runtime check returning `Result<(), ServerError>` — NOT a `debug_assert`
/// (compiled out of release ⇒ zero coverage on the shipped cloud binary, SR-06/R-03)
/// — so any wiring split aborts daemon boot LOUD, before a single request, never a
/// silent read-zero at review. An `Err` from a `*_for` method here (after
/// `resolve_store` already succeeded upstream at boot) is a wiring contradiction
/// (R-14), reported with the slug + unwired field named.
fn assert_per_slug_isolation(
    probe: &IsolationProbe,
    resolver: &dyn unimatrix_server::http::StoreResolver,
) -> Result<(), ServerError> {
    use unimatrix_server::http::ProjectKey;

    let slug = &probe.slug;
    let key = ProjectKey::Slug(slug.clone());

    // P1 convergence — the resolver returns the SAME registry instance the server
    // holds (write path == read path). This is a boot check on real handles.
    let reg = resolver.registry_for(&key).map_err(|_| {
        ServerError::Config(format!(
            "slug {slug}: registry_for failed at boot — per-slug wiring contradiction"
        ))
    })?;
    if !Arc::ptr_eq(&reg, &probe.session_registry) {
        return Err(ServerError::Config(format!(
            "slug {slug}: session_registry not converged (write path resolves a \
             different instance than the read path holds)"
        )));
    }
    let pend = resolver.pending_for(&key).map_err(|_| {
        ServerError::Config(format!(
            "slug {slug}: pending_for failed at boot — per-slug wiring contradiction"
        ))
    })?;
    if !Arc::ptr_eq(&pend, &probe.pending) {
        return Err(ServerError::Config(format!(
            "slug {slug}: pending_entries_analysis not converged (write != read instance)"
        )));
    }

    // P1 pairing (F1/SR-03) — the registry carried a wired transcript hold, so the
    // purge gate cannot split (registry-alone ⇒ held buffers never purge ⇒
    // unbounded memory). Inlines assert_wave_b_precondition's logic per-slug
    // (generalize, do not duplicate — the global helper stays for the daemon/stdio
    // path).
    if !probe.has_hold {
        return Err(ServerError::Config(format!(
            "slug {slug}: transcript_hold not wired into session_registry \
             (purge gate would split; held buffers never purge)"
        )));
    }
    // Read THIS slug's RESOLVED value (captured off the same config the hold was
    // built from), NOT the global config: `transcript_hold_max_sessions` is
    // per-slug overlayable (project-wins, config.rs:4332), so a slug that overlays
    // `0` while the global is non-zero would otherwise EVADE this loud-abort
    // (vnc-046 PR #936 Finding 1, #934).
    if probe.transcript_hold_max_sessions == 0 {
        return Err(ServerError::Config(format!(
            "slug {slug}: transcript_hold_max_sessions == 0 disables the hold \
             (Surface B activity fold would be purged before review)"
        )));
    }

    // P2 convergence — the service layer resolves for this slug (reachable = wired
    // to the same store handle the server dispatches against).
    resolver.services_for(&key).map_err(|_| {
        ServerError::Config(format!(
            "slug {slug}: services_for failed at boot — per-slug wiring contradiction"
        ))
    })?;

    // P3 sentinel (hollow-counts guard) — when THIS slug's config declared
    // `[transcript_signals]`, the snapshot class names MUST be non-empty; an empty
    // vec is the `UnimatrixServer::new` default that was never overwritten (the
    // `signal_class_counts_json == "{}"` symptom, #930). `store_config` /
    // `inference_config` have no clean runtime sentinel ⇒ covered by Guard 2 (the
    // field census) + the wiring-pin unit (documented AC-06 exception, R-04).
    if probe.declares_signals && probe.signal_class_names.is_empty() {
        return Err(ServerError::Config(format!(
            "slug {slug}: transcript_signal_class_names empty despite declared \
             [transcript_signals] (constructor default never overwritten)"
        )));
    }

    Ok(())
}

/// #783 defense-in-depth: refuse to boot when `[[projects]]` declares routable
/// slugs but the HTTP transport is disabled.
///
/// Registered projects are ONLY reachable over the HTTP per-slug resolver
/// (vnc-038 ADR-006: local STDIO/UDS keep a direct path-hash store binding and
/// never enter the resolver). With HTTP off, declared slugs are inert and client
/// writes silently land in the path-hash store instead of the per-slug store — a
/// catastrophic, unrollbackable misroute (vnc-034 ADR-004 SR-06). Failing loud at
/// boot makes that misconfiguration impossible to hit silently.
///
/// Pure predicate (takes the resolved `http_enabled` flag and slug count, not the
/// env var) so it is unit-testable without booting — mirrors the config.rs
/// pure-function idiom. The env override precedence is ALREADY applied inside
/// `load_config` (config.rs step 3c); callers pass the resolved `config.http.enabled`.
///
/// Returns `Err` ONLY for the (HTTP-off + slugs-present) quadrant. The legitimate
/// local single-project install (empty `[[projects]]` + HTTP off) returns `Ok`.
fn require_http_for_projects(http_enabled: bool, slug_count: usize) -> Result<(), String> {
    if !http_enabled && slug_count > 0 {
        return Err(format!(
            "{slug_count} project slug(s) are declared in `[[projects]]` but the HTTP \
             transport is disabled. Registered projects are reachable ONLY over HTTP; with \
             HTTP off they are inert and writes misroute to the path-hash store. Remedy: \
             enable HTTP (set `[http] enabled = true` in config.toml, or \
             `UNIMATRIX_HTTP_ENABLED=true`), or de-register the projects."
        ));
    }
    Ok(())
}

/// Unimatrix knowledge engine.
#[derive(Parser)]
#[command(name = "unimatrix", about = "Unimatrix knowledge engine")]
struct Cli {
    /// Override project root directory.
    #[arg(long)]
    project_dir: Option<PathBuf>,

    /// Enable verbose logging.
    #[arg(long, short)]
    verbose: bool,

    /// Internal flag: set by run_daemon_launcher when spawning the daemon child.
    ///
    /// When present, main() calls prepare_daemon_child() (setsid) before entering
    /// the tokio runtime. Not intended for direct user invocation (R-17 / RV-03).
    #[arg(long, hide = true)]
    daemon_child: bool,

    /// Subcommand (hook, serve, stop, version, model-download, or none for bridge mode).
    #[command(subcommand)]
    command: Option<Command>,
}

/// Subcommands for the unimatrix binary.
#[derive(Debug, Subcommand)]
enum Command {
    /// Handle a Claude Code lifecycle hook event.
    ///
    /// Reads JSON from stdin, connects to the running server via UDS,
    /// and dispatches the event. No tokio runtime is initialized.
    Hook {
        /// The hook event name (e.g., SessionStart, Stop, Ping).
        event: String,

        /// Originating LLM provider. Use "gemini-cli" for Gemini CLI hooks,
        /// "codex-cli" for Codex CLI hooks. Omit for Claude Code (default).
        /// When absent, provider is inferred from the event name (vnc-013, ADR-002).
        #[arg(long)]
        provider: Option<String>,

        /// Backend model identity for this event, as "<providerID>/<modelID>"
        /// (e.g. "ollama/qwen3-coder"). Threaded to ImplantEvent.model_id and
        /// persisted at ingest. Validated against the carrier charset; an invalid
        /// or absent value yields None (vnc-049 C2, ADR-002, R-15).
        #[arg(long)]
        model: Option<String>,
    },

    /// Export the knowledge base to JSONL format.
    ///
    /// Reads the database directly (no running server required) and writes
    /// all long-term knowledge to a portable JSONL file. Synchronous path,
    /// no tokio runtime.
    Export {
        /// Output file path. Defaults to stdout.
        #[arg(short, long)]
        output: Option<PathBuf>,

        /// Back up a named per-slug project store ({base}/<slug>/unimatrix.db), the
        /// store the running daemon uses — not the CLI's path-hash store. The base is
        /// derived from --project-dir; the in-container invocation (HOME=/data) is the
        /// expected posture. `--slug` names a store DIR under the base, not a registered
        /// [[projects]] entry.
        #[arg(long)]
        slug: Option<String>,

        /// Exclude quarantined entries (status=3) and their dependents from export.
        /// Produces a clean snapshot. Requires --confirm.
        #[arg(long)]
        skip_quarantined: bool,

        /// Confirm intent to produce a filtered (non-exact) export.
        /// Required with --skip-quarantined. Silently ignored otherwise.
        #[arg(long)]
        confirm: bool,
    },

    /// Import a knowledge base from a JSONL export file.
    ///
    /// Reads a nan-001 export dump, restores all 8 tables via direct SQL,
    /// re-embeds entries with the current ONNX model, and builds a fresh
    /// HNSW vector index. Synchronous path, no tokio runtime.
    Import {
        /// Input JSONL file path (required).
        #[arg(short, long)]
        input: PathBuf,

        /// Restore into a named per-slug project store ({base}/<slug>/unimatrix.db) and
        /// rebuild its vector index. The base is derived from --project-dir; run
        /// in-container (HOME=/data). `--slug` names a store DIR under the base, not a
        /// registered [[projects]] entry. Canonical restore sequence:
        /// `project register <slug>` -> stop -> import --slug -> start
        /// (see README "Restore a per-slug project").
        #[arg(long)]
        slug: Option<String>,

        /// Skip content hash and chain integrity validation.
        #[arg(long)]
        skip_hash_validation: bool,

        /// Drop all existing data before import.
        #[arg(long)]
        force: bool,
    },

    /// Print version and exit.
    ///
    /// When `--project-dir` is provided, also ensures the data directory and
    /// database exist and writes a default config.toml if absent.
    ///
    /// Use `--force` to overwrite an existing config.toml with the annotated defaults.
    ///
    /// Synchronous path, no tokio runtime.
    Version {
        /// Overwrite an existing config.toml with the annotated defaults.
        #[arg(long)]
        force: bool,
    },

    /// Download the ONNX model to cache.
    ///
    /// With no flags: downloads the embedding model (existing behavior).
    /// With --nli: downloads the NLI cross-encoder model.
    /// With --nli --nli-model <name>: downloads the specified NLI model variant.
    /// Outputs the SHA-256 hash of the downloaded NLI ONNX file to stdout so the
    /// operator can pin it in config.toml under nli_model_sha256.
    ///
    /// Synchronous path, no tokio runtime.
    ModelDownload {
        /// Download the NLI cross-encoder model.
        ///
        /// When absent: download embedding model only (unchanged existing behavior).
        #[arg(long)]
        nli: bool,

        /// NLI model variant to download. Valid values: "minilm2", "minilm2-q8", "deberta", "deberta-q8".
        ///
        /// Only valid with --nli. Defaults to "minilm2-q8" when --nli is given without --nli-model.
        #[arg(long, requires = "nli")]
        nli_model: Option<String>,
    },

    /// Start the MCP server in daemon, foreground, or stdio mode.
    ///
    /// `--daemon`: detach to background; use bridge mode (no args) for normal operation.
    /// `--foreground`: run as PID 1 foreground process (container mode).
    /// `--stdio`: run in foreground stdio mode (pre-vnc-005 behavior; for development).
    Serve {
        /// Run as a detached background daemon.
        #[arg(long)]
        daemon: bool,

        /// Run in foreground stdio mode (pre-vnc-005 default behavior).
        #[arg(long)]
        stdio: bool,

        /// Run as PID 1 foreground process (container mode).
        /// Identical to daemon but without fork/setsid.
        #[arg(long, conflicts_with_all = ["daemon", "stdio"])]
        foreground: bool,
    },

    /// Verify cross-version hash chain integrity of the project database.
    ///
    /// Opens the database READ-ONLY (no running server required), recomputes each
    /// entry's content hash, and verifies every populated correction-chain link
    /// against its `supersedes` predecessor. Prints a report naming any offending
    /// entry id. Exit 0 = clean, non-zero = break found. Synchronous path, no
    /// tokio runtime at the call site (the handler owns its runtime). (nxs-014)
    Verify {},

    /// Check daemon liveness via UDS socket connect.
    ///
    /// Resolves ProjectPaths and attempts to connect to the MCP UDS socket.
    /// Exit 0 = healthy, exit 1 = unhealthy. Synchronous path, no tokio runtime.
    /// Used by Docker HEALTHCHECK directive (nan-014, ADR-003).
    Health,

    /// Issue a per-project client connection bundle, or manage a project's
    /// tokens (vnc-038 C1, vnc-050 ADR-005).
    ClientBundle(unimatrix_server::client_bundle::ClientBundleArgs),

    /// Replace the host token with a new random one.
    ///
    /// The host token ({data_dir}/token) is an operator credential for every
    /// project; the server refuses it unless legacy_token_enabled = true. The
    /// previous value stops working on the next request, without a restart.
    /// Scoped tokens are not affected. Never prints the token.
    RotateHostToken,

    /// Stop the running background daemon.
    ///
    /// Sends SIGTERM to the daemon (reads PID file) and waits up to 15 seconds
    /// for the process to exit. Synchronous path, no tokio runtime.
    ///
    /// Exit codes: 0 = stopped, 1 = no daemon / stale PID, 2 = timeout.
    Stop,

    /// Take a full-fidelity snapshot of the active database using VACUUM INTO.
    ///
    /// The snapshot is a self-contained SQLite file containing ALL tables.
    /// It is the input to `unimatrix eval scenarios` and `unimatrix eval run`.
    ///
    /// WARNING: The snapshot contains all database content including agent_id,
    /// session_id, and query history. Do not commit snapshots to version control
    /// or share outside your development environment. (NFR-07)
    ///
    /// The snapshot can be taken while the daemon is running. WAL-mode SQLite
    /// guarantees isolation: VACUUM INTO reads a consistent point-in-time snapshot.
    ///
    /// Synchronous path (pre-tokio). Uses block_export_sync internally for async sqlx.
    Snapshot {
        /// Output file path for the snapshot SQLite file (required).
        #[arg(long)]
        out: PathBuf,
    },

    /// Project lifecycle (vnc-034 Wave 2, FR-C4): register / list / delete.
    ///
    /// `register <slug>` creates the per-slug store (own DB, vector, hash chain,
    /// analytics under `/data/.unimatrix/{slug}/`); `list` enumerates registered
    /// slugs; `delete <slug>` de-registers (data preserved) and `delete <slug>
    /// --purge --confirm <slug>` destroys the on-disk store + hash chain. Operator-
    /// only — a client NEVER auto-creates a project (C5 / ADR-004).
    ///
    /// Synchronous path (pre-tokio, C-10) — like `health`/`version`/`client-bundle`.
    /// Async `Store::open` is bridged via a current-thread runtime internally.
    Project {
        /// Project lifecycle subcommand (register, list, delete).
        #[command(subcommand)]
        command: unimatrix_server::projects::ProjectCommand,
    },

    /// Offline evaluation harness for Unimatrix intelligence changes.
    ///
    /// Subcommands: scenarios, run, report
    ///
    /// Use `unimatrix snapshot` first to produce a snapshot database, then:
    ///   unimatrix eval scenarios --db snap.db --out scenarios.jsonl
    ///   unimatrix eval run --db snap.db --scenarios scenarios.jsonl --configs a.toml --out results/
    ///   unimatrix eval report --results results/ --out report.md
    ///
    /// Memory note: each profile in `eval run` loads a separate vector index.
    /// For large snapshots (50k entries) with multiple profiles, ensure adequate RAM.
    /// Recommended: <= 2 candidate profiles on machines with 8 GB RAM.
    ///
    /// Synchronous path (pre-tokio). Async work uses block_export_sync internally.
    Eval {
        /// Eval subcommand (scenarios, run, report).
        #[command(subcommand)]
        command: unimatrix_server::eval::EvalCommand,
    },
}

/// Entry point: branches between sync subcommands and async paths.
///
/// ## Dispatch ordering (C-10)
///
/// 1. Hook and other sync subcommands dispatched FIRST — before any Tokio runtime.
/// 2. Stop dispatched SECOND — synchronous, no Tokio.
/// 3. daemon_child flag handled THIRD — setsid() before any runtime init (C-01).
/// 4. All async paths (serve --daemon child, serve --stdio, bridge) enter Tokio last.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Install panic hook that logs to stderr before aborting (vnc-010).
    // Without this, panics in background tasks are swallowed silently.
    std::panic::set_hook(Box::new(|info| {
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown panic payload".to_string()
        };
        let location = info
            .location()
            .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        // #1028: never panic inside the panic hook (closed stderr => EPIPE => abort).
        let _ = writeln!(std::io::stderr(), "PANIC at {location}: {payload}");
    }));

    let cli = Cli::parse();

    // C-10: Sync subcommands MUST be dispatched before any Tokio runtime init.
    // The match below runs in declaration order; all sync paths return here.
    match cli.command {
        Some(Command::Hook {
            event,
            provider,
            model,
        }) => {
            // Sync path: NO tokio, NO tracing init, NO database open
            // Minimal startup for <50ms budget
            unimatrix_server::uds::hook::run(event, provider, model, cli.project_dir)
        }
        Some(Command::Export {
            output,
            slug,
            skip_quarantined,
            confirm,
        }) => {
            // Sync path: NO tokio, like Hook
            unimatrix_server::export::run_export(
                cli.project_dir.as_deref(),
                output.as_deref(),
                // vnc-048: raw `--slug` forwarded untouched; validation happens
                // downstream at the funnel's validate_slug edge (Component 1).
                slug.as_deref(),
                skip_quarantined,
                confirm,
            )
        }
        Some(Command::Import {
            input,
            slug,
            skip_hash_validation,
            force,
        }) => {
            // Sync path: NO tokio, like Hook and Export
            unimatrix_server::import::run_import(
                cli.project_dir.as_deref(),
                &input,
                // vnc-048: raw `--slug` forwarded untouched; validated downstream.
                slug.as_deref(),
                skip_hash_validation,
                force,
            )
        }
        Some(Command::Verify {}) => {
            // Sync path: NO tokio at the call site, like Hook/Export/Import. The
            // handler owns its runtime internally. run_verify returns Err on a
            // non-clean report; main()'s Result→exit mapping prints it and exits
            // non-zero. Exit 0 on Ok (clean corpus). (nxs-014, AC-09)
            unimatrix_server::verify::run_verify(cli.project_dir.as_deref())
        }
        Some(Command::Version { force }) => {
            // Sync path: NO tokio
            handle_version(cli.project_dir, force)
        }
        Some(Command::ModelDownload { nli, nli_model }) => {
            // Sync path: NO tokio
            handle_model_download(nli, nli_model)
        }
        Some(Command::Health) => {
            // Sync path: NO tokio (ADR-003).
            // run() returns 0 (healthy) or 1 (unhealthy); matches run_stop pattern.
            std::process::exit(unimatrix_server::health::run(cli.project_dir.as_deref()));
        }
        Some(Command::ClientBundle(args)) => {
            // Sync path: NO tokio (C-10, vnc-038 ADR-002). Like Health/Version,
            // dispatched before any runtime init. Validates <slug>, issues a token
            // bound to it, composes the per-slug URLs, and emits
            // the v:2 bundle (stdout = blob, stderr = url echo, token redacted —
            // ADR-008 / NFR-06).
            unimatrix_server::client_bundle::run_client_bundle(cli.project_dir, args)
                .map_err(Into::into)
        }
        Some(Command::RotateHostToken) => {
            // Sync path: NO tokio (C-10), like ClientBundle.
            unimatrix_server::http::run_rotate_host_token(cli.project_dir.as_deref())
                .map_err(Into::into)
        }
        Some(Command::Stop) => {
            // Sync path: NO tokio (ADR-006)
            // run_stop returns an exit code; we call std::process::exit here.
            let code = run_stop(cli.project_dir);
            std::process::exit(code);
        }
        Some(Command::Snapshot { out }) => {
            // Sync path: dispatched pre-tokio (C-09, C-10).
            // run_snapshot uses block_export_sync internally for async sqlx.
            unimatrix_server::snapshot::run_snapshot(cli.project_dir.as_deref(), &out)
        }
        Some(Command::Eval { command: eval_cmd }) => {
            // Sync path: dispatched pre-tokio (C-10, ADR-005).
            // run_eval_command uses block_export_sync internally for async subcommands.
            unimatrix_server::eval::run_eval_command(eval_cmd, cli.project_dir.as_deref())
        }
        Some(Command::Project { command }) => {
            // Sync path: NO tokio (C-10, vnc-034 Wave 2). Like Health/Version/
            // ClientBundle, dispatched before any runtime init. run_project_command
            // bridges the async Store::open via a current-thread runtime internally.
            unimatrix_server::projects::run_project_command(command, cli.project_dir)
                .map_err(Into::into)
        }
        Some(Command::Serve {
            foreground: true, ..
        }) => {
            // Foreground mode — direct tokio_main_daemon call (ADR-001).
            // No launcher, no child spawn, no setsid. PID 1 container mode.
            tokio_main_daemon(cli)
        }
        Some(Command::Serve { daemon: true, .. }) => {
            // Daemon path — launcher or child (ADR-001 / C-01).
            //
            // If --daemon-child is set: we are the spawned child process.
            //   C-01: prepare_daemon_child() (setsid) MUST be called before
            //   tokio_main_daemon() initializes the Tokio runtime.
            // If --daemon-child is NOT set: we are the launcher.
            //   Run synchronously: spawn child + poll socket.
            if cli.daemon_child {
                // C-01: setsid() before Tokio runtime init.
                unimatrix_server::infra::daemon::prepare_daemon_child()?;
                // Fall through to tokio_main_daemon below.
                tokio_main_daemon(cli)
            } else {
                // Launcher path: synchronous spawn + poll for socket.
                let paths = compute_paths_sync(&cli.project_dir)?;
                unimatrix_server::infra::daemon::run_daemon_launcher(&paths)?;
                Ok(())
            }
        }
        Some(Command::Serve { daemon: false, .. }) => {
            // Stdio mode: serve --stdio or bare `serve` with no flags.
            // Identical to pre-vnc-005 default behavior (R-12 regression gate).
            tokio_main_stdio(cli)
        }
        None => {
            // No subcommand: bridge mode (vnc-005 default invocation).
            // C-10: only reached after all sync dispatch arms above.
            if cli.daemon_child {
                // --daemon-child with no subcommand: should not happen in normal
                // operation but handle defensively — fall into daemon path.
                unimatrix_server::infra::daemon::prepare_daemon_child()?;
                return tokio_main_daemon(cli);
            }
            tokio_main_bridge(cli)
        }
    }
}

/// Resolve project paths synchronously without initializing any async runtime.
///
/// Used in the launcher path where only paths are needed (no server init).
fn compute_paths_sync(
    project_dir: &Option<PathBuf>,
) -> Result<unimatrix_engine::project::ProjectPaths, Box<dyn std::error::Error>> {
    project::ensure_data_directory(project_dir.as_deref(), None).map_err(|e| {
        Box::new(ServerError::ProjectInit(e.to_string())) as Box<dyn std::error::Error>
    })
}

/// Synchronous stop subcommand (no Tokio runtime).
///
/// Reads PID file, verifies the process via `is_unimatrix_process`, sends SIGTERM
/// via `terminate_and_wait`, and polls for exit.
///
/// ## Exit codes (ADR-006)
///
/// - 0: daemon stopped successfully
/// - 1: no daemon running, no PID file, or stale PID
/// - 2: daemon did not exit within 15-second timeout
fn run_stop(project_dir: Option<PathBuf>) -> i32 {
    // Step 1: Resolve project paths (same as hook path — synchronous).
    let paths = match project::ensure_data_directory(project_dir.as_deref(), None) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: failed to resolve project paths: {e}");
            return 1;
        }
    };

    // Step 2: Read PID file.
    let pid = match pidfile::read_pid_file(&paths.pid_path) {
        Some(p) => p,
        None => {
            eprintln!("no unimatrix daemon running for this project (no PID file)");
            return 1;
        }
    };

    // Step 3: Verify it is a unimatrix process.
    // On macOS/BSD: falls back to is_process_alive (no /proc — existing limitation).
    if !pidfile::is_unimatrix_process(pid) {
        eprintln!("stale PID file: process {pid} is not a unimatrix daemon (or has exited)",);
        return 1;
    }

    // Step 4: Send SIGTERM and wait (ADR-006: 15s to accommodate graceful shutdown).
    let stopped = pidfile::terminate_and_wait(pid, Duration::from_secs(15));

    // Step 5: Report result.
    if stopped {
        println!("unimatrix daemon stopped (PID {pid})");
        0 // exit code 0: daemon stopped
    } else {
        eprintln!("daemon (PID {pid}) did not stop within 15 seconds");
        2 // exit code 2: timeout (ADR-006 exit code specification)
    }
}

// ---------------------------------------------------------------------------
// Async entry points
// ---------------------------------------------------------------------------

/// Async entry point for daemon child mode (new in vnc-005).
///
/// Called after `prepare_daemon_child()` has run setsid(). Starts the full
/// MCP server stack with a UDS acceptor; waits for the daemon token (SIGTERM/SIGINT).
///
/// C-04: There is exactly ONE call to `graceful_shutdown` in this codebase,
/// reachable only from the daemon token cancellation path below.
#[tokio::main]
async fn tokio_main_daemon(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    // #638: Resolve project paths BEFORE tracing init so daemon-child mode can
    // open the log file explicitly rather than relying on inherited fd 2.
    // Foreground mode (cli.daemon_child == false) still uses stderr.
    let paths = project::ensure_data_directory(cli.project_dir.as_deref(), None)
        .map_err(|e| ServerError::ProjectInit(e.to_string()))?;

    // Initialize tracing.
    // RUST_LOG override: RUST_LOG=info,unimatrix_server::obs=debug enables UDS observation logs
    // To silence obs logs (default): RUST_LOG unset or RUST_LOG=info
    let default_level = if cli.verbose { "debug" } else { "info" };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .map(|f| f.add_directive("unimatrix=info".parse().unwrap()))
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_level));

    if cli.daemon_child {
        // #638: Daemon child — open log file explicitly with .with_ansi(false).
        // This eliminates dependence on the launcher's fd 2 redirect, which is
        // fragile on macOS with posix_spawn + setsid().
        // LineWriter ensures each log line is flushed immediately (crash safety).
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&paths.log_path)
        {
            Ok(file) => {
                let writer = std::sync::Mutex::new(std::io::LineWriter::new(file));
                tracing_subscriber::fmt()
                    .log_internal_errors(false)
                    .with_env_filter(filter)
                    .with_writer(writer)
                    .with_ansi(false)
                    .init();
            }
            Err(e) => {
                // MANDATORY FALLBACK: never exit silently because log file open
                // failed — critical for container deployments (nan-014 W2-1).
                eprintln!(
                    "WARNING: failed to open daemon log at {}: {e}; falling back to stderr",
                    paths.log_path.display()
                );
                tracing_subscriber::fmt()
                    .log_internal_errors(false)
                    .with_env_filter(filter)
                    .with_writer(std::io::stderr)
                    .with_ansi(false)
                    .init();
            }
        }
    } else {
        // Foreground mode (serve --foreground) — log to stderr unchanged.
        tracing_subscriber::fmt()
            .log_internal_errors(false)
            .with_env_filter(filter)
            .with_writer(std::io::stderr)
            .init();
    }

    tracing::info!("starting unimatrix daemon");

    tracing::info!(
        project_root = %paths.project_root.display(),
        project_hash = %paths.project_hash,
        data_dir = %paths.data_dir.display(),
        mcp_socket = %paths.mcp_socket_path.display(),
        "daemon project initialized"
    );

    // ── dsn-001 + #635: Load config, build allowlist, filter domain packs ──────
    // vnc-034 Wave 2: also surface the validated `[[projects]]` slugs for the
    // HTTP listener's `MultiProjectRouter` wiring.
    let (config, categories, observation_registry, project_slugs) =
        load_config_and_build_allowlist(&paths.data_dir)?;

    // #783 defense-in-depth: fail loud if projects are declared but HTTP is off.
    // `config.http.enabled` is the RESOLVED field — the UNIMATRIX_HTTP_ENABLED env
    // override precedence is already applied inside `load_config` (config.rs step
    // 3c), so we read the field and do NOT re-read the env var here.
    require_http_for_projects(config.http.enabled, project_slugs.len())
        .map_err(ServerError::Config)?;

    // Resolve ConfidenceParams from preset/weights.
    let confidence_params = Arc::new(resolve_confidence_params(&config).unwrap_or_else(|e| {
        tracing::warn!(error = %e, "confidence params resolution failed; using defaults");
        ConfidenceParams::default()
    }));

    // Extract concrete values for subsystem constructors.
    // None of these are stored as Arc<UnimatrixConfig> on any struct (ADR-002).
    let boosted_categories: HashSet<String> = config
        .knowledge
        .boosted_categories
        .iter()
        .cloned()
        .collect();
    let server_instructions: Option<String> = config.server.instructions.clone();
    let permissive: bool = config.agents.default_trust == "permissive";
    let session_caps: Vec<Capability> = config
        .agents
        .session_capabilities
        .iter()
        .filter_map(|s| match s.as_str() {
            "Read" => Some(Capability::Read),
            "Write" => Some(Capability::Write),
            "Search" => Some(Capability::Search),
            _ => None, // unreachable: validate_config guards this
        })
        .collect();
    // ── end dsn-001 config load ────────────────────────────────────────────────────

    // Handle stale PID file before attempting to open the database.
    match pidfile::handle_stale_pid_file(&paths.pid_path, STALE_PROCESS_TIMEOUT) {
        Ok(true) => {}
        Ok(false) => {
            tracing::warn!("stale process did not exit; will attempt database open anyway");
        }
        Err(e) => {
            tracing::warn!(error = %e, "PID file handling failed; continuing startup");
        }
    }

    // Open database with retry loop for lock contention.
    let store = open_store_with_retry(&paths.db_path).await?;

    // Acquire PID guard (flock + write PID).
    let _pid_guard = match pidfile::PidGuard::acquire(&paths.pid_path) {
        Ok(guard) => {
            tracing::info!("PID guard acquired");
            Some(guard)
        }
        Err(e) => {
            tracing::warn!(error = %e, "failed to acquire PID guard; continuing without it");
            None
        }
    };

    // Handle stale hook IPC socket file (unconditional unlink per ADR-004).
    uds_listener::handle_stale_socket(&paths.socket_path)?;

    // Initialize vector index.
    let vector_config = VectorConfig::default();
    let meta_path = paths.vector_dir.join("unimatrix-vector.meta");

    let vector_index = if meta_path.exists() {
        tracing::info!("loading existing vector index");
        // Graceful degradation (Architectural Principle 5): a torn/missing dump
        // (e.g. SIGKILL mid-dump leaving a meta over a missing graph) must NOT
        // hard-abort boot. Fall back to an empty index; the capped
        // run_maintenance heal pass re-populates it from the store on the next
        // tick. See GH-824 / lesson #5272.
        match VectorIndex::load(Arc::clone(&store), vector_config.clone(), &paths.vector_dir).await
        {
            Ok(idx) => Arc::new(idx),
            Err(e) => {
                tracing::warn!(
                    vector_dir = %paths.vector_dir.display(),
                    error = %e,
                    "failed to load vector index; booting empty and deferring to \
                     maintenance heal pass"
                );
                Arc::new(
                    VectorIndex::new(Arc::clone(&store), vector_config)
                        .map_err(|e| ServerError::Core(CoreError::Vector(e)))?,
                )
            }
        }
    } else {
        tracing::info!("creating new vector index");
        Arc::new(
            VectorIndex::new(Arc::clone(&store), vector_config)
                .map_err(|e| ServerError::Core(CoreError::Vector(e)))?,
        )
    };

    // Initialize embedding service (lazy — background task).
    let embed_handle = EmbedServiceHandle::new();
    embed_handle.start_loading(
        EmbedConfig::default(),
        config.inference.embedding_model_sha256.clone(),
    );

    // Initialize agent registry and bootstrap defaults.
    let registry = Arc::new(AgentRegistry::new(
        Arc::clone(&store),
        permissive,
        session_caps,
    )?);
    registry.bootstrap_defaults()?;

    // Initialize audit log.
    let audit = Arc::new(AuditLog::new(Arc::clone(&store)));

    // Build adapters and async wrappers.
    let vector_adapter = VectorAdapter::new(Arc::clone(&vector_index));

    let async_vector_store = Arc::new(AsyncVectorStore::new(Arc::new(vector_adapter)));

    // Initialize adaptation service (crt-006).
    let adapt_service = Arc::new(AdaptationService::new(AdaptConfig::default()));
    if let Err(e) = adapt_service.load_state(&paths.data_dir) {
        tracing::warn!("adaptation state load failed: {e}, starting fresh");
    } else {
        let training_gen = adapt_service.training_generation();
        if training_gen > 0 {
            tracing::info!(generation = training_gen, "adaptation state restored");
        }
    }

    // crt-054 (ADR-002): validate `[transcript_signals]` LOUDLY at load (next to
    // the other startup validates) and compile the shared scanner ONCE from the
    // validated, enabled patterns. Fail startup on Err — no silent "no scanning"
    // fallback (R-10).
    let signature_scanner = Arc::new(build_signature_scanner(
        &config,
        &paths.data_dir.join("config.toml"),
    )?);

    // crt-052 Wave B (ADR-008): build the bounded held-buffer store and inject
    // it into the registry as the `HeldBufferScan` handle so the snapshot seam
    // scans held buffers and the drain/register/delta paths route through it.
    // The SAME `Arc` is also held on the server for `purge_held_for_feature`
    // (cycle review) and by the background tick for `sweep_expired`.
    let transcript_hold = Arc::new(
        unimatrix_server::infra::transcript_hold::TranscriptHold::new(
            config.retention.transcript_hold_max_sessions,
            Arc::new(
                unimatrix_server::infra::transcript_hold::AuditLogPurgeSink::new(Arc::clone(
                    &audit,
                )),
            ),
        ),
    );

    // Create session registry for hook IPC (col-008).
    // vnc-025 (ADR-006): inject the configured per-session transcript buffer cap.
    // crt-052 Wave B: inject the held-buffer scan handle (R-11 severable seam).
    // crt-054 (ADR-001): inject the shared scanner so every TranscriptBuffer the
    // registry constructs folds into the same embedded accumulator.
    let session_registry = Arc::new(
        unimatrix_server::infra::session::SessionRegistry::with_transcript_cap(
            config.retention.transcript_buffer_max_bytes,
        )
        .with_transcript_hold(Arc::clone(&transcript_hold)
            as Arc<dyn unimatrix_server::infra::session::HeldBufferScan>)
        .with_signature_scanner(Arc::clone(&signature_scanner)),
    );

    // crt-054 Wave B precondition (ADR-010): Surface B's survival to review rests
    // on the crt-052 hold being wired. Fail LOUD now rather than silently read 0
    // at review. Asserted on BOTH construction paths via the shared helper.
    assert_wave_b_precondition(&session_registry, &config)?;

    // Create pending entries analysis accumulator (col-009).
    let pending_entries_analysis = Arc::new(Mutex::new(PendingEntriesAnalysis::new()));

    // ── crt-022: Initialize rayon ML inference pool (ADR-004) ────────────────────────
    // Validate rayon_pool_size is in [1, 64] before constructing the pool.
    // InferenceConfig::validate() returns ConfigError on out-of-range — map to startup error.
    config
        .inference
        .validate(&paths.data_dir.join("config.toml"))
        .map_err(|e| ServerError::InferencePoolInit(e.to_string()))?;

    // crt-023 (ADR-001): apply NLI pool floor — when nli_enabled, pool must be >= 6 (max 8).
    let effective_pool_size = if config.inference.nli_enabled {
        config.inference.rayon_pool_size.clamp(6, 8)
    } else {
        config.inference.rayon_pool_size
    };

    let ml_inference_pool = Arc::new(
        RayonPool::new(effective_pool_size, "ml_inference_pool")
            .map_err(|e| ServerError::InferencePoolInit(e.to_string()))?,
    );
    tracing::info!(
        pool_size = effective_pool_size,
        nli_enabled = config.inference.nli_enabled,
        "ml_inference_pool initialized"
    );
    // TODO(W2-4): add gguf_rayon_pool: Arc<RayonPool> here
    // ── end crt-022 ───────────────────────────────────────────────────────────────────

    // crt-023: Build NLI service handle and start loading when enabled.
    let nli_handle = NliServiceHandle::new();
    if config.inference.nli_enabled {
        let cache_dir = unimatrix_embed::EmbedConfig::default().resolve_cache_dir();
        let nli_config = NliConfig {
            nli_enabled: true,
            nli_model_name: config.inference.nli_model_name.clone(),
            nli_model_path: config.inference.nli_model_path.clone(),
            nli_model_sha256: config.inference.nli_model_sha256.clone(),
            cache_dir,
        };
        nli_handle.start_loading(nli_config);
    } else {
        tracing::info!(
            "NLI cross-encoder disabled (nli_enabled=false); search uses cosine fallback"
        );
    }

    // Build shared ServiceLayer for UDS and MCP transports (vnc-006, vnc-009).
    let usage_dedup = Arc::new(UsageDedup::new());
    let inference_config = Arc::new(config.inference.clone()); // crt-023: snapshot for service layer
    let retention_config = Arc::new(config.retention.clone()); // crt-036: snapshot for GC policy
    let services = unimatrix_server::services::ServiceLayer::new(
        Arc::clone(&store),
        Arc::clone(&vector_index),
        Arc::clone(&async_vector_store),
        Arc::clone(&store),
        Arc::clone(&embed_handle),
        Arc::clone(&adapt_service),
        Arc::clone(&audit),
        Arc::clone(&usage_dedup),
        // crt-056 Wave 1: clone the resolved boosted set — each per-slug
        // `build_project_server` (HTTP multi-project branch) threads the SAME set so
        // per-slug parity matches this daemon ServiceLayer (Gate 3a MUST-CONFIRM, AC-1).
        boosted_categories.clone(),
        Arc::clone(&ml_inference_pool),
        Arc::clone(&nli_handle), // clone: nli_handle also needed by spawn_background_tick
        config.inference.nli_top_k,
        config.inference.nli_enabled,
        Arc::clone(&inference_config), // crt-023: NLI store config snapshot
        Arc::clone(&observation_registry), // col-023: thread registry into StatusService
        Arc::clone(&confidence_params), // GH #311: propagate operator-configured weights
        Arc::clone(&categories), // crt-031: operator-configured category allowlist with lifecycle policy
    );

    // Start UDS listener for hook IPC.
    let server_uid = nix::unistd::getuid().as_raw();
    let (uds_handle, socket_guard) = uds_listener::start_uds_listener(
        &paths.socket_path,
        Arc::clone(&store),
        Arc::clone(&embed_handle),
        Arc::clone(&async_vector_store),
        Arc::clone(&store),
        Arc::clone(&adapt_service),
        Arc::clone(&session_registry),
        Arc::clone(&pending_entries_analysis),
        server_uid,
        env!("CARGO_PKG_VERSION").to_string(),
        services.clone(),
        Arc::clone(&audit),
    )
    .await?;

    // Build server (ADR-003: constructed once, cloned into each session task).
    let mut server = UnimatrixServer::new(
        Arc::clone(&store),
        Arc::clone(&async_vector_store), // vnc-022: clone (not move) to keep available for ObserveContext
        Arc::clone(&embed_handle),
        Arc::clone(&registry),
        Arc::clone(&audit),
        Arc::clone(&categories), // crt-031: clone to keep categories alive for spawn_background_tick
        Arc::clone(&store),
        Arc::clone(&vector_index),
        Arc::clone(&adapt_service),
        // vnc-034 Wave 2: clone so the per-slug `build_project_server` wiring can
        // reuse the configured instructions for each slug's UnimatrixServer
        // (daemon path); harmless for the stdio path.
        server_instructions.clone(),
        // crt-056 Wave 1 (ADR-001, C-6): the daemon's OWN server takes the SAME
        // config-driven `Some(...)` parity path as the per-slug servers — no cloud-only
        // branch (`None` is unit-test-only). Clone keeps `services` alive for the legacy
        // handle extraction (~960) the Wave-1 tick still uses (retired in Wave 2).
        Some(services.clone()),
    );
    // Share pending_entries_analysis and session_registry with the MCP server (col-009).
    server.pending_entries_analysis = Arc::clone(&pending_entries_analysis);
    server.session_registry = Arc::clone(&session_registry);
    // col-023: thread startup-configured domain pack registry into MCP tool handlers.
    server.observation_registry = Arc::clone(&observation_registry);
    // crt-046: thread inference config for goal-cluster blending weights in context_briefing.
    server.inference_config = Arc::clone(&inference_config);
    // #561: thread store config for content byte limit enforcement.
    server.store_config = Arc::new(config.store.clone());
    // vnc-025 (#670, FR-16): thread retention config for the cycle-review
    // transcript purge gate (reuses the snapshot taken for the GC tick).
    server.retention_config = Arc::clone(&retention_config);
    // crt-055 (ADR-008): thread the enabled [transcript_signals] class names (config
    // order == class_counts index) for the cycle-review activity-fold landing's
    // signal_class_counts_json.
    server.transcript_signal_class_names =
        Arc::new(config.transcript_signals.enabled_class_names());
    // crt-052 Wave B (ADR-008): share the held-buffer store so the cycle-review
    // purge (`purge_held_for_feature`) and the background sweep (`sweep_expired`)
    // act on the SAME store the registry routes drains/deltas through.
    server.transcript_hold = Arc::clone(&transcript_hold);

    // Parse auto-quarantine threshold at startup (Constraint 14).
    let auto_quarantine_cycles = unimatrix_server::background::parse_auto_quarantine_cycles()
        .map_err(ServerError::ProjectInit)?;

    // ── crt-056 Wave 2 (ADR-003/004/005): per-slug serial tick ──────────────────
    // RETIRE the global-handle wiring. The pre-crt-056 path extracted the five
    // singleton analytics handles from `services` and threaded them into
    // `spawn_background_tick` over the single global store. That path is removed
    // (the #4974 funnel guard: no surviving global-handle write path beside the
    // per-slug seam). Instead we collect a `Vec<PerSlugTickContext>` — the daemon's
    // OWN context plus one per registered slug — and drive the SAME serial loop
    // (`spawn_per_slug_tick`) for both N=1 (daemon) and N>=2 (multi-project), one
    // isolation seam (C-6).
    //
    // The daemon's own context borrows its `services` handle set (Arc::clone of the
    // SAME `Arc<RwLock<_>>` the serving path reads) + its own `tick_metadata`. Built
    // here, before `services`/`store`/etc. are moved into LifecycleHandles below.
    use unimatrix_server::background::PerSlugTickContext;
    use unimatrix_server::http::ProjectSlug;

    let daemon_slug = ProjectSlug::try_from(PerSlugTickContext::DAEMON_SLUG)
        .map_err(|e| ServerError::Config(format!("invalid daemon slug: {e}")))?;
    let mut tick_contexts: Vec<PerSlugTickContext> = vec![PerSlugTickContext::from_service_layer(
        daemon_slug,
        Arc::clone(&store),
        Arc::clone(&vector_index),
        &services,
        Arc::clone(&server.tick_metadata),
        Arc::clone(&adapt_service),
        Arc::clone(&session_registry),
        Arc::clone(&pending_entries_analysis),
        Arc::clone(&audit),
    )];

    // #823: per-slug (vector_index, dir) pairs for the shutdown dump. Populated
    // from each `ProjectServerInput` in the per-slug loop below (multi-project
    // HTTP only). Empty otherwise — the daemon's own index dumps via the
    // `vector_index`/`vector_dir` LifecycleHandles pair, exactly as before.
    let mut per_slug_vectors: Vec<(Arc<VectorIndex>, std::path::PathBuf)> = Vec::new();

    // Create daemon CancellationToken (ADR-002).
    let daemon_token = shutdown::new_daemon_token();

    // Start MCP UDS acceptor (vnc-005: Component 2).
    let (mcp_acceptor_handle, mcp_socket_guard) =
        unimatrix_server::uds::mcp_listener::start_mcp_uds_listener(
            &paths.mcp_socket_path,
            server.clone(),
            daemon_token.clone(),
        )
        .await?;

    // --- HTTP LISTENER STARTUP (vnc-021 + vnc-034) ---
    let (http_acceptor_handle, http_listener_addr) = if config.http.enabled {
        // vnc-041 (C4, ADR-004 #5238): seed the GLOBAL annotated config (file (a))
        // at the path-hash path on a container `serve`, closing the #783 devex gap
        // where only `init`/`version` seed (a) and `serve` only READS it. The seed
        // is container-only by STRUCTURAL branch placement: it lives INSIDE this
        // `if config.http.enabled` block, so the local STDIO/UDS `else` branch has
        // NO seed call site (AC-06 holds by construction). The gate is
        // `http.enabled`, NOT the `base_dir` argument — every live `serve` call
        // passes `base_dir = None`, so a `base_dir`-keyed seed would never fire.
        // `false` selects the no-clobber `create_new` branch (skip-if-exists,
        // never clobbering operator-authored config); the call is best-effort and
        // infallible (warns internally), so a write failure does NOT abort startup.
        write_default_config_if_absent(&paths.data_dir.join("config.toml"), false);

        use unimatrix_server::http::{
            MultiProjectRouter, ObserveContext, PathRouter, ProjectServerInput,
            StaticTokenAuthLayer, StoreResolver, load_or_generate_token, start_http_listener,
        };

        // 1. Provision the host token file. The auth layer reads it from disk
        //    (so rotation needs no restart) and refuses it unless enabled (#1088).
        load_or_generate_token(&paths.data_dir)?;

        // 2. vnc-034 (C3 + SR-01): derive the public URL once, first-boot
        //    provision the self-signed cert/key with its SANs, and build the
        //    TLS acceptor from the provisioned PEM files. The same files feed
        //    `client-bundle` (C2 leaf-DER fingerprint parity). The cloud HTTPS
        //    posture requires a real acceptor — an absent one is surfaced loud.
        let (tls_acceptor, public_url) = http_provision::provision_tls(&paths.data_dir)?;
        tracing::info!(
            base_url = %public_url.base_url,
            sans = ?public_url.sans,
            "TLS provisioned from data volume (cert SANs from UNIMATRIX_PUBLIC_URL)"
        );

        // 3. vnc-038 (ADR-004 #5083): construct the unified StoreResolver seam as
        //    `Arc<dyn StoreResolver>` from `project_slugs` ONLY. The Wave-1
        //    `DefaultResolver` is DELETED — there is no default store, no default
        //    arm, no single-project special case. The resolver OWNS per-key MCP
        //    dispatch (`adapter_for`), the SOLE dispatch route.
        //      * `[[projects]]` EMPTY   -> build an EMPTY-slug-map `MultiProjectRouter`.
        //        Nothing is servable; every `/v1/...` request (MCP and observe) fails
        //        loud and uniformly through the SAME funnel (UnknownProject -> 404).
        //        We emit a loud, actionable "register a project to begin" (AC-09/R-10).
        //        `/health` still works (store-independent).
        //      * `[[projects]]` PRESENT -> one per-slug entry each with its OWN store
        //        + adapter (FR-C3 isolation). Single project is N=1 — one map entry.
        //    NOTE (R-07 call-site audit): the former default single-project
        //    `store`/`server` are NO LONGER threaded into the resolver. They still
        //    seed the daemon's own subsystems / `LifecycleHandles` below and the
        //    local UDS/STDIO direct binding (ADR-006); they are not orphaned.
        let max_body = config.http.max_request_body_bytes;
        let allowed_origins = config.http.allowed_origins.clone();
        // bug #774: wire the rmcp Host-header allowlist from PublicUrl.sans (the
        // third R-09 consumer vnc-034 documented but never wired). `.sans` carries
        // the configured public host + ≥3 local SANs, port-less (rmcp treats a
        // port-less entry as matching any port). FAIL-OPEN GUARD: an EMPTY vec makes
        // rmcp allow ALL hosts (opposite of allowed_origins), defeating
        // CVE-2026-42559. `.sans` is structurally non-empty; assert it so a future
        // refactor can't silently fail open.
        let allowed_hosts = public_url.sans.clone();
        debug_assert!(
            !allowed_hosts.is_empty(),
            "allowed_hosts must be non-empty: rmcp treats empty as allow-all"
        );

        let resolver: Arc<dyn StoreResolver> = if project_slugs.is_empty() {
            // AC-09 / R-10: loud, actionable, NOTHING servable. The empty-slug-map
            // resolver makes every served request fail loud uniformly through the
            // SAME funnel (no special no-projects code path), never a default store.
            tracing::error!(
                "no projects registered — nothing is servable. \
                 Run `unimatrix register <slug>` then restart to begin."
            );
            let router = MultiProjectRouter::from_servers(
                Vec::new(),
                max_body,
                allowed_origins.clone(),
                allowed_hosts.clone(),
            )
            .map_err(ServerError::Config)?;
            Arc::new(router)
        } else {
            // Multi-project: build a per-slug `UnimatrixServer` for each validated
            // slug over its OWN `/data/.unimatrix/{slug}/` store + subsystems
            // (FR-C3 isolation). The store must already exist — `register` is the
            // sole creator (C5, OQ-PR-5); a missing store fails loud, no auto-create.
            let base_dir = paths.data_dir.parent().unwrap_or(&paths.data_dir);
            let mut slug_servers: Vec<ProjectServerInput> = Vec::new();
            // vnc-046 Wave 4 (ADR-003, OQ-1): one isolation probe per built slug,
            // captured in this loop while `r` is in scope and BEFORE the inputs move
            // into `from_servers`. Asserted against the built resolver below.
            let mut isolation_probes: Vec<IsolationProbe> = Vec::new();
            for slug in &project_slugs {
                // vnc-040 (C6, ADR-002 §1 / FR-04 / R-04 / SR-07): fields 0–2 + permissive
                // are held GLOBAL BY CONSTRUCTION. The 3 handles are `Arc::clone`d here —
                // UNCONDITIONALLY, OUTSIDE and AHEAD of the `resolve_slug_config` overlay
                // branch — from the daemon's single loaded handles, and are NEVER sourced
                // from `resolved` on ANY path. This makes crt-056 AC-2 (one NLI + one embed
                // model resident at N≥2) hold by construction, and the no-file arm satisfies
                // `Arc::ptr_eq` against the daemon handles (AC-02 / R-03). `permissive` is a
                // process/daemon permission flag, NOT knowledge config — passed unconditionally
                // from the global daemon value, never read from `resolved` (FR-15).
                let embed = Arc::clone(&embed_handle);
                let pool = Arc::clone(&ml_inference_pool);
                let nli = Arc::clone(&nli_handle);

                // vnc-040 (C6, ADR-001 #5209): resolve this slug's config by overlaying
                // `{base_dir}/{slug}/config.toml` onto the daemon global. No file ⇒
                // `Cow::Borrowed(&config)` (NO merge, NO re-derivation — derivations below
                // read the GLOBAL config byte-for-byte); file ⇒ `Cow::Owned(merged)`. Any
                // bad slug file fails the daemon LOUD at startup naming the slug (`?`).
                let resolved = http_provision::resolve_slug_config(base_dir, slug, &config)?;
                let r: &UnimatrixConfig = &resolved;

                // vnc-040 (FR-03 / FR-14): derive the 7 OVERLAYABLE values from `resolved`,
                // re-sourcing the EXACT constructor expressions the daemon uses for its own
                // ServiceLayer (load_config_and_build_allowlist + main.rs:880-901) — just
                // sourced from `r` instead of the global `config`. On the no-file arm
                // `r == &config`, so each value equals the daemon's own (AC-02 value-equality
                // holds by reuse). `instructions` is RELOCATED here from the `main.rs:687`
                // pre-loop hoist (which still feeds the daemon's own server at 935) — a
                // per-slug file can now tune `[server] instructions` (#785, FR-14).
                let instructions = r.server.instructions.clone();
                let nli_top_k = r.inference.nli_top_k;
                let nli_enabled = r.inference.nli_enabled;
                let slug_inference_config = Arc::new(r.inference.clone());
                let slug_confidence_params =
                    Arc::new(resolve_confidence_params(r).unwrap_or_else(|e| {
                        tracing::warn!(
                            slug = %slug,
                            error = %e,
                            "per-slug confidence params resolution failed; using defaults"
                        );
                        ConfidenceParams::default()
                    }));
                let slug_categories = Arc::new(CategoryAllowlist::from_categories_with_policy(
                    r.knowledge.categories.clone(),
                    r.knowledge.adaptive_categories.clone(),
                ));
                let slug_observation_registry = {
                    let packs: Vec<DomainPack> = r
                        .observation
                        .domain_packs
                        .iter()
                        .map(domain_pack_from_config)
                        .collect();
                    let reg = DomainPackRegistry::new(packs).map_err(|e| {
                        ServerError::ProjectInit(format!(
                            "per-slug domain pack registry init failed for slug '{slug}': {e}"
                        ))
                    })?;
                    Arc::new(reg)
                };
                let slug_boosted_categories: HashSet<String> =
                    r.knowledge.boosted_categories.iter().cloned().collect();

                // vnc-046 Wave 2 (ADR-002 P3 + P1 scanner): derive the config-snapshot
                // params from THIS slug's resolved `r`, sourcing the SAME expressions the
                // daemon uses (main.rs:982/985/989) but from `r` instead of the global config.
                let slug_store_config = Arc::new(r.store.clone());
                let slug_retention_config = Arc::new(r.retention.clone());
                let slug_signal_class_names = Arc::new(r.transcript_signals.enabled_class_names());
                // Per-slug signature scanner compiled from THIS slug's resolved signals
                // (ADR-002 OQ-2). Compiled HERE (where `r` lives) and threaded in —
                // `build_project_server` takes resolved config as explicit params, not `r`
                // (WARN-1). `r.transcript_signals` is already the validated output of
                // `resolve_slug_config` (vnc-040), so compile ONLY — NO re-validate (that is
                // the daemon's file-anchored startup validate; per-slug re-validation is the
                // wrong level). Fallible compile maps to `ServerError::Config` and aborts THIS
                // slug's provision loudly (mirror build_signature_scanner main.rs:70-73, R-10).
                let slug_signature_scanner = Arc::new(
                    unimatrix_server::infra::transcript_activity::SignatureScanner::compile(
                        &r.transcript_signals.enabled_patterns(),
                    )
                    .map_err(|e| ServerError::Config(e.to_string()))?,
                );

                let input = http_provision::build_project_server(
                    base_dir,
                    slug,
                    &embed,       // field 0 — GLOBAL clone (NEVER from resolved)
                    permissive,   // P — global daemon flag (NEVER from resolved, FR-15)
                    instructions, // I — from resolved.server.instructions (FR-14)
                    &pool,        // field 1 — GLOBAL clone
                    &nli,         // field 2 — GLOBAL clone (the ONE loaded model, C-3/AC-2)
                    nli_top_k,
                    nli_enabled,
                    &slug_inference_config,
                    &slug_confidence_params,
                    &slug_categories,
                    &slug_observation_registry,
                    &slug_boosted_categories,
                    &slug_store_config,       // vnc-046 P3 — new param-at-end
                    &slug_retention_config,   // vnc-046 P3 — new param-at-end
                    &slug_signal_class_names, // vnc-046 P3 — new param-at-end
                    &slug_signature_scanner,  // vnc-046 P1 — per-slug scanner (OQ-2)
                )
                .await?;
                // vnc-046 Wave 4 (ADR-003, OQ-1): capture this slug's isolation probe
                // from the freshly built server (cheap Arc clones) while `r`'s resolved
                // config is still in scope. `declares_signals` comes from the resolved
                // config (`slug_signal_class_names` == `r.transcript_signals.enabled_class_names()`),
                // INDEPENDENT of the server field — so the P3 guard catches a
                // declared-but-empty snapshot (constructor default never overwritten).
                isolation_probes.push(IsolationProbe {
                    slug: input.slug.clone(),
                    session_registry: Arc::clone(&input.server.session_registry),
                    pending: Arc::clone(&input.server.pending_entries_analysis),
                    has_hold: input.server.session_registry.has_transcript_hold(),
                    // The RESOLVED per-slug value the hold was actually built from
                    // (same Arc threaded into build_project_server) — NOT the global
                    // config (PR #936 Finding 1, #934).
                    transcript_hold_max_sessions: slug_retention_config
                        .transcript_hold_max_sessions,
                    signal_class_names: Arc::clone(&input.server.transcript_signal_class_names),
                    declares_signals: !slug_signal_class_names.is_empty(),
                });
                slug_servers.push(input);
            }
            // crt-056 Wave 2: build one PerSlugTickContext per registered slug from
            // that slug's OWN server (its config-driven ServiceLayer handle set +
            // tick_metadata + vector_index + per-slug subsystems). Borrow the handle
            // set via the Wave-1 accessors (Arc::clone of the SAME Arc<RwLock<_>> the
            // serving path reads) — NEVER freshly constructed (ADR-003, #4097). Done
            // BEFORE `slug_servers` is moved into `from_servers`.
            for input in &slug_servers {
                tick_contexts.push(PerSlugTickContext::from_service_layer(
                    input.slug.clone(),
                    Arc::clone(&input.store),
                    input.server.vector_index(),
                    input.server.service_layer(),
                    input.server.tick_metadata(),
                    input.server.adapt_service(),
                    Arc::clone(&input.server.session_registry),
                    Arc::clone(&input.server.pending_entries_analysis),
                    input.server.audit_log(),
                ));
                // #823: register this slug's index for the shutdown dump to its
                // OWN `{slug}/vector/` dir (vector_dir was a dropped local before).
                per_slug_vectors.push((input.server.vector_index(), input.vector_dir.clone()));
            }
            let router = MultiProjectRouter::from_servers(
                slug_servers,
                max_body,
                allowed_origins.clone(),
                allowed_hosts.clone(),
            )
            .map_err(ServerError::Config)?;
            // vnc-046 Wave 4 (ADR-003, FR-13, AC-08) Guard 1: assert per-slug
            // isolation against the BUILT resolver — the write-path instance each
            // slug resolves IS the read-path instance its server holds (Arc::ptr_eq),
            // the hold is paired, services resolve, and declared signals are
            // non-empty. A real runtime check (NOT debug_assert): any wiring split
            // aborts boot LOUD here, before a single request, closing the whole
            // "constructor-default never overwritten" class on the release binary.
            for probe in &isolation_probes {
                assert_per_slug_isolation(probe, &router)?;
            }
            tracing::info!(
                slug_count = project_slugs.len(),
                "project routing active ([[projects]] declared)"
            );
            Arc::new(router)
        };

        // 4. Build the tower service stack (inside-out):
        //    resolver (owns per-key McpAdapter) -> SlugRouter -> PathRouter
        //    -> StaticTokenAuth

        // vnc-038 (ADR-003 #5082): observe is a per-slug route on the per-request
        // funnel. The `ObserveContext` holds the SAME `Arc<dyn StoreResolver>` the
        // `SlugRouter` holds and resolves the store PER CALL — the boot-bound
        // `resolve_store(&ProjectKey::Default)` and the pre-resolved single
        // `store`/`entry_store` are DELETED (the #4974 ceremonial-funnel guard).
        let observe_ctx = ObserveContext {
            resolver: Arc::clone(&resolver),
            embed_service: Arc::clone(&embed_handle),
            server_version: env!("CARGO_PKG_VERSION").to_string(),
        };

        // vnc-034 (ADR-003 + Wave 2): `SlugRouter` is the per-request MCP edge.
        // `PathRouter::new` takes ONLY the injected `StoreResolver` and builds the
        // `SlugRouter` internally, so every MCP request runs `parse_project_key ->
        // resolve_store -> adapter_for -> dispatch` — the store reaches MCP only
        // THROUGH the funnel, dispatch only through the per-key adapter the
        // resolver owns (FR-X5, no fixed-adapter fallback). The `resolver` arg is
        // the sole swap point (R-01 sc.2).
        let path_router = PathRouter::new(resolver, observe_ctx);
        let auth_layer = StaticTokenAuthLayer::with_token_table(
            &paths.data_dir,
            config.http.accepts_legacy_token(),
        );
        unimatrix_server::infra::legacy_token_config::log_boot_warnings(
            &paths.data_dir,
            &config.http,
            &project_slugs,
        );
        let service = tower::Layer::layer(&auth_layer, path_router);

        // 5. Start HTTP listener
        let (handle, addr) = start_http_listener(
            &config.http,
            Some(tls_acceptor),
            service,
            daemon_token.child_token(),
        )
        .await?;

        tracing::info!(%addr, "HTTP transport active");
        (Some(handle), Some(addr))
    } else {
        // HTTP disabled -- emit informational log (human review note #2).
        tracing::info!(
            "HTTP transport available \u{2014} set [http] enabled = true in config.toml"
        );
        (None, None)
    };

    // ── crt-056 Wave 2: build SharedTickResources ONCE and drive the per-slug
    //    serial loop (the SOLE tick path ON THIS multi-project HTTP daemon path;
    //    the legacy global-handle spawn_background_tick is retired here. The stdio
    //    single-store path keeps its own legacy single-store tick — see the
    //    tick_loop.rs module doc for the accepted N=1 carve-out). `tick_contexts`
    //    already holds the daemon's own context + one per registered slug (if HTTP/projects on).
    //    All shared resources are read-only Arcs of the SAME resolved values
    //    threaded into each slug's ServiceLayer (C-3 — one model in memory). ───
    let shared_tick_resources = unimatrix_server::background::SharedTickResources {
        embed_service: Arc::clone(&embed_handle),
        nli_handle: Arc::clone(&nli_handle), // the ONE loaded model
        inference_config: Arc::clone(&inference_config),
        confidence_params: Arc::clone(&confidence_params),
        rayon_pool: Arc::clone(&ml_inference_pool),
        category_allowlist: Arc::clone(&categories),
        retention_config: Arc::clone(&retention_config),
        auto_quarantine_cycles,
        tick_interval_secs: unimatrix_server::background::read_tick_interval(),
    };
    let tick_handle =
        unimatrix_server::background::spawn_per_slug_tick(tick_contexts, shared_tick_resources);

    // Signal handler: cancel daemon token on SIGTERM/SIGINT.
    // This is the ONLY path that triggers graceful_shutdown (C-04 / C-05).
    let signal_token = daemon_token.clone();
    tokio::spawn(async move {
        shutdown::shutdown_signal().await;
        tracing::info!("received shutdown signal; cancelling daemon token");
        signal_token.cancel();
    });

    // Build LifecycleHandles with vnc-005 + vnc-021 fields.
    // Drop ordering is enforced by graceful_shutdown (see infra/shutdown.rs).
    let lifecycle_handles = LifecycleHandles {
        store,
        vector_index,
        vector_dir: paths.vector_dir.clone(),
        per_slug_vectors, // #823: per-slug indices (empty unless multi-project HTTP)
        registry,
        audit,
        adapt_service,
        data_dir: paths.data_dir.clone(),
        mcp_socket_guard: Some(mcp_socket_guard), // vnc-005: MCP UDS socket
        mcp_acceptor_handle: Some(mcp_acceptor_handle), // vnc-005: MCP accept loop
        socket_guard: Some(socket_guard),
        uds_handle: Some(uds_handle),
        tick_handle: Some(tick_handle),
        services: Some(services),
        http_acceptor_handle, // vnc-021: HTTP accept loop (None when disabled)
        http_listener_addr,   // vnc-021: HTTP bound address (None when disabled)
    };

    tracing::info!("unimatrix daemon ready");

    // Wait for daemon token cancellation (SIGTERM/SIGINT via signal handler above).
    //
    // ADR-002 / C-04: Session EOF (QuitReason::Closed) does NOT cancel this token.
    // The daemon survives individual session disconnections.
    daemon_token.cancelled().await;
    tracing::info!("daemon token cancelled; beginning graceful shutdown");

    // C-05: ONLY call site for graceful_shutdown in the daemon path.
    // The serve --stdio path uses its own QuitReason::Closed → graceful_shutdown path below.
    shutdown::graceful_shutdown(lifecycle_handles).await?;

    tracing::info!("unimatrix daemon exited cleanly");
    Ok(())
}

/// Async entry point for stdio mode (refactored from the pre-vnc-005 `tokio_main`).
///
/// Identical to the pre-vnc-005 default behavior: serves MCP over stdio,
/// exits when stdin closes (R-12 regression gate) or on signal.
///
/// The new `mcp_socket_guard: None` and `mcp_acceptor_handle: None` fields are
/// supplied to satisfy the updated `LifecycleHandles` struct.
#[tokio::main]
async fn tokio_main_stdio(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing (logs to stderr — stdout is for MCP protocol).
    // RUST_LOG override: RUST_LOG=info,unimatrix_server::obs=debug enables UDS observation logs
    // To silence obs logs (default): RUST_LOG unset or RUST_LOG=info
    let default_level = if cli.verbose { "debug" } else { "info" };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .map(|f| f.add_directive("unimatrix=info".parse().unwrap()))
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_level));
    tracing_subscriber::fmt()
        .log_internal_errors(false)
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    tracing::info!("starting unimatrix server");

    // Initialize project data directory.
    let paths = project::ensure_data_directory(cli.project_dir.as_deref(), None)
        .map_err(|e| ServerError::ProjectInit(e.to_string()))?;

    tracing::info!(
        project_root = %paths.project_root.display(),
        project_hash = %paths.project_hash,
        data_dir = %paths.data_dir.display(),
        "project initialized"
    );

    // ── dsn-001 + #635: Load config, build allowlist, filter domain packs ──────
    // stdio transport has no HTTP listener, so the validated `[[projects]]` slugs
    // are unused here (vnc-034 Wave 2).
    let (config, categories, observation_registry, _project_slugs) =
        load_config_and_build_allowlist(&paths.data_dir)?;

    // Resolve ConfidenceParams from preset/weights.
    let confidence_params = Arc::new(resolve_confidence_params(&config).unwrap_or_else(|e| {
        tracing::warn!(error = %e, "confidence params resolution failed; using defaults");
        ConfidenceParams::default()
    }));

    // Extract concrete values for subsystem constructors.
    // None of these are stored as Arc<UnimatrixConfig> on any struct (ADR-002).
    let boosted_categories: HashSet<String> = config
        .knowledge
        .boosted_categories
        .iter()
        .cloned()
        .collect();
    let server_instructions: Option<String> = config.server.instructions.clone();
    let permissive: bool = config.agents.default_trust == "permissive";
    let session_caps: Vec<Capability> = config
        .agents
        .session_capabilities
        .iter()
        .filter_map(|s| match s.as_str() {
            "Read" => Some(Capability::Read),
            "Write" => Some(Capability::Write),
            "Search" => Some(Capability::Search),
            _ => None, // unreachable: validate_config guards this
        })
        .collect();
    // ── end dsn-001 config load ────────────────────────────────────────────────────

    // Handle stale PID file before attempting to open the database.
    match pidfile::handle_stale_pid_file(&paths.pid_path, STALE_PROCESS_TIMEOUT) {
        Ok(true) => {}
        Ok(false) => {
            tracing::warn!("stale process did not exit; will attempt database open anyway");
        }
        Err(e) => {
            tracing::warn!(error = %e, "PID file handling failed; continuing startup");
        }
    }

    // Open database with retry loop for lock contention.
    let store = open_store_with_retry(&paths.db_path).await?;

    // Acquire PID guard (flock + write PID) now that we hold the database lock.
    // PidGuard::drop will remove the PID file and release the lock on exit.
    let _pid_guard = match pidfile::PidGuard::acquire(&paths.pid_path) {
        Ok(guard) => {
            tracing::info!("PID guard acquired");
            Some(guard)
        }
        Err(e) => {
            tracing::warn!(error = %e, "failed to acquire PID guard; continuing without it");
            None
        }
    };

    // Handle stale socket file (unconditional unlink per ADR-004).
    uds_listener::handle_stale_socket(&paths.socket_path)?;

    // Initialize vector index.
    let vector_config = VectorConfig::default();
    let meta_path = paths.vector_dir.join("unimatrix-vector.meta");

    let vector_index = if meta_path.exists() {
        tracing::info!("loading existing vector index");
        // Graceful degradation (Architectural Principle 5): a torn/missing dump
        // (e.g. SIGKILL mid-dump leaving a meta over a missing graph) must NOT
        // hard-abort boot. Fall back to an empty index; the capped
        // run_maintenance heal pass re-populates it from the store on the next
        // tick. See GH-824 / lesson #5272.
        match VectorIndex::load(Arc::clone(&store), vector_config.clone(), &paths.vector_dir).await
        {
            Ok(idx) => Arc::new(idx),
            Err(e) => {
                tracing::warn!(
                    vector_dir = %paths.vector_dir.display(),
                    error = %e,
                    "failed to load vector index; booting empty and deferring to \
                     maintenance heal pass"
                );
                Arc::new(
                    VectorIndex::new(Arc::clone(&store), vector_config)
                        .map_err(|e| ServerError::Core(CoreError::Vector(e)))?,
                )
            }
        }
    } else {
        tracing::info!("creating new vector index");
        Arc::new(
            VectorIndex::new(Arc::clone(&store), vector_config)
                .map_err(|e| ServerError::Core(CoreError::Vector(e)))?,
        )
    };

    // Initialize embedding service (lazy — background task).
    let embed_handle = EmbedServiceHandle::new();
    embed_handle.start_loading(
        EmbedConfig::default(),
        config.inference.embedding_model_sha256.clone(),
    );

    // Initialize agent registry and bootstrap defaults.
    let registry = Arc::new(AgentRegistry::new(
        Arc::clone(&store),
        permissive,
        session_caps,
    )?);
    registry.bootstrap_defaults()?;

    // Initialize audit log.
    let audit = Arc::new(AuditLog::new(Arc::clone(&store)));

    // Build adapters and async wrappers.
    let vector_adapter = VectorAdapter::new(Arc::clone(&vector_index));

    let async_vector_store = Arc::new(AsyncVectorStore::new(Arc::new(vector_adapter)));

    // Initialize adaptation service (crt-006).
    let adapt_service = Arc::new(AdaptationService::new(AdaptConfig::default()));
    if let Err(e) = adapt_service.load_state(&paths.data_dir) {
        tracing::warn!("adaptation state load failed: {e}, starting fresh");
    } else {
        let training_gen = adapt_service.training_generation();
        if training_gen > 0 {
            tracing::info!(generation = training_gen, "adaptation state restored");
        }
    }

    // crt-054 (ADR-002): validate `[transcript_signals]` and compile the shared
    // scanner ONCE (mirrors the daemon path). Fail startup on Err (R-10).
    let signature_scanner = Arc::new(build_signature_scanner(
        &config,
        &paths.data_dir.join("config.toml"),
    )?);

    // crt-052 Wave B (ADR-008): held-buffer store, injected into the registry as
    // the `HeldBufferScan` handle (mirrors the daemon path).
    let transcript_hold = Arc::new(
        unimatrix_server::infra::transcript_hold::TranscriptHold::new(
            config.retention.transcript_hold_max_sessions,
            Arc::new(
                unimatrix_server::infra::transcript_hold::AuditLogPurgeSink::new(Arc::clone(
                    &audit,
                )),
            ),
        ),
    );

    // Create session registry for hook IPC (col-008).
    // vnc-025 (ADR-006): inject the configured per-session transcript buffer cap.
    // crt-052 Wave B: inject the held-buffer scan handle (R-11 severable seam).
    // crt-054 (ADR-001): inject the shared scanner (mirrors the daemon path).
    let session_registry = Arc::new(
        unimatrix_server::infra::session::SessionRegistry::with_transcript_cap(
            config.retention.transcript_buffer_max_bytes,
        )
        .with_transcript_hold(Arc::clone(&transcript_hold)
            as Arc<dyn unimatrix_server::infra::session::HeldBufferScan>)
        .with_signature_scanner(Arc::clone(&signature_scanner)),
    );

    // crt-054 Wave B precondition (ADR-010): mirrors the daemon path — same shared
    // helper, so neither construction path is silently unguarded.
    assert_wave_b_precondition(&session_registry, &config)?;

    // Create pending entries analysis accumulator shared between UDS listener and MCP server (col-009).
    let pending_entries_analysis = Arc::new(Mutex::new(PendingEntriesAnalysis::new()));

    // ── crt-022: Initialize rayon ML inference pool (ADR-004) ────────────────────────
    // Validate rayon_pool_size is in [1, 64] before constructing the pool.
    config
        .inference
        .validate(&paths.data_dir.join("config.toml"))
        .map_err(|e| ServerError::InferencePoolInit(e.to_string()))?;

    // crt-023 (ADR-001): apply NLI pool floor — when nli_enabled, pool must be >= 6 (max 8).
    let effective_pool_size = if config.inference.nli_enabled {
        config.inference.rayon_pool_size.clamp(6, 8)
    } else {
        config.inference.rayon_pool_size
    };

    let ml_inference_pool = Arc::new(
        RayonPool::new(effective_pool_size, "ml_inference_pool")
            .map_err(|e| ServerError::InferencePoolInit(e.to_string()))?,
    );
    tracing::info!(
        pool_size = effective_pool_size,
        nli_enabled = config.inference.nli_enabled,
        "ml_inference_pool initialized"
    );
    // TODO(W2-4): add gguf_rayon_pool: Arc<RayonPool> here
    // ── end crt-022 ───────────────────────────────────────────────────────────────────

    // crt-023: Build NLI service handle and start loading when enabled.
    let nli_handle = NliServiceHandle::new();
    if config.inference.nli_enabled {
        let cache_dir = unimatrix_embed::EmbedConfig::default().resolve_cache_dir();
        let nli_config = NliConfig {
            nli_enabled: true,
            nli_model_name: config.inference.nli_model_name.clone(),
            nli_model_path: config.inference.nli_model_path.clone(),
            nli_model_sha256: config.inference.nli_model_sha256.clone(),
            cache_dir,
        };
        nli_handle.start_loading(nli_config);
    } else {
        tracing::info!(
            "NLI cross-encoder disabled (nli_enabled=false); search uses cosine fallback"
        );
    }

    // Build shared ServiceLayer for UDS and MCP transports (vnc-006, vnc-009).
    let usage_dedup = Arc::new(UsageDedup::new());
    let inference_config = Arc::new(config.inference.clone()); // crt-023: snapshot for service layer
    let retention_config = Arc::new(config.retention.clone()); // crt-036: snapshot for GC policy
    let services = unimatrix_server::services::ServiceLayer::new(
        Arc::clone(&store),
        Arc::clone(&vector_index),
        Arc::clone(&async_vector_store),
        Arc::clone(&store),
        Arc::clone(&embed_handle),
        Arc::clone(&adapt_service),
        Arc::clone(&audit),
        Arc::clone(&usage_dedup),
        boosted_categories,
        Arc::clone(&ml_inference_pool),
        Arc::clone(&nli_handle), // clone: nli_handle also needed by spawn_background_tick
        config.inference.nli_top_k,
        config.inference.nli_enabled,
        Arc::clone(&inference_config), // crt-023: NLI store config snapshot
        Arc::clone(&observation_registry), // col-023: thread registry into StatusService
        Arc::clone(&confidence_params), // GH #311: propagate operator-configured weights
        Arc::clone(&categories), // crt-031: operator-configured category allowlist with lifecycle policy
    );

    // Start UDS listener for hook IPC (expanded signature per col-007 ADR-001, col-008, col-009).
    let server_uid = nix::unistd::getuid().as_raw();
    let (uds_handle, socket_guard) = uds_listener::start_uds_listener(
        &paths.socket_path,
        Arc::clone(&store),
        Arc::clone(&embed_handle),
        Arc::clone(&async_vector_store),
        Arc::clone(&store),
        Arc::clone(&adapt_service),
        Arc::clone(&session_registry),
        Arc::clone(&pending_entries_analysis),
        server_uid,
        env!("CARGO_PKG_VERSION").to_string(),
        services.clone(),
        Arc::clone(&audit),
    )
    .await?;

    // Build server.
    let mut server = UnimatrixServer::new(
        Arc::clone(&store),
        async_vector_store,
        Arc::clone(&embed_handle),
        Arc::clone(&registry),
        Arc::clone(&audit),
        Arc::clone(&categories), // crt-031: clone to keep categories alive for spawn_background_tick
        Arc::clone(&store),
        Arc::clone(&vector_index),
        Arc::clone(&adapt_service),
        // vnc-034 Wave 2: clone so the per-slug `build_project_server` wiring can
        // reuse the configured instructions for each slug's UnimatrixServer
        // (daemon path); harmless for the stdio path.
        server_instructions.clone(),
        // crt-056 Wave 1 (ADR-001): the stdio path is single-store and not part of the
        // per-slug HTTP parity surface; it keeps the in-constructor test-default
        // ServiceLayer. (The stdio path's config-driven `services` is wired separately
        // for UDS + the legacy tick, unchanged here.)
        None,
    );
    // Share pending_entries_analysis and session_registry with the MCP server (col-009).
    server.pending_entries_analysis = Arc::clone(&pending_entries_analysis);
    server.session_registry = Arc::clone(&session_registry);
    // col-023: thread startup-configured domain pack registry into MCP tool handlers.
    server.observation_registry = Arc::clone(&observation_registry);
    // crt-046: thread inference config for goal-cluster blending weights in context_briefing.
    server.inference_config = Arc::clone(&inference_config);
    // #561: thread store config for content byte limit enforcement.
    server.store_config = Arc::new(config.store.clone());
    // vnc-025 (#670, FR-16): thread retention config for the cycle-review
    // transcript purge gate (reuses the snapshot taken for the GC tick).
    server.retention_config = Arc::clone(&retention_config);
    // crt-055 (ADR-008): thread enabled [transcript_signals] class names (mirrors daemon path).
    server.transcript_signal_class_names =
        Arc::new(config.transcript_signals.enabled_class_names());
    // crt-052 Wave B (ADR-008): share the held-buffer store (mirrors daemon path).
    server.transcript_hold = Arc::clone(&transcript_hold);

    // crt-019: extract ConfidenceStateHandle before services is moved.
    let confidence_state_handle = services.confidence_state_handle();
    // crt-018b: extract EffectivenessStateHandle before services is moved.
    let effectiveness_state_handle = services.effectiveness_state_handle();
    // crt-021: extract TypedGraphStateHandle before services is moved.
    let typed_graph_handle = services.typed_graph_handle();
    // GH #278: extract ContradictionScanCacheHandle before services is moved.
    let contradiction_cache_handle = services.contradiction_cache_handle();
    // col-031: extract PhaseFreqTableHandle before services is moved.
    let phase_freq_table_handle = services.phase_freq_table_handle();

    // crt-018b: parse auto-quarantine threshold at startup (Constraint 14).
    let auto_quarantine_cycles = unimatrix_server::background::parse_auto_quarantine_cycles()
        .map_err(ServerError::ProjectInit)?;

    // Spawn background tick for automated maintenance + extraction (col-013).
    //
    // crt-056 carve-out (accepted scope): this is the STDIO single-store path —
    // single-project, N=1, no `[[projects]]`, no per-slug servers. It deliberately
    // retains the legacy global-handle `spawn_background_tick` over the one handle
    // set. The crt-056 per-slug serial loop / global-handle retirement applies to
    // the multi-project HTTP daemon path ONLY (where N>=2 sharing global handles
    // would be the corruption hazard NFR-5/R-02 guards against). On a single store
    // that hazard cannot materialize, so re-wiring stdio through spawn_per_slug_tick
    // is unnecessary. See background/tick_loop.rs module doc.
    let tick_handle = unimatrix_server::background::spawn_background_tick(
        Arc::clone(&store),
        Arc::clone(&vector_index),
        Arc::clone(&embed_handle),
        Arc::clone(&adapt_service),
        Arc::clone(&session_registry),
        Arc::clone(&store),
        Arc::clone(&pending_entries_analysis),
        Arc::clone(&server.tick_metadata),
        None, // TrainingService: wired in future integration step
        confidence_state_handle,
        effectiveness_state_handle, // crt-018b: shared with search/briefing paths
        typed_graph_handle,         // crt-021: shared with SearchService
        contradiction_cache_handle, // GH #278: shared with StatusService
        Arc::clone(&audit),         // crt-018b: for tick_skipped audit events
        auto_quarantine_cycles,     // crt-018b: auto-quarantine threshold
        Arc::clone(&confidence_params),
        Arc::clone(&ml_inference_pool), // crt-022 (ADR-004): ML inference pool
        nli_handle,                     // crt-023: NLI graph inference
        Arc::clone(&inference_config),  // crt-023: graph inference config
        phase_freq_table_handle,        // col-031: shared with SearchService (ADR-005)
        Arc::clone(&categories),        // crt-031: category allowlist for lifecycle guard stub
        Arc::clone(&retention_config),  // crt-036: activity data retention policy
    );

    // Prepare lifecycle handles for shutdown.
    // ServiceLayer is moved here so graceful_shutdown can drop it before
    // Arc::try_unwrap(store), releasing its internal Arc<Store> clones (#92).
    let lifecycle_handles = LifecycleHandles {
        store,
        vector_index,
        vector_dir: paths.vector_dir.clone(),
        // #823: stdio mode has no per-slug servers; the daemon pair above covers it.
        per_slug_vectors: Vec::new(),
        registry,
        audit,
        adapt_service,
        data_dir: paths.data_dir.clone(),
        // vnc-005: stdio mode does not use MCP UDS socket or acceptor task
        mcp_socket_guard: None,
        mcp_acceptor_handle: None,
        socket_guard: Some(socket_guard),
        uds_handle: Some(uds_handle),
        tick_handle: Some(tick_handle),
        services: Some(services),
        // vnc-021: HTTP not started in stdio mode (R-16)
        http_acceptor_handle: None,
        http_listener_addr: None,
    };

    // Serve over stdio (R-12 regression gate: must exit when stdin closes).
    tracing::info!("serving MCP over stdio");
    let running = server
        .serve(rmcp::transport::io::stdio())
        .await
        .map_err(|e| ServerError::Shutdown(e.to_string()))?;

    // Register signal handler to cancel the transport on SIGTERM/SIGINT (#236).
    //
    // Previous approach passed a `waiting()` future to `graceful_shutdown` and
    // used `tokio::select!` to race against the signal. On signal, the `waiting()`
    // future was dropped, which dropped the RunningService. The Drop impl
    // triggers async cancellation via a DropGuard, but by then the tokio runtime
    // is shutting down and the blocking stdin reader is never closed -- ghost process.
    //
    // New approach: get the cancellation token BEFORE calling `waiting()`.
    // A spawned task monitors the shutdown signal and cancels the token, which
    // causes the rmcp service loop to exit and close the transport properly.
    // `waiting()` then returns normally with `QuitReason::Cancelled`.
    let cancel_token = running.cancellation_token();
    tokio::spawn(async move {
        shutdown::shutdown_signal().await;
        tracing::info!("received shutdown signal, cancelling MCP transport");
        cancel_token.cancel();
    });

    // Wait for the service to complete. This returns when either:
    // - The transport closes naturally (client disconnect) -> QuitReason::Closed
    // - The signal handler cancels the token -> QuitReason::Cancelled
    //
    // R-12 regression gate: QuitReason::Closed (stdin EOF) must reach graceful_shutdown.
    match running.waiting().await {
        Ok(reason) => tracing::info!(?reason, "MCP transport closed"),
        Err(e) => tracing::error!(error = %e, "MCP transport task failed"),
    }

    // Run lifecycle shutdown (vector dump, adapt save, DB compaction).
    // C-04: This is the graceful_shutdown call for stdio mode (separate from daemon path).
    shutdown::graceful_shutdown(lifecycle_handles).await?;

    tracing::info!("unimatrix server exited cleanly");
    Ok(())
}

/// Async entry point for bridge mode (new default no-subcommand path in vnc-005).
///
/// Connects Claude Code's stdio pipe to the running daemon's MCP UDS socket,
/// auto-starting the daemon if absent. The bridge carries no Unimatrix
/// capabilities (C-06); all auth enforcement lives in the daemon.
#[tokio::main]
async fn tokio_main_bridge(cli: Cli) -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing. Bridge logs go to stderr (stdout is for MCP protocol).
    // RUST_LOG override: RUST_LOG=info,unimatrix_server::obs=debug enables UDS observation logs
    // To silence obs logs (default): RUST_LOG unset or RUST_LOG=info
    let default_level = if cli.verbose { "debug" } else { "info" };
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .map(|f| f.add_directive("unimatrix=info".parse().unwrap()))
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new(default_level));
    tracing_subscriber::fmt()
        .log_internal_errors(false)
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    tracing::debug!("bridge mode starting");

    // Resolve project paths (needed for mcp_socket_path, pid_path, log_path).
    let paths = project::ensure_data_directory(cli.project_dir.as_deref(), None)
        .map_err(|e| ServerError::ProjectInit(e.to_string()))?;

    tracing::debug!(
        mcp_socket = %paths.mcp_socket_path.display(),
        "bridge connecting to daemon"
    );

    // Delegate to the bridge module (Component 6).
    unimatrix_server::bridge::run_bridge(&paths).await?;

    Ok(())
}

// ---------------------------------------------------------------------------
// Shared startup helper (#635)
// ---------------------------------------------------------------------------

/// Consolidated config load, provenance logging, allowlist construction, and
/// domain pack category filtering. Called by both daemon and stdio entry points.
///
/// Returns the effective config, the category allowlist (Arc-wrapped), and the
/// domain pack registry (Arc-wrapped). Logs provenance at appropriate levels:
/// INFO for loaded/global-not-found, WARN for project-not-found, WARN for home directory absent.
// rationale: one-off internal loader return; the 4-tuple is consumed immediately at the
// single call site, so a named type alias would add indirection without reuse.
#[allow(clippy::type_complexity)]
fn load_config_and_build_allowlist(
    data_dir: &Path,
) -> Result<
    (
        UnimatrixConfig,
        Arc<CategoryAllowlist>,
        Arc<DomainPackRegistry>,
        Vec<unimatrix_server::http::ProjectSlug>,
    ),
    ServerError,
> {
    // ── dsn-001: Load external config ─────────────────────────────────────────────
    // dirs::home_dir() returns None in rootless/container environments.
    // When None: log a warning and proceed with compiled defaults (R-15).
    //
    // vnc-034 Wave 2: `load_config` returns the validated, deduped `[[projects]]`
    // slugs (`Vec<ProjectSlug>`) alongside the effective config. Surface them so the
    // HTTP listener wiring can build the per-slug `MultiProjectRouter`. Empty when
    // `[[projects]]` is absent (single-project backward-compat) or on config-load
    // fallback (compiled defaults declare no projects).
    let (config, project_slugs) = match dirs::home_dir() {
        Some(home) => match load_config(&home, data_dir) {
            Ok(result) => {
                log_config_provenance(&result.provenance);
                tracing::info!(preset = ?result.config.profile.preset, "config loaded");
                (result.config, result.projects)
            }
            Err(
                e @ unimatrix_server::infra::config::ConfigError::InvalidLegacyTokenOverride {
                    ..
                },
            ) => {
                // vnc-050 ADR-001: a bad override is a boot error, never a fallback.
                return Err(ServerError::Config(e.to_string()));
            }
            Err(e) => {
                tracing::error!(
                    error = %e,
                    "CONFIG LOAD FAILED: {e} — falling back to compiled defaults. \
                     Review the config file for syntax errors."
                );
                (fallback_config()?, Vec::new())
            }
        },
        None => {
            tracing::warn!("home directory not found; using compiled defaults (R-15)");
            (fallback_config()?, Vec::new())
        }
    };

    // Initialize category allowlist from config (dsn-001).
    let knowledge_categories: Vec<String> = config.knowledge.categories.clone();
    let adaptive_categories: Vec<String> = config.knowledge.adaptive_categories.clone();
    let categories = Arc::new(CategoryAllowlist::from_categories_with_policy(
        knowledge_categories,
        adaptive_categories,
    ));

    // Build DomainPackRegistry from [observation] config (col-023 ADR-002).
    // The built-in claude-code pack is always loaded; TOML stanzas are merged in.
    let observation_registry = {
        let packs: Vec<DomainPack> = config
            .observation
            .domain_packs
            .iter()
            .map(domain_pack_from_config)
            .collect();
        let reg = DomainPackRegistry::new(packs).map_err(|e| {
            ServerError::ProjectInit(format!("domain pack registry init failed: {e}"))
        })?;
        // Filter domain pack categories against the operator-configured allowlist (#635).
        // Categories not in the allowlist are dropped with a warning — NOT added.
        for pack in reg.iter_packs() {
            for category in &pack.categories {
                if categories.validate(category).is_err() {
                    tracing::warn!(
                        category = %category,
                        domain = %pack.source_domain,
                        "domain pack category not in operator allowlist; dropped"
                    );
                }
            }
        }
        Arc::new(reg)
    };

    // Log effective config values for operator observability.
    tracing::info!(
        categories = ?config.knowledge.categories,
        boosted_categories = ?config.knowledge.boosted_categories,
        adaptive_categories = ?config.knowledge.adaptive_categories,
        preset = ?config.profile.preset,
        "effective config"
    );

    Ok((config, categories, observation_registry, project_slugs))
}

/// Log provenance of each config source at appropriate levels.
/// Compiled-default config with the legacy-token env override still applied
/// (vnc-050 ADR-001). The compiled default leaves the host token off (#1088).
fn fallback_config() -> Result<UnimatrixConfig, ServerError> {
    let mut config = UnimatrixConfig::default();
    unimatrix_server::infra::legacy_token_config::apply_legacy_token_env(&mut config)
        .map_err(|e| ServerError::Config(e.to_string()))?;
    Ok(config)
}

fn log_config_provenance(provenance: &ConfigProvenance) {
    match &provenance.global {
        SourceStatus::Loaded { path } => {
            tracing::info!(path = %path.display(), "defaults config loaded (global)");
        }
        SourceStatus::NotFound { path } => {
            tracing::info!(path = %path.display(), "defaults config not found (global); using compiled defaults");
        }
        SourceStatus::NotApplicable => {}
    }
    match &provenance.project {
        SourceStatus::Loaded { path } => {
            tracing::info!(path = %path.display(), "primary config loaded (per-project)");
        }
        SourceStatus::NotFound { path } => {
            tracing::warn!(path = %path.display(), "primary config not found (per-project); write default with 'unimatrix config'");
        }
        SourceStatus::NotApplicable => {}
    }
    match &provenance.env_override {
        SourceStatus::Loaded { path } => {
            tracing::info!(path = %path.display(), "env override config loaded (UNIMATRIX_CONFIG)");
        }
        SourceStatus::NotFound { path } => {
            tracing::warn!(path = %path.display(), "UNIMATRIX_CONFIG set but file not found");
        }
        SourceStatus::NotApplicable => {}
    }
}

// ---------------------------------------------------------------------------
// Utility functions
// ---------------------------------------------------------------------------

/// Print version string to stdout and exit.
///
/// When `--project-dir` is provided, also pre-creates the data directory and
/// database (used by `npx unimatrix init` to ensure DB exists before first run),
/// then writes a default config.toml to the per-project data directory.
///
/// `force`: when true, overwrites an existing config.toml with the annotated defaults.
fn handle_version(
    project_dir: Option<PathBuf>,
    force: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(dir) = project_dir {
        let paths = project::ensure_data_directory(Some(&dir), None)
            .map_err(|e| ServerError::ProjectInit(e.to_string()))?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let _store = rt
            .block_on(Store::open(
                &paths.db_path,
                unimatrix_store::PoolConfig::default(),
            ))
            .map_err(|e| ServerError::Core(CoreError::Store(e)))?;
        eprintln!("database initialized at {}", paths.db_path.display());

        // Write default config.toml to the per-project data directory (#626).
        let config_path = paths.data_dir.join("config.toml");
        write_default_config_if_absent(&config_path, force);
        if config_path.exists() {
            eprintln!("config.toml at {}", config_path.display());
        }
    }

    println!("unimatrix {}", env!("CARGO_PKG_VERSION"));
    Ok(())
}

/// Download ONNX model(s) to cache (crt-023: extended with --nli / --nli-model, AC-16).
///
/// When `nli = false` (default): downloads embedding model only (unchanged behavior).
/// When `nli = true`: downloads embedding model AND the specified NLI model, then
///   computes and prints the SHA-256 hash of the NLI ONNX file to stdout.
///
/// Progress messages go to stderr; hash output goes to stdout (operator captures via pipe).
fn handle_model_download(
    nli: bool,
    nli_model_name: Option<String>,
) -> Result<(), Box<dyn std::error::Error>> {
    // Step 1: Download embedding model (unchanged existing behavior).
    let embed_config = EmbedConfig::default();
    let cache_dir = embed_config.resolve_cache_dir();

    eprintln!(
        "Downloading ONNX embedding model to {}...",
        cache_dir.display()
    );

    let embed_model_dir = match unimatrix_embed::ensure_model(embed_config.model, &cache_dir) {
        Ok(model_dir) => {
            eprintln!("Embedding model ready: {}", model_dir.display());
            model_dir
        }
        Err(e) => {
            eprintln!("Embedding model download failed: {e}");
            return Err(Box::new(e));
        }
    };

    // Compute and output SHA-256 hash of the embedding model ONNX file (bugfix-651).
    let embed_onnx_path = embed_model_dir.join(embed_config.model.onnx_filename());
    eprintln!("Computing SHA-256 hash of {}...", embed_onnx_path.display());
    let embed_hash_hex = compute_file_sha256(&embed_onnx_path)?;
    println!("embedding: {}", embed_hash_hex);
    eprintln!();
    eprintln!("Add the following to your config.toml under [inference]:");
    eprintln!("  embedding_model_sha256 = \"{}\"", embed_hash_hex);

    // Step 2: If --nli flag not given, return here (existing behavior preserved).
    if !nli {
        return Ok(());
    }

    // Step 3: Resolve the NLI model variant.
    let nli_model: NliModel = {
        let name = nli_model_name.as_deref().unwrap_or("minilm2-q8");
        NliModel::from_config_name(name).ok_or_else(|| {
            eprintln!(
                "Error: unrecognized --nli-model value '{}'; valid: minilm2, minilm2-q8, deberta, deberta-q8",
                name
            );
            format!("unrecognized nli-model: {name}")
        })?
    };

    // Step 4: Download the NLI model via ensure_nli_model (mirrors ensure_model pattern).
    eprintln!(
        "Downloading NLI model '{}' to {}...",
        nli_model.model_id(),
        cache_dir.display()
    );

    let model_dir = match unimatrix_embed::ensure_nli_model(nli_model, &cache_dir) {
        Ok(dir) => {
            eprintln!("NLI model ready: {}", dir.display());
            dir
        }
        Err(e) => {
            eprintln!("NLI model download failed: {e}");
            return Err(Box::new(e));
        }
    };

    // Step 5: Compute SHA-256 hash of the ONNX file.
    let onnx_path = model_dir.join(nli_model.onnx_filename());
    eprintln!("Computing SHA-256 hash of {}...", onnx_path.display());
    let hash_hex = compute_file_sha256(&onnx_path)?;

    // Step 6: Print hash to stdout (operator copies to config.toml).
    // Format: prefixed with "nli:" for disambiguation from embedding hash.
    println!("nli: {}", hash_hex);

    // Step 7: Print guidance to stderr.
    eprintln!();
    eprintln!("Add the following to your config.toml under [inference]:");
    eprintln!("  nli_model_sha256 = \"{}\"", hash_hex);

    Ok(())
}

/// Compute the SHA-256 hash of a file and return as a lowercase hex string (64 chars).
///
/// Reads the file in 64 KB chunks to avoid loading the entire model into memory.
fn compute_file_sha256(path: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let file =
        std::fs::File::open(path).map_err(|e| format!("failed to open {}: {e}", path.display()))?;

    let mut reader = std::io::BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("failed to read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    let result = hasher.finalize();
    Ok(format!("{:x}", result))
}

/// Maximum number of database open attempts before giving up.
const DB_OPEN_MAX_ATTEMPTS: u32 = 3;

/// Base delay between database open retries (doubles each attempt).
const DB_OPEN_RETRY_BASE_MS: u64 = 1000;

/// Open the database store with retry on lock contention.
///
/// Retries up to `DB_OPEN_MAX_ATTEMPTS` times with exponential backoff
/// (1s, 2s, 4s). This gives a stale process time to release the SQLite
/// lock after receiving SIGTERM in `handle_stale_pid_file` (#146).
async fn open_store_with_retry(
    db_path: &std::path::Path,
) -> Result<Arc<Store>, Box<dyn std::error::Error>> {
    let mut last_err = None;
    for attempt in 1..=DB_OPEN_MAX_ATTEMPTS {
        match Store::open(db_path, unimatrix_store::PoolConfig::default()).await {
            Ok(store) => {
                if attempt > 1 {
                    tracing::info!(attempt, "database opened after retry");
                }
                return Ok(Arc::new(store));
            }
            Err(e) => {
                if attempt < DB_OPEN_MAX_ATTEMPTS {
                    let delay_ms = DB_OPEN_RETRY_BASE_MS * 2u64.pow(attempt - 1);
                    tracing::warn!(
                        attempt,
                        max_attempts = DB_OPEN_MAX_ATTEMPTS,
                        delay_ms,
                        error = %e,
                        "database open failed, retrying"
                    );
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                }
                last_err = Some(e);
            }
        }
    }
    Err(Box::new(ServerError::Core(CoreError::Store(
        last_err.expect("at least one attempt was made"),
    ))))
}

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;

// vnc-040 (C6): per-slug provisioning-loop component tests. Separate child module so the
// per-slug-loop suite stays focused and `main_tests.rs` is not bloated past the cap.
#[cfg(test)]
#[path = "per_slug_loop_tests.rs"]
mod per_slug_loop_tests;

// vnc-041 (C4): global serve-time seed component tests. Separate child module so the
// C4 suite stays focused and `main_tests.rs` is not bloated past the cap.
#[cfg(test)]
#[path = "global_serve_seed_tests.rs"]
mod global_serve_seed_tests;

// vnc-046 Wave 4 (ADR-003): per-slug isolation boot-assertion (Guard 1) + wiring-pin
// tests. Separate child module so the suite stays focused and main_tests.rs is not
// bloated. (Guard 2, the compile-time field census, lives in the lib crate.)
#[cfg(test)]
#[path = "main_boot_assertion_tests.rs"]
mod boot_assertion_tests;
