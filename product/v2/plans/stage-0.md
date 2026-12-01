# V2 Plan — Stage 0 Execution Plan

> Parent: [V2-DeliveryPlan](../V2-DeliveryPlan.md) §3. Related: [cicd](cicd.md) · [v1-maintenance](v1-maintenance.md) · [dependencies](dependencies.md) · [issue-triage](issue-triage.md). **Status: DRAFT — agreed in uni-zero 2026-11-27 → 11-30.**

## Decisions taken

| Decision | Outcome |
|---|---|
| rmcp 3.x timing | Before the V1 cut, so `release/v1` carries the fix for the 4 high alerts |
| Interim release | **None.** Nothing ships on the old pipeline. rmcp + V1 security fixes + export fidelity ship together as the first release through the new pipeline (sole user; no urgency) |
| `agent_id:"human"` → Admin | Unchanged in V1 — local and HTTPS deployments both depend on it for administration. Accepted risk until the Stage 3 admin plane ([v1-maintenance](v1-maintenance.md#accepted-risk--agent_idhuman--admin)) |
| V1 line | Maintenance only: security, data-loss, release-pipeline fixes. No new V1 features |
| Refactor gate | infra-001 + eval odometer decide refactor safety; unit tests informational for modules under split |
| CI hosting | Repo public → GH-hosted runners (free, incl. macOS/Windows). Self-hosted only for live-data calibration, behind fork-PR controls |
| Eval | Two lanes: nightly regression on a synthetic corpus (GH-hosted); manual calibration on a live snapshot (self-hosted) |

## Capabilities Stage 0 advances

Stage 0 serves no V2 goal's claim-floor directly. Its features align to two **nfr** capabilities:

| Capability | Goal | Statement | Features |
|---|---|---|---|
| **PL-SHIP — Proven change delivery** (#5980) | Extensible platform | Every change is proven behavior-safe at the client/server and store boundaries before it merges, and every release publishes only already-proven artifacts, all or nothing | nan-025, nan-026, nan-027, nan-028, green-baseline sweep |
| **PL-STRUCT — Structurally sound engine** (#5981) | Extensible platform · Domain-agnostic | The engine's internals are modular, on current dependencies, and quality-measured, so changes land faster and retrieval results stay reliable — no regression beyond noise | nan-029, nan-030, W0 ratchet, W1/W2 splits, dependency track |

## Features

### nan-025 (#1064) — PR gate: a PR cannot merge if behavior breaks (T1)
- **Includes:** shared `just` entry points (local, CI and Gate 3c run the same command); pinned Rust toolchain, `fmt`, `clippy -D` (#1044, #756, #688); release binary built once and reused by later jobs; unit tests with an issue-linked quarantine list; infra-001 smoke against that binary, builder decoupled from `cargo test --lib` (#979); ONNX model cached by hash; real Node `init` into a temp home (#1063 part); `cargo-deny` warn-only (each check promoted to deny as its debt clears; advisories after rmcp); W0 size ratchet; PR workflow runnable before Gate 3c (#1039).
- **Done when:** T1 runs on every PR from shared `just` entry points; a deliberately broken MCP response or install layout turns it red. Smoke timing measured here and decides the T1 subset. Becoming *required* follows the baseline sweep; migration checks are nan-026.
- **Design:** separate feature from nan-026, but the architect designs entry points and job layout for nan-026–030 (see #1064 "Design context").

### Green-baseline sweep (bugfix sessions, alongside nan-025)
- **Includes:** eval sweep flake (#1038 = #833 = #790); suites writing to real `~/.unimatrix` (#1054); resolve-binary tests broken by a local npm install (#1055); macOS UDS flush flake (#1051); vector recall flake (#958); cert-provisioner concurrent boot (#757); HNSW membership flip (#746); stale smoke invariant (#815); silently self-skipping heal test (#976); 15 xfail.
- **Done when:** T1 green for a week with the quarantine list shrinking. T1 becomes required only after this.

### nan-026 (#1065) — Contract gate: client/server and store compatibility cannot silently drift (T1)
- **Includes:** fixture stores from every released schema version → open, migrate, verify; schema snapshot diff; backup-before-migrate test; MCP tool-schema and hook-payload contract tests (#907).
- **Why before rmcp:** rmcp 3.x is a wire-protocol change; this is the test that catches it.
- **Done when:** changing a tool schema or migration without updating its contract fails the PR.

### nan-027 (#1066) — Main tier: every merge produces proven release candidates (T2)
- **Includes:** full infra-001; HTTPS parity; container build + smoke; Node client on Linux/macOS/Windows (#1053, #1057); version skew (new client × last server and reverse); real `init --bundle` round-trip (#814); TLS suite fails loud without openssl (#781); gate-execution manifest (P4); SHA-tagged candidate artifacts in scratch tags.
- **Done when:** a merge to `main` yields a complete candidate set, or a red build naming the gate that failed.

### nan-028 (#1067) — Release promotion: a tag publishes proven artifacts, all or nothing (T4)
- **Includes:** `release.yml` rewritten to verify the tagged SHA's candidates, then promote by digest — image manifest → GH release → npm last; V1-only tag pattern + channel-aware `latest`; release changes via PR, no direct pushes (P9); `/uni-release` checks for a green candidate set before tagging, plus fresh `cargo install` canary (#908); release hardening (#794, #793).
- **Done when:** an injected failure at any step leaves nothing published. Gates the `release/v1` cut.

### nan-029 (#1068) — Nightly tier: quality and external drift watched without the human (T3a)
- **Includes:** synthetic eval corpus + odometer baseline on it; flake detector that files/closes issues for quarantined tests; pinned-download check (#1046); aarch64 build; outdated-dependency report. Soak/SIGKILL probes deferred to Stage 1 (need the new audit path).
- **Done when:** a deliberate ranking-formula change shows up overnight. Gates ML-stack upgrades and W2 splits.

### nan-030 (#1069) — Calibration runner (T3b, self-hosted)
- **Includes:** isolated ephemeral runner; read-only snapshot copy-in; aggregates-only reporter; `workflow_dispatch`-only workflow. Server setup is the human's; the repo side is the workflow and reporter.
- **Done when:** a manual run emits weights and metrics, with no entry content in the log. Gates ML-stack upgrades.

## Order

```
nan-025 ──► nan-026 (sequential designs) ──► baseline sweep ──► T1 required
                                   nan-026 ──► rmcp 3.x
nan-027 ──► nan-028 ──► first release through new pipeline
                         (rmcp + V1 security fixes + D27 export) ──► cut release/v1
nan-029, nan-030 ──► remaining dependency upgrades ──► W0 → W1a / W2 / W1b splits
```

De-risk in parallel throughout: Litestream PoC, AS evaluation (incl. claude.ai connector, #1014), Stage 1–3 sizing.

## Exit

T1 required and green; first new-pipeline release shipped; `release/v1` exists; dependency track complete or residuals bound to a stage; W0 landed; six W2 modules off the size baseline; PoC, AS choice and sizing in.
