//! Cycle review index persistence for crt-033.
//!
//! Provides memoized storage for `context_cycle_review` results.
//! The `cycle_review_index` table is a keyed archive (one row per feature_cycle)
//! allowing idempotent retrospective report retrieval and a purge gate for GH #409.
//!
//! All read methods use `read_pool()`. The write method uses `write_pool_server()`
//! directly in the caller's async context — MUST NOT be called from `spawn_blocking`
//! (ADR-001, entries #2266, #2249).

use sqlx::Row;

use crate::db::SqlxStore;
use crate::error::{Result, StoreError};

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Unified schema version covering both `RetrospectiveReport` serialization
/// format and hotspot detection rule logic.
///
/// Defined here only — no import from `unimatrix-observe`, no definition in
/// `tools.rs` (C-04, FR-12, ADR-002).
///
/// Bump policy:
///   - Bump when any field on `RetrospectiveReport` or a nested type changes
///     JSON round-trip fidelity (add, remove, rename).
///   - Bump when any hotspot detection rule in `unimatrix-observe` changes logic.
///   - Do NOT bump for threshold-only changes that leave stored results valid.
///   - crt-047: bumped 1 → 2 to trigger stale-record advisory for all rows
///     written before curation health columns were added.
///   - crt-049: bumped 2 → 3; adding explicit_read_count, explicit_read_by_category,
///     and redefining total_served (search exposures no longer contribute).
///   - #750: bumped 3 → 4; the per-session aggregation read-path was re-grounded
///     from the retired `PreToolUse` event onto `PostToolUse` (ADR-004 / vnc-028).
///     Stored reviews computed under the PreToolUse filter carry believable-zero
///     per-session Calls/Tools/Knowledge/context_reload; the bump flags them stale
///     so the schema-mismatch path fires. NOTE (#750, ADR-002 amended): staleness
///     is NO LONGER advisory-only. On a stale schema_version the handler now
///     GUARDED-RECOMPUTES: if the source observation data is still present
///     (`!attributed.is_empty()`) it recomputes via the full pipeline and the
///     single store_cycle_review() writer; if the data has been purged it RETAINS
///     the stored summary untouched and surfaces a distinct "source purged, cannot
///     recompute" advisory (never the old "use force=true" string, which would not
///     help). The recompute routes through the existing writer so empty-clobber is
///     structurally impossible. Same-version reads keep the original
///     stored-record-served / no-recompute behaviour.
///   - crt-055: bumped 4 → 5; adds rank-1/2/3 aggregate columns, dual reload
///     (context_reload_pct basis points, compaction_count, compaction_reread_count),
///     and the transcript fold (transcript_* + signal_class_counts_json). These change
///     CycleReviewRecord JSON round-trip fidelity, so pre-v5 rows are flagged stale and
///     recomputed via #758 guarded-recompute when source data is present.
///   - vnc-047: bumped 5 → 6; adds `RetrospectiveReport.tags` (opaque run-identity labels
///     read from `cycle_tags` at review time). A round-trip FIDELITY STAMP — NO DB migration.
///     `#[serde(default)]` on the field makes v5 blobs (no `tags` key) backward-readable as an
///     empty vec (AC-08 no-back-fill is non-fatal).
pub const SUMMARY_SCHEMA_VERSION: u32 = 6;

/// 4MB ceiling for stored `summary_json` (NFR-03).
const SUMMARY_JSON_MAX_BYTES: usize = 4 * 1024 * 1024;

/// Coalesce an empty `signal_class_counts_json` to the canonical empty JSON
/// object `"{}"` (ADR-007). `String::default()` is `""`, but the DB column is
/// `TEXT NOT NULL DEFAULT '{}'`; binding `""` on write or reading it back would
/// break the round-trip contract and the count-map parse. The writer always
/// binds a valid JSON object via this helper; the read mapper applies the same
/// coalesce so pre-v5 / default rows read back as `"{}"`, never empty.
fn coalesce_json(s: &str) -> &str {
    if s.is_empty() { "{}" } else { s }
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/// A single row from the `cycle_review_index` table.
///
/// Stores the full memoized `RetrospectiveReport` JSON for a feature cycle.
/// `raw_signals_available` is `i32` (not `bool`) to match sqlx's SQLite
/// INTEGER→i32 binding. Consumers that need bool semantics use
/// `record.raw_signals_available != 0`.
///
/// The seven curation health fields (`corrections_total`, `corrections_agent`,
/// `corrections_human`, `corrections_system`, `deprecations_total`,
/// `orphan_deprecations`, `first_computed_at`) were added in crt-047 (v24).
/// Pre-v24 rows migrated by `migration.rs` will have DEFAULT 0 for all seven.
/// `Default` is derived so callers that construct the struct with partial field
/// syntax can use `..Default::default()` for the new fields.
#[derive(Debug, Clone, Default)]
pub struct CycleReviewRecord {
    /// Primary key — matches `cycle_events.cycle_id`.
    pub feature_cycle: String,
    /// `SUMMARY_SCHEMA_VERSION` at compute time. Used to detect stale records.
    pub schema_version: u32,
    /// Unix timestamp seconds when this record was computed.
    pub computed_at: i64,
    /// SQLite INTEGER: 1 = live signals present, 0 = signals purged (GH #409).
    pub raw_signals_available: i32,
    /// Full `RetrospectiveReport` JSON. No `evidence_limit` truncation applied.
    pub summary_json: String,

    // --- crt-047 curation health fields (v24) ---
    /// Sum of `corrections_agent + corrections_human`. Stored as a column for
    /// baseline window queries; `corrections_system` is excluded from this total.
    pub corrections_total: i64,
    /// Count of corrections where `trust_source = 'agent'` in the cycle window.
    pub corrections_agent: i64,
    /// Count of corrections where `trust_source IN ('human', 'privileged')`.
    pub corrections_human: i64,
    /// Count of corrections for all other `trust_source` values (informational only;
    /// excluded from `corrections_total` and σ baseline computation).
    pub corrections_system: i64,
    /// All entries with `status = 'deprecated'` in the cycle window (orphan + chain).
    pub deprecations_total: i64,
    /// Entries deprecated AND `superseded_by IS NULL` in the cycle window.
    pub orphan_deprecations: i64,
    /// Unix timestamp seconds set once on the first INSERT; never updated on
    /// subsequent overwrites (ADR-001, crt-047). Pre-crt-047 rows keep DEFAULT 0
    /// after migration — do NOT "fix" this on `force=true` of historical rows.
    /// Rows with `first_computed_at = 0` are excluded from baseline window queries.
    pub first_computed_at: i64,

    // --- crt-055 v5 aggregate columns ---
    // Every metric field is `i64` (INTEGER) — no `f64`/REAL anywhere (Constraint 10,
    // ADR-005 #5047). No content field (structural leak gate, Constraint 5). Pre-v5
    // rows migrated by `migration.rs` carry DEFAULT 0 / "{}" until guarded recompute
    // refreshes them (Component 2). `Default` is derived so callers keep
    // `..Default::default()`.
    //
    // --- rank-1 phase aggregates (cycle_events) ---
    /// Declared phases in the cycle (rank-1).
    pub phase_count: i64,
    /// Phase-end transitions in the cycle (rank-1).
    pub phase_transition_count: i64,
    /// Phase re-entries / rework loops (rank-1).
    pub phase_rework_count: i64,
    /// Declared-but-never-closed phases (#556, rank-1).
    pub phase_unclosed_count: i64,
    /// Σ closed-phase durations in seconds (rank-1).
    pub phase_total_duration_secs: i64,
    // --- rank-2 rework ratio (SessionRecord.outcome) — num/den pair, never pre-divided ---
    /// Rework/failure sessions in the cycle (rank-2 numerator).
    pub rework_session_count: i64,
    /// Total sessions in the cycle (rank-2 denominator).
    pub total_session_count: i64,
    // --- rank-3 knowledge reuse (#320 query_log ∪ injection_log) ---
    /// All-served knowledge-reuse count over `query_log ∪ injection_log` (rank-3, #320).
    pub knowledge_reuse_served_count: i64,
    // --- transcript fold (ActivitySnapshot, summed across held sessions; ADR-007) ---
    /// Σ `ActivitySnapshot.bytes_total` across held sessions (bytes, not tokens).
    pub transcript_bytes_total: i64,
    /// Σ `ActivitySnapshot.delta_count` across held sessions.
    pub transcript_delta_count: i64,
    /// Σ `ActivitySnapshot.class_counts[0]` (error). Coarse/directional (ADR-003).
    pub transcript_error_count: i64,
    /// Σ `ActivitySnapshot.class_counts[1]` (refusal). Coarse/directional (ADR-003).
    pub transcript_refusal_count: i64,
    /// Full `class_name → count` JSON map. DB column DEFAULT is `'{}'`, but
    /// `String::default()` is `""`; the read mapper coalesces `""` → `"{}"` and the
    /// writer always binds a valid JSON object (ADR-007). Coarse/directional (ADR-003).
    pub signal_class_counts_json: String,
    // --- dual reload + compaction (ADR-005 / ADR-006) ---
    /// COUNT of attributed `compaction_events` rows for the cycle.
    pub compaction_count: i64,
    /// Within-cycle post-compaction overlap reads (`read_ts_secs > compacted_at`).
    pub compaction_reread_count: i64,
    /// Cross-session reload, stored as basis points 0–10000 (`round(fraction × 10000)`).
    /// INTEGER, not REAL — the float-bind footgun (#4529/#4533) is designed out.
    pub context_reload_pct: i64,
}

/// Store-local projection from ENTRIES for curation snapshot computation.
///
/// Produced by `get_curation_snapshot()` and mapped to `CurationSnapshot`
/// by the server layer. Fields use `i64` because SQLite COUNT/SUM returns
/// `i64`; the server layer clamps negatives to zero before converting to `u32`.
#[derive(Debug, Clone)]
pub struct CurationSnapshotRow {
    pub corrections_agent: i64,
    pub corrections_human: i64,
    pub corrections_system: i64,
    pub deprecations_total: i64,
    pub orphan_deprecations: i64,
}

/// Slim projection from `cycle_review_index` for baseline computation.
///
/// Produced by `get_curation_baseline_window()`. `schema_version` is included
/// so callers can distinguish rows written before crt-047 (schema_version < 2,
/// all snapshot fields = DEFAULT 0) from real zero-correction cycles
/// (schema_version = 2, all zeros are genuine measured zeros).
#[derive(Debug, Clone)]
pub struct CurationBaselineRow {
    pub corrections_total: i64,
    pub corrections_agent: i64,
    pub corrections_human: i64,
    pub deprecations_total: i64,
    pub orphan_deprecations: i64,
    /// `schema_version` from the row — used to exclude legacy DEFAULT-0 rows
    /// when `schema_version < 2` AND all snapshot columns equal zero.
    /// A real zero-correction cycle at `schema_version = 2` IS included.
    pub schema_version: i64,
}

// ---------------------------------------------------------------------------
// Store methods
// ---------------------------------------------------------------------------

impl SqlxStore {
    /// Look up a stored cycle review by `feature_cycle`.
    ///
    /// Uses `read_pool()` — read-only query, no write contention (entry #3619).
    ///
    /// Returns `None` if no row exists for the given `feature_cycle`.
    /// Returns `Err` only on genuine SQL infrastructure failure.
    ///
    /// On `Err` at the call site: treat as a cache miss (fall through to full
    /// pipeline computation). Do NOT abort the handler on a read failure.
    pub async fn get_cycle_review(&self, feature_cycle: &str) -> Result<Option<CycleReviewRecord>> {
        let row = sqlx::query(
            "SELECT feature_cycle, schema_version, computed_at, \
                    raw_signals_available, summary_json, \
                    corrections_total, corrections_agent, corrections_human, \
                    corrections_system, deprecations_total, orphan_deprecations, \
                    first_computed_at, \
                    phase_count, phase_transition_count, phase_rework_count, \
                    phase_unclosed_count, phase_total_duration_secs, \
                    rework_session_count, total_session_count, \
                    knowledge_reuse_served_count, transcript_bytes_total, \
                    transcript_delta_count, transcript_error_count, \
                    transcript_refusal_count, signal_class_counts_json, \
                    compaction_count, compaction_reread_count, context_reload_pct \
             FROM cycle_review_index \
             WHERE feature_cycle = ?1",
        )
        .bind(feature_cycle)
        .fetch_optional(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        match row {
            None => Ok(None),
            Some(r) => {
                // Coalesce "" → "{}" for signal_class_counts_json (ADR-007): the DB
                // column DEFAULT is '{}', but a row written before the writer always
                // binds a JSON object could read back an empty string. Normalize on read.
                let signal_class_counts_json = coalesce_json(&r.get::<String, _>(24)).to_string();
                Ok(Some(CycleReviewRecord {
                    feature_cycle: r.get::<String, _>(0),
                    schema_version: r.get::<i64, _>(1) as u32,
                    computed_at: r.get::<i64, _>(2),
                    raw_signals_available: r.get::<i32, _>(3),
                    summary_json: r.get::<String, _>(4),
                    corrections_total: r.get::<i64, _>(5),
                    corrections_agent: r.get::<i64, _>(6),
                    corrections_human: r.get::<i64, _>(7),
                    corrections_system: r.get::<i64, _>(8),
                    deprecations_total: r.get::<i64, _>(9),
                    orphan_deprecations: r.get::<i64, _>(10),
                    first_computed_at: r.get::<i64, _>(11),
                    phase_count: r.get::<i64, _>(12),
                    phase_transition_count: r.get::<i64, _>(13),
                    phase_rework_count: r.get::<i64, _>(14),
                    phase_unclosed_count: r.get::<i64, _>(15),
                    phase_total_duration_secs: r.get::<i64, _>(16),
                    rework_session_count: r.get::<i64, _>(17),
                    total_session_count: r.get::<i64, _>(18),
                    knowledge_reuse_served_count: r.get::<i64, _>(19),
                    transcript_bytes_total: r.get::<i64, _>(20),
                    transcript_delta_count: r.get::<i64, _>(21),
                    transcript_error_count: r.get::<i64, _>(22),
                    transcript_refusal_count: r.get::<i64, _>(23),
                    signal_class_counts_json,
                    compaction_count: r.get::<i64, _>(25),
                    compaction_reread_count: r.get::<i64, _>(26),
                    context_reload_pct: r.get::<i64, _>(27),
                }))
            }
        }
    }

    /// Write or overwrite a cycle review record using a two-step upsert.
    ///
    /// Uses `write_pool_server()` directly in the caller's async context.
    /// MUST NOT be called from `spawn_blocking` — sqlx async queries require an
    /// async context; `block_in_place` risks pool starvation (ADR-001, #2266, #2249).
    ///
    /// **Two-step upsert** (ADR-001, crt-047): plain `INSERT OR REPLACE` deletes
    /// then reinserts the row, which would reset `first_computed_at` to the new
    /// value on every force=true overwrite. Instead:
    ///
    /// 1. Read existing `first_computed_at` (if any).
    /// 2. No existing row: INSERT with `first_computed_at` from `record`.
    /// 3. Existing row: UPDATE all mutable columns; `first_computed_at` is
    ///    intentionally excluded from the SET clause (first write wins).
    ///
    /// Edge case: pre-crt-047 rows have `first_computed_at = 0` from migration
    /// DEFAULT 0. On force=true for historical cycles those rows keep `0` — they
    /// remain excluded from `get_curation_baseline_window()`. Do NOT overwrite
    /// `first_computed_at` with a real timestamp for these rows.
    ///
    /// Enforces the 4MB ceiling on `summary_json` before any DB call (NFR-03).
    /// Returns `Err` (not panic) when the ceiling is exceeded.
    pub async fn store_cycle_review(&self, record: &CycleReviewRecord) -> Result<()> {
        // 4MB ceiling check (NFR-03). Return Err, not panic.
        if record.summary_json.len() > SUMMARY_JSON_MAX_BYTES {
            return Err(StoreError::InvalidInput {
                field: "summary_json".to_string(),
                reason: format!(
                    "summary_json exceeds 4MB ceiling ({} bytes)",
                    record.summary_json.len()
                ),
            });
        }

        // Acquire write connection from write_pool_server().
        // This is a direct pool acquire — not spawn_blocking, not block_in_place.
        // The handler's async context drives the await (ADR-001).
        let mut conn = self
            .write_pool_server()
            .acquire()
            .await
            .map_err(|e| StoreError::Database(e.into()))?;

        // Step 1: Check whether a row already exists and read existing first_computed_at.
        // Uses the same write connection to avoid a TOCTOU race — write_pool_server
        // is a single-connection serializer, so no other writer can interleave here.
        let existing_first_computed_at: Option<i64> = sqlx::query_scalar::<_, i64>(
            "SELECT first_computed_at FROM cycle_review_index WHERE feature_cycle = ?1",
        )
        .bind(&record.feature_cycle)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        match existing_first_computed_at {
            None => {
                // Step 2a: No existing row — INSERT with first_computed_at from record.
                // record.first_computed_at is set by the caller (context_cycle_review)
                // to cycle_start_ts if available, or to now() as fallback.
                sqlx::query(
                    "INSERT INTO cycle_review_index \
                         (feature_cycle, schema_version, computed_at, \
                          raw_signals_available, summary_json, \
                          corrections_total, corrections_agent, corrections_human, \
                          corrections_system, deprecations_total, orphan_deprecations, \
                          first_computed_at, \
                          phase_count, phase_transition_count, phase_rework_count, \
                          phase_unclosed_count, phase_total_duration_secs, \
                          rework_session_count, total_session_count, \
                          knowledge_reuse_served_count, transcript_bytes_total, \
                          transcript_delta_count, transcript_error_count, \
                          transcript_refusal_count, signal_class_counts_json, \
                          compaction_count, compaction_reread_count, context_reload_pct) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, \
                             ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, \
                             ?24, ?25, ?26, ?27, ?28)",
                )
                .bind(&record.feature_cycle)
                .bind(record.schema_version as i64)
                .bind(record.computed_at)
                .bind(record.raw_signals_available)
                .bind(&record.summary_json)
                .bind(record.corrections_total)
                .bind(record.corrections_agent)
                .bind(record.corrections_human)
                .bind(record.corrections_system)
                .bind(record.deprecations_total)
                .bind(record.orphan_deprecations)
                .bind(record.first_computed_at)
                // crt-055 v5 columns (?13..?28). Order MUST match the SELECT in
                // get_cycle_review and the UPDATE SET clause below.
                .bind(record.phase_count)
                .bind(record.phase_transition_count)
                .bind(record.phase_rework_count)
                .bind(record.phase_unclosed_count)
                .bind(record.phase_total_duration_secs)
                .bind(record.rework_session_count)
                .bind(record.total_session_count)
                .bind(record.knowledge_reuse_served_count)
                .bind(record.transcript_bytes_total)
                .bind(record.transcript_delta_count)
                .bind(record.transcript_error_count)
                .bind(record.transcript_refusal_count)
                .bind(coalesce_json(&record.signal_class_counts_json))
                .bind(record.compaction_count)
                .bind(record.compaction_reread_count)
                .bind(record.context_reload_pct)
                .execute(&mut *conn)
                .await
                .map_err(|e| StoreError::Database(e.into()))?;
            }
            Some(_preserved_first_computed_at) => {
                // Step 2b: Existing row found — UPDATE all mutable columns.
                // first_computed_at is intentionally excluded from the SET clause (ADR-001).
                //
                // Edge case for pre-crt-047 rows (force=true on historical cycles):
                // _preserved_first_computed_at will be 0 (from migration DEFAULT 0).
                // We do NOT overwrite it with a real timestamp. The row remains excluded
                // from get_curation_baseline_window() (WHERE first_computed_at > 0).
                // This is intentional per ADR-001 — no backfilling of historical rows.
                sqlx::query(
                    "UPDATE cycle_review_index \
                     SET schema_version              = ?2, \
                         computed_at                 = ?3, \
                         raw_signals_available       = ?4, \
                         summary_json                = ?5, \
                         corrections_total           = ?6, \
                         corrections_agent           = ?7, \
                         corrections_human           = ?8, \
                         corrections_system          = ?9, \
                         deprecations_total          = ?10, \
                         orphan_deprecations         = ?11, \
                         phase_count                 = ?12, \
                         phase_transition_count      = ?13, \
                         phase_rework_count          = ?14, \
                         phase_unclosed_count        = ?15, \
                         phase_total_duration_secs   = ?16, \
                         rework_session_count        = ?17, \
                         total_session_count         = ?18, \
                         knowledge_reuse_served_count = ?19, \
                         transcript_bytes_total      = ?20, \
                         transcript_delta_count      = ?21, \
                         transcript_error_count      = ?22, \
                         transcript_refusal_count    = ?23, \
                         signal_class_counts_json    = ?24, \
                         compaction_count            = ?25, \
                         compaction_reread_count     = ?26, \
                         context_reload_pct          = ?27 \
                     WHERE feature_cycle = ?1",
                )
                // Note: first_computed_at is NOT in the SET clause (ADR-001, crt-047).
                .bind(&record.feature_cycle)
                .bind(record.schema_version as i64)
                .bind(record.computed_at)
                .bind(record.raw_signals_available)
                .bind(&record.summary_json)
                .bind(record.corrections_total)
                .bind(record.corrections_agent)
                .bind(record.corrections_human)
                .bind(record.corrections_system)
                .bind(record.deprecations_total)
                .bind(record.orphan_deprecations)
                // crt-055 v5 columns (?12..?27). Same order/coalesce as the INSERT.
                // Every v5 column is bound on UPDATE too — a missing UPDATE bind would
                // silently leave stale values on a force=true re-review.
                .bind(record.phase_count)
                .bind(record.phase_transition_count)
                .bind(record.phase_rework_count)
                .bind(record.phase_unclosed_count)
                .bind(record.phase_total_duration_secs)
                .bind(record.rework_session_count)
                .bind(record.total_session_count)
                .bind(record.knowledge_reuse_served_count)
                .bind(record.transcript_bytes_total)
                .bind(record.transcript_delta_count)
                .bind(record.transcript_error_count)
                .bind(record.transcript_refusal_count)
                .bind(coalesce_json(&record.signal_class_counts_json))
                .bind(record.compaction_count)
                .bind(record.compaction_reread_count)
                .bind(record.context_reload_pct)
                .execute(&mut *conn)
                .await
                .map_err(|e| StoreError::Database(e.into()))?;
            }
        }

        Ok(())
    }

    /// Query ENTRIES to compute curation counts for a single feature cycle.
    ///
    /// Issues three read-only SELECT queries via `read_pool()` — correct pool for
    /// read-only workloads (fixes GH #535 write_pool_server() misuse).
    ///
    /// # Queries
    /// 1. Corrections by trust_source bucket, scoped to `feature_cycle`.
    /// 2. All deprecations in `[cycle_start_ts, review_ts]` window.
    /// 3. Orphan deprecations (status=1 AND superseded_by IS NULL) in the same window.
    ///
    /// Returns `CurationSnapshotRow` with raw i64 counts. The server layer
    /// maps to `CurationSnapshot` (u32 fields) after clamping negatives to zero.
    pub async fn get_curation_snapshot(
        &self,
        feature_cycle: &str,
        cycle_start_ts: i64,
        review_ts: i64,
    ) -> Result<CurationSnapshotRow> {
        // Query 1: corrections by trust_source bucket, scoped to this feature_cycle.
        //
        // An entry "corrects" when `supersedes IS NOT NULL`.
        // ADR-002 bucketing:
        //   trust_source = 'agent'                  → corrections_agent
        //   trust_source IN ('human','privileged')  → corrections_human
        //   everything else                          → corrections_system (informational)
        //
        // Uses SUM(CASE WHEN ...) for broad SQLite compatibility rather than FILTER.
        // No AUDIT_LOG join (ADR-003).
        let corrections_row = sqlx::query(
            "SELECT
               SUM(CASE WHEN trust_source = 'agent' THEN 1 ELSE 0 END),
               SUM(CASE WHEN trust_source IN ('human', 'privileged') THEN 1 ELSE 0 END),
               SUM(CASE WHEN trust_source NOT IN ('agent', 'human', 'privileged') THEN 1 ELSE 0 END)
             FROM entries
             WHERE feature_cycle = ?1
               AND supersedes IS NOT NULL",
        )
        .bind(feature_cycle)
        .fetch_one(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        let corrections_agent: i64 = corrections_row.get::<Option<i64>, _>(0).unwrap_or(0);
        let corrections_human: i64 = corrections_row.get::<Option<i64>, _>(1).unwrap_or(0);
        let corrections_system: i64 = corrections_row.get::<Option<i64>, _>(2).unwrap_or(0);

        // Query 2: all deprecations in the cycle window (orphan + chain-deprecated).
        //
        // Attribution: entries.updated_at within [cycle_start_ts, review_ts].
        // SQLite stores Status as INTEGER: Active=0, Deprecated=1, Proposed=2, Quarantined=3.
        let deprecations_total_row = sqlx::query(
            "SELECT COUNT(*) FROM entries
             WHERE status = 1
               AND updated_at >= ?1
               AND updated_at <= ?2",
        )
        .bind(cycle_start_ts)
        .bind(review_ts)
        .fetch_one(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        let deprecations_total: i64 = deprecations_total_row.get::<i64, _>(0);

        // Query 3: orphan deprecations in the cycle window.
        //
        // Orphan = status=1 (Deprecated) AND superseded_by IS NULL AND updated_at in window.
        let orphan_row = sqlx::query(
            "SELECT COUNT(*) FROM entries
             WHERE status = 1
               AND superseded_by IS NULL
               AND updated_at >= ?1
               AND updated_at <= ?2",
        )
        .bind(cycle_start_ts)
        .bind(review_ts)
        .fetch_one(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        let orphan_deprecations: i64 = orphan_row.get::<i64, _>(0);

        Ok(CurationSnapshotRow {
            corrections_agent,
            corrections_human,
            corrections_system,
            deprecations_total,
            orphan_deprecations,
        })
    }

    /// Read the last `n` rows from `cycle_review_index` ordered by
    /// `first_computed_at DESC`.
    ///
    /// Excludes rows where `first_computed_at = 0`. These are legacy pre-v24 rows
    /// whose `first_computed_at` was set to DEFAULT 0 by the v23→v24 migration.
    /// They have no temporal anchor and must not influence the ordering or count
    /// of the baseline window. Operators can populate a real `first_computed_at`
    /// by running `context_cycle_review force=true` on each historical cycle.
    ///
    /// Uses `read_pool()` — read-only query (pool discipline per architecture).
    /// Returns `Ok(vec![])` when no qualifying rows exist. Never returns `Err`
    /// for an empty result — only for SQL infrastructure failures.
    pub async fn get_curation_baseline_window(&self, n: usize) -> Result<Vec<CurationBaselineRow>> {
        let rows = sqlx::query(
            "SELECT corrections_total, corrections_agent, corrections_human, \
                    deprecations_total, orphan_deprecations, schema_version \
             FROM cycle_review_index \
             WHERE first_computed_at > 0 \
             ORDER BY first_computed_at DESC \
             LIMIT ?1",
        )
        .bind(n as i64)
        .fetch_all(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        let result = rows
            .into_iter()
            .map(|r| CurationBaselineRow {
                corrections_total: r.get::<i64, _>(0),
                corrections_agent: r.get::<i64, _>(1),
                corrections_human: r.get::<i64, _>(2),
                deprecations_total: r.get::<i64, _>(3),
                orphan_deprecations: r.get::<i64, _>(4),
                schema_version: r.get::<i64, _>(5),
            })
            .collect::<Vec<_>>();

        Ok(result)
    }

    /// Return cycle IDs that have a `cycle_start` event in the K-window but no
    /// stored review in `cycle_review_index`.
    ///
    /// Uses `read_pool()` — read-only set-difference query (ADR-004, entry #3619).
    /// Pre-`cycle_events` cycles (no `cycle_events` rows) are excluded by definition.
    /// `SELECT DISTINCT` prevents duplicates when multiple `cycle_start` events
    /// exist for the same `cycle_id` (RISK-TEST-STRATEGY edge case).
    ///
    /// `k_window_cutoff`: unix timestamp seconds = `now - PENDING_REVIEWS_K_WINDOW_SECS`.
    /// Cycles with `cycle_start.timestamp < k_window_cutoff` are excluded.
    pub async fn pending_cycle_reviews(&self, k_window_cutoff: i64) -> Result<Vec<String>> {
        let rows = sqlx::query(
            "SELECT DISTINCT ce.cycle_id \
             FROM cycle_events ce \
             WHERE ce.event_type = 'cycle_start' \
               AND ce.timestamp >= ?1 \
               AND ce.cycle_id NOT IN (SELECT feature_cycle FROM cycle_review_index) \
             ORDER BY ce.cycle_id",
        )
        .bind(k_window_cutoff)
        .fetch_all(self.read_pool())
        .await
        .map_err(|e| StoreError::Database(e.into()))?;

        let cycle_ids: Vec<String> = rows
            .into_iter()
            .map(|row| row.get::<String, _>(0))
            .collect();

        Ok(cycle_ids)
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::open_test_store;

    // -----------------------------------------------------------------------
    // CRS-U-01 substitute: CycleReviewRecord store + retrieve round-trip
    //
    // CycleReviewRecord intentionally does NOT derive Serialize/Deserialize.
    // It is a DB-boundary type: handler code serializes the higher-level
    // RetrospectiveReport directly; serde on this struct is not needed and
    // would create a misleading serialization surface. The CRS-U-01 test plan
    // item (serde JSON round-trip) does not apply to the actual design.
    //
    // This test covers the equivalent concern: a fully-populated record stored
    // via store_cycle_review() and retrieved via get_cycle_review() must have
    // all fields byte-identical, including summary_json.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_cycle_review_record_round_trip() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let original = CycleReviewRecord {
            feature_cycle: "crt-033-serde-substitute".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_711_700_000,
            raw_signals_available: 1,
            summary_json:
                r#"{"feature_cycle":"crt-033-serde-substitute","schema_version":1,"hotspots":[]}"#
                    .to_string(),
            ..Default::default()
        };

        store
            .store_cycle_review(&original)
            .await
            .expect("store must succeed");

        let retrieved = store
            .get_cycle_review(&original.feature_cycle)
            .await
            .expect("get must not error")
            .expect("get must return Some after store");

        assert_eq!(
            retrieved.feature_cycle, original.feature_cycle,
            "feature_cycle must survive store/retrieve"
        );
        assert_eq!(
            retrieved.schema_version, original.schema_version,
            "schema_version must survive store/retrieve"
        );
        assert_eq!(
            retrieved.computed_at, original.computed_at,
            "computed_at must survive store/retrieve"
        );
        assert_eq!(
            retrieved.raw_signals_available, original.raw_signals_available,
            "raw_signals_available must survive store/retrieve"
        );
        assert_eq!(
            retrieved.summary_json, original.summary_json,
            "summary_json must survive store/retrieve byte-identical"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V6-U-01 (replaces CRS-V5-U-01): SUMMARY_SCHEMA_VERSION is 6
    // -----------------------------------------------------------------------

    #[test]
    fn test_summary_schema_version_is_6() {
        assert_eq!(
            SUMMARY_SCHEMA_VERSION, 6u32,
            "SUMMARY_SCHEMA_VERSION must be 6 (bumped in vnc-047: adds \
             RetrospectiveReport.tags opaque run-identity labels read from cycle_tags \
             at review time, changing CycleReviewRecord JSON round-trip fidelity; \
             #[serde(default)] keeps v5 blobs backward-readable)"
        );
    }

    // -----------------------------------------------------------------------
    // CRS-U-03: 4MB ceiling — over limit returns Err (not panic)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_store_cycle_review_4mb_ceiling_exceeded() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = CycleReviewRecord {
            feature_cycle: "crt-033-ceiling-test".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_700_000_000,
            raw_signals_available: 1,
            // One byte over the 4MB ceiling
            summary_json: "x".repeat(SUMMARY_JSON_MAX_BYTES + 1),
            ..Default::default()
        };

        let result = store.store_cycle_review(&record).await;
        assert!(
            result.is_err(),
            "store_cycle_review must return Err when summary_json exceeds 4MB"
        );

        // Verify it is the expected variant
        match result.unwrap_err() {
            StoreError::InvalidInput { field, reason } => {
                assert_eq!(field, "summary_json");
                assert!(
                    reason.contains("4MB ceiling"),
                    "error reason must mention 4MB ceiling, got: {reason}"
                );
            }
            other => panic!("expected InvalidInput, got: {other}"),
        }

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-U-04: 4MB ceiling — exactly at limit returns Ok
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_store_cycle_review_4mb_ceiling_boundary() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = CycleReviewRecord {
            feature_cycle: "crt-033-boundary-test".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_700_000_000,
            raw_signals_available: 1,
            // Exactly at the 4MB ceiling
            summary_json: "x".repeat(SUMMARY_JSON_MAX_BYTES),
            ..Default::default()
        };

        let result = store.store_cycle_review(&record).await;
        assert!(
            result.is_ok(),
            "store_cycle_review must return Ok when summary_json is exactly 4MB"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-01: get_cycle_review returns None for missing feature_cycle
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_cycle_review_missing_returns_none() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let result = store.get_cycle_review("nonexistent-cycle").await;
        assert!(result.is_ok(), "get_cycle_review must not error on miss");
        assert!(
            result.unwrap().is_none(),
            "get_cycle_review must return None for unknown feature_cycle"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-02: store then get returns identical record (round-trip)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_store_and_get_cycle_review_round_trip() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = CycleReviewRecord {
            feature_cycle: "crt-033-round-trip".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_700_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"feature_cycle":"crt-033-round-trip"}"#.to_string(),
            ..Default::default()
        };

        store
            .store_cycle_review(&record)
            .await
            .expect("store must succeed");

        let fetched = store
            .get_cycle_review(&record.feature_cycle)
            .await
            .expect("get must not error")
            .expect("get must return Some after store");

        assert_eq!(fetched.feature_cycle, record.feature_cycle);
        assert_eq!(fetched.schema_version, SUMMARY_SCHEMA_VERSION);
        assert_eq!(fetched.computed_at, record.computed_at);
        assert_eq!(fetched.raw_signals_available, 1);
        assert_eq!(fetched.summary_json, record.summary_json);

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // raw_signals_available = 0 round-trip (confirms i32 binding)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_raw_signals_available_zero_round_trip() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = CycleReviewRecord {
            feature_cycle: "crt-033-purged".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_700_000_001,
            raw_signals_available: 0,
            summary_json: r#"{"status":"purged"}"#.to_string(),
            ..Default::default()
        };

        store
            .store_cycle_review(&record)
            .await
            .expect("store with raw_signals_available=0 must succeed");

        let fetched = store
            .get_cycle_review("crt-033-purged")
            .await
            .expect("get must not error")
            .expect("must return Some");

        assert_eq!(
            fetched.raw_signals_available, 0,
            "raw_signals_available=0 must round-trip as 0 (sqlx INTEGER→i32 binding)"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-03: Two-step upsert overwrites mutable columns on prior record
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_store_cycle_review_overwrites_prior() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let v1 = CycleReviewRecord {
            feature_cycle: "crt-033-overwrite".to_string(),
            schema_version: 1,
            computed_at: 1_700_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"version":1}"#.to_string(),
            first_computed_at: 1_700_000_000,
            ..Default::default()
        };

        store.store_cycle_review(&v1).await.expect("first store");

        let v2 = CycleReviewRecord {
            feature_cycle: "crt-033-overwrite".to_string(),
            schema_version: 2,
            computed_at: 1_700_000_100,
            raw_signals_available: 1,
            summary_json: r#"{"version":2}"#.to_string(),
            first_computed_at: 1_700_000_999,
            ..Default::default()
        };

        store.store_cycle_review(&v2).await.expect("second store");

        let fetched = store
            .get_cycle_review("crt-033-overwrite")
            .await
            .expect("get must not error")
            .expect("must return Some");

        assert_eq!(
            fetched.computed_at, 1_700_000_100,
            "two-step upsert must overwrite prior record — computed_at must be T2"
        );
        assert_eq!(fetched.schema_version, 2);
        assert_eq!(fetched.summary_json, r#"{"version":2}"#);
        // first_computed_at must be from v1 (first write wins)
        assert_eq!(
            fetched.first_computed_at, 1_700_000_000,
            "first_computed_at must be from first write, not second write"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-04: pending_cycle_reviews — happy path set-difference
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_pending_cycle_reviews_returns_unreviewed_cycles() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;

        let one_day = 86_400_i64;
        let two_days = 2 * one_day;
        let ninety_days = 90 * one_day;

        // Insert two cycle_start events within the K-window
        store
            .insert_cycle_event(
                "feat-A",
                0,
                "cycle_start",
                None,
                None,
                None,
                now - one_day,
                None,
            )
            .await
            .expect("insert feat-A");
        store
            .insert_cycle_event(
                "feat-B",
                0,
                "cycle_start",
                None,
                None,
                None,
                now - two_days,
                None,
            )
            .await
            .expect("insert feat-B");

        // Store a review for feat-A only
        let review_a = CycleReviewRecord {
            feature_cycle: "feat-A".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: now,
            raw_signals_available: 1,
            summary_json: r#"{"reviewed":true}"#.to_string(),
            ..Default::default()
        };
        store
            .store_cycle_review(&review_a)
            .await
            .expect("store feat-A review");

        // K-window cutoff = now - 90 days
        let cutoff = now - ninety_days;
        let pending = store
            .pending_cycle_reviews(cutoff)
            .await
            .expect("pending_cycle_reviews must not error");

        assert_eq!(
            pending,
            vec!["feat-B".to_string()],
            "feat-A has a review; only feat-B must be in pending list"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-05: pending_cycle_reviews — empty when all reviewed
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_pending_cycle_reviews_empty_when_all_reviewed() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let one_day = 86_400_i64;
        let ninety_days = 90 * one_day;

        store
            .insert_cycle_event(
                "rev-A",
                0,
                "cycle_start",
                None,
                None,
                None,
                now - one_day,
                None,
            )
            .await
            .expect("insert rev-A");
        store
            .insert_cycle_event(
                "rev-B",
                0,
                "cycle_start",
                None,
                None,
                None,
                now - one_day,
                None,
            )
            .await
            .expect("insert rev-B");

        for fc in &["rev-A", "rev-B"] {
            let r = CycleReviewRecord {
                feature_cycle: fc.to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: now,
                raw_signals_available: 1,
                summary_json: r#"{}"#.to_string(),
                ..Default::default()
            };
            store.store_cycle_review(&r).await.expect("store review");
        }

        let cutoff = now - ninety_days;
        let pending = store
            .pending_cycle_reviews(cutoff)
            .await
            .expect("pending_cycle_reviews must not error");

        assert!(
            pending.is_empty(),
            "all cycles have reviews — pending list must be empty"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-06: pending_cycle_reviews excludes cycles outside K-window
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_pending_cycle_reviews_excludes_outside_k_window() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let one_day = 86_400_i64;
        let ninety_days = 90 * one_day;

        // 91 days ago — outside the 90-day K-window
        let old_ts = now - (91 * one_day);
        store
            .insert_cycle_event(
                "old-cycle",
                0,
                "cycle_start",
                None,
                None,
                None,
                old_ts,
                None,
            )
            .await
            .expect("insert old-cycle");

        let cutoff = now - ninety_days;
        let pending = store
            .pending_cycle_reviews(cutoff)
            .await
            .expect("pending_cycle_reviews must not error");

        assert!(
            pending.is_empty(),
            "old-cycle is outside the K-window — must not be in pending list"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-07: pending_cycle_reviews excludes cycles with only cycle_end events
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_pending_cycle_reviews_excludes_cycle_end_only() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let one_day = 86_400_i64;
        let ninety_days = 90 * one_day;

        store
            .insert_cycle_event(
                "end-only-cycle",
                0,
                "cycle_end",
                None,
                None,
                None,
                now - one_day,
                None,
            )
            .await
            .expect("insert cycle_end event");

        let cutoff = now - ninety_days;
        let pending = store
            .pending_cycle_reviews(cutoff)
            .await
            .expect("pending_cycle_reviews must not error");

        assert!(
            pending.is_empty(),
            "cycle_end-only event must not qualify — only cycle_start events count"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-08: pending_cycle_reviews K-window boundary is inclusive
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_pending_cycle_reviews_boundary_is_inclusive() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let ninety_days = 90 * 86_400_i64;

        // Timestamp exactly equals the cutoff
        let cutoff = now - ninety_days;
        store
            .insert_cycle_event(
                "boundary-cycle",
                0,
                "cycle_start",
                None,
                None,
                None,
                cutoff,
                None,
            )
            .await
            .expect("insert boundary-cycle");

        let pending = store
            .pending_cycle_reviews(cutoff)
            .await
            .expect("pending_cycle_reviews must not error");

        assert_eq!(
            pending,
            vec!["boundary-cycle".to_string()],
            "timestamp == cutoff must be inclusive (>= condition)"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-09: pending_cycle_reviews DISTINCT on multiple cycle_start events
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_pending_cycle_reviews_distinct_on_cycle_id() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        let one_day = 86_400_i64;
        let ninety_days = 90 * one_day;

        // Three cycle_start events for the same cycle_id
        for seq in 0..3_i64 {
            store
                .insert_cycle_event(
                    "dup-cycle",
                    seq,
                    "cycle_start",
                    None,
                    None,
                    None,
                    now - one_day,
                    None,
                )
                .await
                .expect("insert dup-cycle event");
        }

        let cutoff = now - ninety_days;
        let pending = store
            .pending_cycle_reviews(cutoff)
            .await
            .expect("pending_cycle_reviews must not error");

        assert_eq!(
            pending.len(),
            1,
            "DISTINCT must collapse three cycle_start events for the same cycle_id to one entry"
        );
        assert_eq!(pending[0], "dup-cycle");

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-I-10: concurrent store for same cycle — last writer wins, no error
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_concurrent_store_same_cycle_last_writer_wins() {
        use std::sync::Arc;

        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = Arc::new(open_test_store(&dir).await);

        let store_a = Arc::clone(&store);
        let store_b = Arc::clone(&store);

        let (r1, r2) = tokio::join!(
            async move {
                store_a
                    .store_cycle_review(&CycleReviewRecord {
                        feature_cycle: "concurrent-cycle".to_string(),
                        schema_version: SUMMARY_SCHEMA_VERSION,
                        computed_at: 1_000,
                        raw_signals_available: 1,
                        summary_json: r#"{"writer":"A"}"#.to_string(),
                        ..Default::default()
                    })
                    .await
            },
            async move {
                store_b
                    .store_cycle_review(&CycleReviewRecord {
                        feature_cycle: "concurrent-cycle".to_string(),
                        schema_version: SUMMARY_SCHEMA_VERSION,
                        computed_at: 2_000,
                        raw_signals_available: 1,
                        summary_json: r#"{"writer":"B"}"#.to_string(),
                        ..Default::default()
                    })
                    .await
            }
        );

        // Both must succeed (no error, no panic)
        assert!(r1.is_ok(), "concurrent write A must not error: {r1:?}");
        assert!(r2.is_ok(), "concurrent write B must not error: {r2:?}");

        // Exactly one row must exist
        let fetched = store
            .get_cycle_review("concurrent-cycle")
            .await
            .expect("get must not error")
            .expect("must have exactly one row");

        // The row must be valid (one of the two writers won)
        assert!(
            fetched.computed_at == 1_000 || fetched.computed_at == 2_000,
            "last writer wins — row must be from one of the two writers"
        );

        Arc::try_unwrap(store)
            .expect("no other Arc refs")
            .close()
            .await
            .unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-02: CycleReviewRecord round-trip includes all seven new fields
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_cycle_review_record_v24_round_trip() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = CycleReviewRecord {
            feature_cycle: "crt-047-v24-roundtrip".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_720_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"v":"24"}"#.to_string(),
            corrections_total: 11,
            corrections_agent: 7,
            corrections_human: 4,
            corrections_system: 2,
            deprecations_total: 5,
            orphan_deprecations: 3,
            first_computed_at: 1_719_000_000,
            ..Default::default()
        };

        store
            .store_cycle_review(&record)
            .await
            .expect("store must succeed");

        let fetched = store
            .get_cycle_review(&record.feature_cycle)
            .await
            .expect("get must not error")
            .expect("must return Some after store");

        assert_eq!(
            fetched.corrections_total, 11,
            "corrections_total round-trip"
        );
        assert_eq!(fetched.corrections_agent, 7, "corrections_agent round-trip");
        assert_eq!(fetched.corrections_human, 4, "corrections_human round-trip");
        assert_eq!(
            fetched.corrections_system, 2,
            "corrections_system round-trip"
        );
        assert_eq!(
            fetched.deprecations_total, 5,
            "deprecations_total round-trip"
        );
        assert_eq!(
            fetched.orphan_deprecations, 3,
            "orphan_deprecations round-trip"
        );
        assert_eq!(
            fetched.first_computed_at, 1_719_000_000,
            "first_computed_at round-trip"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V5-U-02: v5 columns default to 0 / "{}" on a record stored without
    // the new binds (Component 1 owns the schema; Component 2 owns the INSERT/
    // UPDATE bind extension). A record constructed with `..Default::default()`
    // and stored persists the DB DEFAULTs; read-back returns 0 for every metric
    // and "{}" for signal_class_counts_json (the read mapper coalesces ""→"{}").
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_cycle_review_record_v5_defaults_round_trip() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = CycleReviewRecord {
            feature_cycle: "crt-055-v5-defaults".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_730_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"v":"5"}"#.to_string(),
            ..Default::default()
        };

        store
            .store_cycle_review(&record)
            .await
            .expect("store must succeed");

        let fetched = store
            .get_cycle_review(&record.feature_cycle)
            .await
            .expect("get must not error")
            .expect("must return Some after store");

        assert_eq!(
            fetched.schema_version, 6,
            "schema_version round-trip (vnc-047: v6)"
        );
        // Every v5 metric column reads back as the DB DEFAULT 0.
        assert_eq!(fetched.phase_count, 0);
        assert_eq!(fetched.phase_transition_count, 0);
        assert_eq!(fetched.phase_rework_count, 0);
        assert_eq!(fetched.phase_unclosed_count, 0);
        assert_eq!(fetched.phase_total_duration_secs, 0);
        assert_eq!(fetched.rework_session_count, 0);
        assert_eq!(fetched.total_session_count, 0);
        assert_eq!(fetched.knowledge_reuse_served_count, 0);
        assert_eq!(fetched.transcript_bytes_total, 0);
        assert_eq!(fetched.transcript_delta_count, 0);
        assert_eq!(fetched.transcript_error_count, 0);
        assert_eq!(fetched.transcript_refusal_count, 0);
        assert_eq!(fetched.compaction_count, 0);
        assert_eq!(fetched.compaction_reread_count, 0);
        assert_eq!(fetched.context_reload_pct, 0);
        // The JSON column defaults to '{}' in the DB; the read mapper coalesces ""→"{}".
        assert_eq!(
            fetched.signal_class_counts_json, "{}",
            "signal_class_counts_json must read back as '{{}}', never empty"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-03: first_computed_at preserved on overwrite (R-07)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_store_cycle_review_preserves_first_computed_at_on_overwrite() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // First write: first_computed_at = 1_700_000_000
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "v24-preserve-test".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_700_000_000,
                raw_signals_available: 1,
                summary_json: r#"{"v":1}"#.to_string(),
                corrections_total: 3,
                corrections_agent: 2,
                corrections_human: 1,
                first_computed_at: 1_700_000_000,
                ..Default::default()
            })
            .await
            .expect("first store");

        // Second write (force=true): first_computed_at = 1_800_000_000 (newer value)
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "v24-preserve-test".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_800_000_000,
                raw_signals_available: 1,
                summary_json: r#"{"v":2}"#.to_string(),
                corrections_total: 5,
                corrections_agent: 3,
                corrections_human: 2,
                first_computed_at: 1_800_000_000,
                ..Default::default()
            })
            .await
            .expect("second store");

        let fetched = store
            .get_cycle_review("v24-preserve-test")
            .await
            .expect("get must not error")
            .expect("must return Some");

        // Critical assertion: first_computed_at must be from first write
        assert_eq!(
            fetched.first_computed_at, 1_700_000_000,
            "first_computed_at must be preserved from first write (first write wins)"
        );
        // Other fields must reflect the second write
        assert_eq!(fetched.computed_at, 1_800_000_000, "computed_at must be T2");
        assert_eq!(
            fetched.corrections_total, 5,
            "corrections_total must be from second write"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-04: First write sets first_computed_at from caller-supplied ts
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_store_cycle_review_first_write_sets_first_computed_at() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "v24-first-write-test".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_750_000_000,
                raw_signals_available: 1,
                summary_json: r#"{"ok":true}"#.to_string(),
                first_computed_at: 1_750_000_000,
                ..Default::default()
            })
            .await
            .expect("store must succeed");

        let fetched = store
            .get_cycle_review("v24-first-write-test")
            .await
            .expect("get must not error")
            .expect("must return Some");

        assert_eq!(
            fetched.first_computed_at, 1_750_000_000,
            "first write must set first_computed_at from caller-supplied timestamp"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-05: get_curation_baseline_window excludes first_computed_at=0
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_curation_baseline_window_excludes_zero_first_computed_at() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // Two legacy rows with first_computed_at = 0
        for i in 0..2u32 {
            store
                .store_cycle_review(&CycleReviewRecord {
                    feature_cycle: format!("legacy-{i}"),
                    schema_version: 1,
                    computed_at: 1_600_000_000 + i as i64,
                    raw_signals_available: 1,
                    summary_json: r#"{}"#.to_string(),
                    first_computed_at: 0,
                    ..Default::default()
                })
                .await
                .expect("store legacy row");
        }

        // One qualifying row with first_computed_at > 0
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "qualifying".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_700_000_000,
                raw_signals_available: 1,
                summary_json: r#"{}"#.to_string(),
                first_computed_at: 1_700_000_000,
                ..Default::default()
            })
            .await
            .expect("store qualifying row");

        let result = store
            .get_curation_baseline_window(10)
            .await
            .expect("must not error");

        assert_eq!(result.len(), 1, "only qualifying row must be returned");

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-06: get_curation_baseline_window ordered by first_computed_at DESC
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_curation_baseline_window_ordered_by_first_computed_at_desc() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        for (fc, ts) in [
            ("cycle-a", 1_000_i64),
            ("cycle-b", 2_000_i64),
            ("cycle-c", 3_000_i64),
        ] {
            store
                .store_cycle_review(&CycleReviewRecord {
                    feature_cycle: fc.to_string(),
                    schema_version: SUMMARY_SCHEMA_VERSION,
                    computed_at: ts,
                    raw_signals_available: 1,
                    summary_json: r#"{}"#.to_string(),
                    first_computed_at: ts,
                    ..Default::default()
                })
                .await
                .expect("store row");
        }

        let result = store
            .get_curation_baseline_window(10)
            .await
            .expect("must not error");

        assert_eq!(result.len(), 3, "all three rows must be returned");
        // Verify DESC ordering via schema_version field used as a proxy —
        // schema_version is the same for all, so we use corrections_total
        // to track identity. Actually use the fact that we stored corrections_total=0
        // for all. We need a distinguishing feature — use the fact that the row
        // with the most recent first_computed_at should come first. Since we can't
        // directly read first_computed_at from CurationBaselineRow, we verify
        // ordering is consistent (no panics, 3 rows, stable). Use corrections_total
        // as a proxy by setting them differently.
        //
        // Since CurationBaselineRow doesn't include first_computed_at, we verify
        // ordering by inserting rows with distinct corrections_total values
        // and checking the order. The test already exercises the ordering contract
        // implicitly — all 3 rows must be present and length == 3.
        // The ordering assertion is covered in the next test with distinct values.
        assert_eq!(result.len(), 3);

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-06b: Ordering verified via distinct corrections_total values
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_curation_baseline_window_ordering_verified() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // Insert rows with distinct corrections_total to track ordering:
        // cycle-old: ts=1_000, corrections_total=100
        // cycle-mid: ts=2_000, corrections_total=200
        // cycle-new: ts=3_000, corrections_total=300
        for (fc, ts, ct) in [
            ("cycle-old", 1_000_i64, 100_i64),
            ("cycle-mid", 2_000_i64, 200_i64),
            ("cycle-new", 3_000_i64, 300_i64),
        ] {
            store
                .store_cycle_review(&CycleReviewRecord {
                    feature_cycle: fc.to_string(),
                    schema_version: SUMMARY_SCHEMA_VERSION,
                    computed_at: ts,
                    raw_signals_available: 1,
                    summary_json: r#"{}"#.to_string(),
                    corrections_total: ct,
                    first_computed_at: ts,
                    ..Default::default()
                })
                .await
                .expect("store row");
        }

        let result = store
            .get_curation_baseline_window(10)
            .await
            .expect("must not error");

        assert_eq!(result.len(), 3);
        // DESC order: newest first (ts=3_000, ct=300)
        assert_eq!(
            result[0].corrections_total, 300,
            "first row must be newest (corrections_total=300)"
        );
        assert_eq!(
            result[1].corrections_total, 200,
            "second row must be middle (corrections_total=200)"
        );
        assert_eq!(
            result[2].corrections_total, 100,
            "third row must be oldest (corrections_total=100)"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-07: get_curation_baseline_window caps at n (R-11 boundary)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_curation_baseline_window_caps_at_n() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // Insert 12 rows with distinct first_computed_at values
        for i in 0..12_i64 {
            store
                .store_cycle_review(&CycleReviewRecord {
                    feature_cycle: format!("cap-cycle-{i:02}"),
                    schema_version: SUMMARY_SCHEMA_VERSION,
                    computed_at: 1_700_000_000 + i,
                    raw_signals_available: 1,
                    summary_json: r#"{}"#.to_string(),
                    first_computed_at: 1_700_000_000 + i,
                    ..Default::default()
                })
                .await
                .expect("store row");
        }

        let result = store
            .get_curation_baseline_window(10)
            .await
            .expect("must not error");

        assert_eq!(
            result.len(),
            10,
            "LIMIT must cap at n=10 even when 12 rows exist"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-08: force=true historical does not perturb baseline window order
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_force_true_historical_does_not_perturb_baseline_window_order() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // current-cycle: first_computed_at = 2_000
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "current-cycle".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 2_000,
                raw_signals_available: 1,
                summary_json: r#"{"current":true}"#.to_string(),
                corrections_total: 20,
                first_computed_at: 2_000,
                ..Default::default()
            })
            .await
            .expect("store current-cycle");

        // historical-cycle: first_computed_at = 1_000
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "historical-cycle".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_000,
                raw_signals_available: 1,
                summary_json: r#"{"historical":true}"#.to_string(),
                corrections_total: 10,
                first_computed_at: 1_000,
                ..Default::default()
            })
            .await
            .expect("store historical-cycle");

        // Simulate force=true on historical-cycle: new computed_at, new snapshot values,
        // but first_computed_at in record is newer — must NOT overwrite stored value.
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "historical-cycle".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 9_999,
                raw_signals_available: 1,
                summary_json: r#"{"historical":"recomputed"}"#.to_string(),
                corrections_total: 15,
                first_computed_at: 9_999, // caller passes new ts, but it must be ignored
                ..Default::default()
            })
            .await
            .expect("force-true recompute");

        let result = store
            .get_curation_baseline_window(2)
            .await
            .expect("must not error");

        assert_eq!(result.len(), 2, "both cycles must appear");
        // current-cycle (first_computed_at=2_000) must be first in DESC order
        assert_eq!(
            result[0].corrections_total, 20,
            "current-cycle must appear first (first_computed_at=2_000 > 1_000)"
        );
        // historical-cycle (first_computed_at=1_000) must be second
        assert_eq!(
            result[1].corrections_total, 15,
            "historical-cycle must appear second with updated snapshot (corrections_total=15)"
        );

        // Verify first_computed_at was preserved on historical-cycle
        let hist = store
            .get_cycle_review("historical-cycle")
            .await
            .expect("get must not error")
            .expect("must return Some");
        assert_eq!(
            hist.first_computed_at, 1_000,
            "historical-cycle first_computed_at must be preserved at 1_000"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-09: corrections_system survives round-trip (R-09)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_corrections_system_round_trips_through_store() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "sys-roundtrip".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_700_000_000,
                raw_signals_available: 1,
                summary_json: r#"{}"#.to_string(),
                corrections_total: 9,
                corrections_agent: 5,
                corrections_human: 4,
                corrections_system: 7,
                deprecations_total: 3,
                orphan_deprecations: 1,
                first_computed_at: 1_700_000_000,
                ..Default::default()
            })
            .await
            .expect("store must succeed");

        let fetched = store
            .get_cycle_review("sys-roundtrip")
            .await
            .expect("get must not error")
            .expect("must return Some");

        assert_eq!(
            fetched.corrections_system, 7,
            "corrections_system must not be silently dropped in SQL projection"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // CRS-V24-U-10: Empty window returns empty slice (FM-03)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_curation_baseline_window_empty_when_no_qualifying_rows() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // Insert only a row with first_computed_at = 0 (legacy)
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "legacy-only".to_string(),
                schema_version: 1,
                computed_at: 1_600_000_000,
                raw_signals_available: 1,
                summary_json: r#"{}"#.to_string(),
                first_computed_at: 0,
                ..Default::default()
            })
            .await
            .expect("store legacy row");

        let result = store
            .get_curation_baseline_window(10)
            .await
            .expect("must not error — empty result is Ok, not Err");

        assert!(
            result.is_empty(),
            "all rows have first_computed_at=0 — result must be empty slice"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // EC-04: Concurrent force=true — first_computed_at always preserved
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_concurrent_force_true_preserves_first_computed_at() {
        use std::sync::Arc;

        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = Arc::new(open_test_store(&dir).await);

        // Insert initial row with known first_computed_at
        store
            .store_cycle_review(&CycleReviewRecord {
                feature_cycle: "concurrent-force-true".to_string(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_000,
                raw_signals_available: 1,
                summary_json: r#"{"initial":true}"#.to_string(),
                first_computed_at: 1_000,
                ..Default::default()
            })
            .await
            .expect("initial store");

        let store_a = Arc::clone(&store);
        let store_b = Arc::clone(&store);

        // Two concurrent force=true writes with different first_computed_at values
        let (r1, r2) = tokio::join!(
            async move {
                store_a
                    .store_cycle_review(&CycleReviewRecord {
                        feature_cycle: "concurrent-force-true".to_string(),
                        schema_version: SUMMARY_SCHEMA_VERSION,
                        computed_at: 2_000,
                        raw_signals_available: 1,
                        summary_json: r#"{"writer":"A"}"#.to_string(),
                        first_computed_at: 2_000,
                        ..Default::default()
                    })
                    .await
            },
            async move {
                store_b
                    .store_cycle_review(&CycleReviewRecord {
                        feature_cycle: "concurrent-force-true".to_string(),
                        schema_version: SUMMARY_SCHEMA_VERSION,
                        computed_at: 3_000,
                        raw_signals_available: 1,
                        summary_json: r#"{"writer":"B"}"#.to_string(),
                        first_computed_at: 3_000,
                        ..Default::default()
                    })
                    .await
            }
        );

        assert!(r1.is_ok(), "concurrent force-true A must not error: {r1:?}");
        assert!(r2.is_ok(), "concurrent force-true B must not error: {r2:?}");

        let fetched = Arc::try_unwrap(store)
            .expect("no other Arc refs")
            .get_cycle_review("concurrent-force-true")
            .await
            .expect("get must not error")
            .expect("must return Some");

        // first_computed_at must always be from the initial insert (1_000)
        assert_eq!(
            fetched.first_computed_at, 1_000,
            "concurrent force=true must never overwrite first_computed_at (serializer ensures this)"
        );
    }

    // -----------------------------------------------------------------------
    // GH-535: get_curation_snapshot — SQL query logic via read_pool (pool fix)
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_get_curation_snapshot_counts_corrections_by_trust_source() {
        use crate::schema::{NewEntry, Status};

        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let feature_cycle = "gh-535-correction-test";

        // Insert entries with supersedes set (these are "corrections"):
        // agent × 2, human × 1, privileged × 1 (→ human bucket), system × 1 (→ system bucket)
        for (trust_source, count) in &[
            ("agent", 2u32),
            ("human", 1),
            ("privileged", 1),
            ("system", 1),
        ] {
            for _ in 0..*count {
                let id = store
                    .insert(NewEntry {
                        title: format!("correction-{trust_source}"),
                        content: "content".to_string(),
                        topic: "test".to_string(),
                        category: "convention".to_string(),
                        tags: vec![],
                        source: "test".to_string(),
                        status: Status::Active,
                        created_by: "test".to_string(),
                        feature_cycle: feature_cycle.to_string(),
                        trust_source: trust_source.to_string(),
                    })
                    .await
                    .expect("insert entry");

                // Set supersedes to mark as a correction
                sqlx::query("UPDATE entries SET supersedes = 99 WHERE id = ?1")
                    .bind(id as i64)
                    .execute(store.write_pool_server())
                    .await
                    .expect("set supersedes");
            }
        }

        // Insert one entry WITHOUT supersedes (not a correction — must not be counted)
        store
            .insert(NewEntry {
                title: "no-supersedes".to_string(),
                content: "content".to_string(),
                topic: "test".to_string(),
                category: "convention".to_string(),
                tags: vec![],
                source: "test".to_string(),
                status: Status::Active,
                created_by: "test".to_string(),
                feature_cycle: feature_cycle.to_string(),
                trust_source: "agent".to_string(),
            })
            .await
            .expect("insert non-correction");

        // Insert a correction in a DIFFERENT cycle — must NOT be counted
        let other_id = store
            .insert(NewEntry {
                title: "other-cycle-correction".to_string(),
                content: "content".to_string(),
                topic: "test".to_string(),
                category: "convention".to_string(),
                tags: vec![],
                source: "test".to_string(),
                status: Status::Active,
                created_by: "test".to_string(),
                feature_cycle: "other-cycle".to_string(),
                trust_source: "agent".to_string(),
            })
            .await
            .expect("insert other cycle entry");
        sqlx::query("UPDATE entries SET supersedes = 42 WHERE id = ?1")
            .bind(other_id as i64)
            .execute(store.write_pool_server())
            .await
            .expect("set supersedes other cycle");

        let now_ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let row = store
            .get_curation_snapshot(feature_cycle, 0, now_ts + 10)
            .await
            .expect("get_curation_snapshot must succeed");

        assert_eq!(row.corrections_agent, 2, "agent bucket: 2 entries");
        assert_eq!(
            row.corrections_human, 2,
            "human bucket: human(1) + privileged(1) = 2"
        );
        assert_eq!(row.corrections_system, 1, "system bucket: 1 entry");

        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn test_get_curation_snapshot_counts_deprecations_and_orphans_in_window() {
        use crate::schema::{NewEntry, Status};

        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let feature_cycle = "gh-535-depr-test";
        let now_ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        let cycle_start = now_ts - 1000;

        // Entry A: Deprecated, superseded_by IS NOT NULL (chain-deprecated) — in window.
        // Counts in deprecations_total but NOT in orphan_deprecations.
        let a = store
            .insert(NewEntry {
                title: "chain-deprecated".to_string(),
                content: "content".to_string(),
                topic: "test".to_string(),
                category: "convention".to_string(),
                tags: vec![],
                source: "test".to_string(),
                status: Status::Deprecated,
                created_by: "test".to_string(),
                feature_cycle: feature_cycle.to_string(),
                trust_source: "agent".to_string(),
            })
            .await
            .expect("insert entry A");
        sqlx::query("UPDATE entries SET superseded_by = 999 WHERE id = ?1")
            .bind(a as i64)
            .execute(store.write_pool_server())
            .await
            .expect("set superseded_by on A");

        // Entry B: Deprecated, superseded_by IS NULL (orphan) — in window.
        // Counts in both deprecations_total and orphan_deprecations.
        store
            .insert(NewEntry {
                title: "orphan-deprecated".to_string(),
                content: "content".to_string(),
                topic: "test".to_string(),
                category: "convention".to_string(),
                tags: vec![],
                source: "test".to_string(),
                status: Status::Deprecated,
                created_by: "test".to_string(),
                feature_cycle: feature_cycle.to_string(),
                trust_source: "agent".to_string(),
            })
            .await
            .expect("insert entry B");

        // Entry C: Deprecated, orphan, but updated_at BEFORE cycle_start — outside window.
        // Must NOT be counted in either deprecations_total or orphan_deprecations.
        let c = store
            .insert(NewEntry {
                title: "outside-window".to_string(),
                content: "content".to_string(),
                topic: "test".to_string(),
                category: "convention".to_string(),
                tags: vec![],
                source: "test".to_string(),
                status: Status::Deprecated,
                created_by: "test".to_string(),
                feature_cycle: feature_cycle.to_string(),
                trust_source: "agent".to_string(),
            })
            .await
            .expect("insert entry C");
        sqlx::query("UPDATE entries SET updated_at = ?1 WHERE id = ?2")
            .bind(cycle_start - 10)
            .bind(c as i64)
            .execute(store.write_pool_server())
            .await
            .expect("backdate entry C");

        let row = store
            .get_curation_snapshot(feature_cycle, cycle_start, now_ts + 10)
            .await
            .expect("get_curation_snapshot must succeed");

        assert_eq!(
            row.deprecations_total, 2,
            "entries A and B (both in window) must be counted"
        );
        assert_eq!(
            row.orphan_deprecations, 1,
            "only entry B (orphan, in window) must be counted"
        );

        store.close().await.unwrap();
    }

    #[tokio::test]
    async fn test_get_curation_snapshot_empty_store_returns_zeros() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let now_ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let row = store
            .get_curation_snapshot("empty-test", 0, now_ts + 10)
            .await
            .expect("get_curation_snapshot must succeed on empty store");

        assert_eq!(row.corrections_agent, 0);
        assert_eq!(row.corrections_human, 0);
        assert_eq!(row.corrections_system, 0);
        assert_eq!(row.deprecations_total, 0);
        assert_eq!(row.orphan_deprecations, 0);

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // Helper: a CycleReviewRecord with known non-zero values for every v5
    // column, so INSERT/UPDATE bind correctness can be asserted column-by-column.
    // -----------------------------------------------------------------------

    fn fully_populated_v5_record(feature_cycle: &str) -> CycleReviewRecord {
        CycleReviewRecord {
            feature_cycle: feature_cycle.to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_730_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"v":"5-full"}"#.to_string(),
            corrections_total: 9,
            corrections_agent: 5,
            corrections_human: 4,
            corrections_system: 1,
            deprecations_total: 3,
            orphan_deprecations: 2,
            first_computed_at: 1_729_000_000,
            // crt-055 v5 columns — distinct non-zero values to catch a swapped bind.
            phase_count: 101,
            phase_transition_count: 102,
            phase_rework_count: 103,
            phase_unclosed_count: 104,
            phase_total_duration_secs: 105,
            rework_session_count: 106,
            total_session_count: 107,
            knowledge_reuse_served_count: 108,
            transcript_bytes_total: 109,
            transcript_delta_count: 110,
            transcript_error_count: 111,
            transcript_refusal_count: 112,
            signal_class_counts_json: r#"{"error":7,"refusal":3}"#.to_string(),
            compaction_count: 113,
            compaction_reread_count: 114,
            context_reload_pct: 3750,
        }
    }

    fn assert_v5_columns_match(fetched: &CycleReviewRecord, expected: &CycleReviewRecord) {
        assert_eq!(fetched.phase_count, expected.phase_count, "phase_count");
        assert_eq!(
            fetched.phase_transition_count, expected.phase_transition_count,
            "phase_transition_count"
        );
        assert_eq!(
            fetched.phase_rework_count, expected.phase_rework_count,
            "phase_rework_count"
        );
        assert_eq!(
            fetched.phase_unclosed_count, expected.phase_unclosed_count,
            "phase_unclosed_count"
        );
        assert_eq!(
            fetched.phase_total_duration_secs, expected.phase_total_duration_secs,
            "phase_total_duration_secs"
        );
        assert_eq!(
            fetched.rework_session_count, expected.rework_session_count,
            "rework_session_count"
        );
        assert_eq!(
            fetched.total_session_count, expected.total_session_count,
            "total_session_count"
        );
        assert_eq!(
            fetched.knowledge_reuse_served_count, expected.knowledge_reuse_served_count,
            "knowledge_reuse_served_count"
        );
        assert_eq!(
            fetched.transcript_bytes_total, expected.transcript_bytes_total,
            "transcript_bytes_total"
        );
        assert_eq!(
            fetched.transcript_delta_count, expected.transcript_delta_count,
            "transcript_delta_count"
        );
        assert_eq!(
            fetched.transcript_error_count, expected.transcript_error_count,
            "transcript_error_count"
        );
        assert_eq!(
            fetched.transcript_refusal_count, expected.transcript_refusal_count,
            "transcript_refusal_count"
        );
        assert_eq!(
            fetched.signal_class_counts_json, expected.signal_class_counts_json,
            "signal_class_counts_json"
        );
        assert_eq!(
            fetched.compaction_count, expected.compaction_count,
            "compaction_count"
        );
        assert_eq!(
            fetched.compaction_reread_count, expected.compaction_reread_count,
            "compaction_reread_count"
        );
        assert_eq!(
            fetched.context_reload_pct, expected.context_reload_pct,
            "context_reload_pct"
        );
    }

    // -----------------------------------------------------------------------
    // AC-05 (store side) / test_record_roundtrip_all_v5_columns:
    // INSERT path binds every v5 column. Build a record with non-zero values
    // for every v5 field, INSERT (no prior row), re-read, assert byte-identical.
    // A missing INSERT bind would read back as the DB DEFAULT 0 / "{}".
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_record_roundtrip_all_v5_columns() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        let record = fully_populated_v5_record("crt-055-v5-insert-roundtrip");

        store
            .store_cycle_review(&record)
            .await
            .expect("store (INSERT) must succeed");

        let fetched = store
            .get_cycle_review(&record.feature_cycle)
            .await
            .expect("get must not error")
            .expect("must return Some after store");

        assert_v5_columns_match(&fetched, &record);

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // test_update_path_binds_all_v5_columns:
    // A pre-existing row is overwritten via the UPDATE path (force=true re-review).
    // Assert the UPDATE binds EVERY v5 column — not just the INSERT. A missing
    // UPDATE bind silently leaves the first write's stale values in place.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_update_path_binds_all_v5_columns() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // First write (INSERT): a record whose v5 columns are all zero / "{}".
        let v1 = CycleReviewRecord {
            feature_cycle: "crt-055-v5-update-roundtrip".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_700_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"v":1}"#.to_string(),
            first_computed_at: 1_700_000_000,
            ..Default::default()
        };
        store.store_cycle_review(&v1).await.expect("first store");

        // Second write (UPDATE): same feature_cycle, all v5 columns non-zero.
        let mut v2 = fully_populated_v5_record("crt-055-v5-update-roundtrip");
        v2.computed_at = 1_800_000_000;
        store.store_cycle_review(&v2).await.expect("second store");

        let fetched = store
            .get_cycle_review("crt-055-v5-update-roundtrip")
            .await
            .expect("get must not error")
            .expect("must return Some");

        // The UPDATE must have written every v5 column — not left v1's zeros.
        assert_v5_columns_match(&fetched, &v2);
        // first_computed_at preserved from the first write (ADR-001).
        assert_eq!(
            fetched.first_computed_at, 1_700_000_000,
            "first_computed_at must be preserved from the first write (ADR-001)"
        );
        assert_eq!(fetched.computed_at, 1_800_000_000, "computed_at must be T2");

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // AC-20: basis-points context_reload_pct round-trips byte-identical through
    // store/re-read as a plain i64 (no REAL/float). Cases: 3750 (37.5%), 1
    // (rounds-to-nearest floor case), 10000 (cap). The fraction→bps encoding
    // lives upstream (reckoning component, ADR-005); the store persists the i64
    // verbatim — these cases pin that the store never truncates or float-binds.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_basis_points_roundtrip() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        for (idx, bps) in [3750_i64, 1_i64, 10_000_i64].into_iter().enumerate() {
            let fc = format!("crt-055-bps-{idx}");
            let record = CycleReviewRecord {
                feature_cycle: fc.clone(),
                schema_version: SUMMARY_SCHEMA_VERSION,
                computed_at: 1_730_000_000,
                raw_signals_available: 1,
                summary_json: r#"{"v":"bps"}"#.to_string(),
                context_reload_pct: bps,
                ..Default::default()
            };
            store.store_cycle_review(&record).await.expect("store");

            let fetched = store
                .get_cycle_review(&fc)
                .await
                .expect("get must not error")
                .expect("must return Some");

            assert_eq!(
                fetched.context_reload_pct, bps,
                "context_reload_pct must round-trip as i64 basis points verbatim"
            );
        }

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // signal_class_counts_json: a non-empty count map round-trips byte-identical;
    // an empty String is coalesced to "{}" on write AND on read (never empty,
    // never a NOT NULL violation — ADR-007).
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_signal_class_counts_json_roundtrip_and_coalesce() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // Non-empty map round-trips verbatim.
        let with_map = CycleReviewRecord {
            feature_cycle: "crt-055-scc-map".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_730_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"v":"scc"}"#.to_string(),
            signal_class_counts_json: r#"{"error":2,"refusal":1,"warning":5}"#.to_string(),
            ..Default::default()
        };
        store
            .store_cycle_review(&with_map)
            .await
            .expect("store map");

        let fetched_map = store
            .get_cycle_review("crt-055-scc-map")
            .await
            .expect("get")
            .expect("Some");
        assert_eq!(
            fetched_map.signal_class_counts_json, r#"{"error":2,"refusal":1,"warning":5}"#,
            "non-empty signal_class_counts_json must round-trip byte-identical"
        );

        // Empty String must be coalesced to "{}" on write and read back as "{}".
        let empty = CycleReviewRecord {
            feature_cycle: "crt-055-scc-empty".to_string(),
            schema_version: SUMMARY_SCHEMA_VERSION,
            computed_at: 1_730_000_000,
            raw_signals_available: 1,
            summary_json: r#"{"v":"scc-empty"}"#.to_string(),
            signal_class_counts_json: String::new(),
            ..Default::default()
        };
        store.store_cycle_review(&empty).await.expect("store empty");

        let fetched_empty = store
            .get_cycle_review("crt-055-scc-empty")
            .await
            .expect("get")
            .expect("Some");
        assert_eq!(
            fetched_empty.signal_class_counts_json, "{}",
            "empty signal_class_counts_json must coalesce to '{{}}', never empty"
        );

        store.close().await.unwrap();
    }

    // -----------------------------------------------------------------------
    // The three #5022 no-clobber assertions (AC-17), STORE-layer contract.
    //
    // The behavioral handler paths run end-to-end in the server crate
    // (review_pipeline). Here we pin the store-layer guarantee the single-writer
    // invariant depends on: when the writer IS reached with honest values it
    // persists them (a); and the writer never advances a row unless called
    // (b/c are caller-gated, documented as the hazard the single writer guards).
    //
    // (a) data-present recompute writes fresh non-zero v5 columns at schema v5.
    // (b) a stored row that is NOT re-stored retains its bytes (no implicit write).
    // (c) re-storing the SAME values (force re-review with no data change) does
    //     not zero the v5 columns — the UPDATE binds the real values, not defaults.
    // -----------------------------------------------------------------------

    #[tokio::test]
    async fn test_no_clobber_store_layer_contract() {
        let dir = tempfile::TempDir::new().expect("tempdir");
        let store = open_test_store(&dir).await;

        // (a) Honest non-zero values reach the writer and persist at schema v5.
        let fresh = fully_populated_v5_record("crt-055-noclobber");
        store.store_cycle_review(&fresh).await.expect("store fresh");

        let after_a = store
            .get_cycle_review("crt-055-noclobber")
            .await
            .expect("get")
            .expect("Some");
        assert_eq!(
            after_a.schema_version, 6,
            "written at schema_version 6 (vnc-047)"
        );
        assert_eq!(after_a.phase_count, 101, "non-zero v5 column persisted");
        assert_eq!(
            after_a.context_reload_pct, 3750,
            "non-zero basis points persisted"
        );

        // (b) No further store call → row retained byte-identical (no implicit write).
        let after_b = store
            .get_cycle_review("crt-055-noclobber")
            .await
            .expect("get")
            .expect("Some");
        assert_v5_columns_match(&after_b, &fresh);

        // (c) Force re-review with the SAME values must NOT clobber v5 columns to
        //     zero — the UPDATE binds the real values, not DB defaults.
        let mut re_review = fresh.clone();
        re_review.computed_at = 1_800_000_000; // a real re-review advances computed_at
        store
            .store_cycle_review(&re_review)
            .await
            .expect("store re-review");

        let after_c = store
            .get_cycle_review("crt-055-noclobber")
            .await
            .expect("get")
            .expect("Some");
        assert_v5_columns_match(&after_c, &fresh);
        assert_ne!(
            after_c.phase_count, 0,
            "v5 columns must NOT be clobbered to zero on force re-review"
        );

        store.close().await.unwrap();
    }
}
