# ass-113 — Live per-slug backup and restore in Personal Cloud

**Status:** Phase 1 draft for human review. No scope approval, implementation decision, or Phase 2 execution is implied.

## Problem Statement

The shipped Personal Cloud restore procedure stops the daemon, which is PID 1 in the distroless Compose service. Restoring one project therefore interrupts four **other** projects on the same deployment. The stop protects against a real integrity failure: a daemon holding the old in-memory vector index can write it over a restored index during maintenance or shutdown. The same migration exposed defects in registry bootstrap, forced-import rollback, and backup chain integrity. The operator needs one supported `docker compose exec` workflow and one integrated release gate, not a sequence of partial releases or workarounds.

## Goal

1. Which design can restore a representative synthetic ~50 MB JSONL backup to a fresh fifth slug using the shipped Compose CLI, make it immediately usable through MCP, and keep the four existing slugs serving throughout?
2. What per-slug lifecycle, locking, and persistence boundaries make registration, import, purge, activation, and restart safe across processes and daemon instances sharing the store? Does fresh activation require any quiesce/reload, and should same-slug replacement be included in this release? If so, what must happen to in-flight work, credentials, data, and audit history?
3. What import transaction, bootstrap handling, and audit-ID rules preserve the old state on failure, make retry safe, and preserve the existing append-only audit contract?
4. What current or historical write paths explain #1219, and what strict snapshot validation and bounded compatibility/repair policy ensure an export is actually restorable without weakening import or mutating the source during export?
5. What repeatable evidence on the distroless release candidate would block publication if any of these requirements fail?

## Non-Goals

- Public HTTP/MCP admin import API, remote upload or managed-host workflow, whole-volume disaster recovery, and arbitrary network-filesystem or cross-kernel lock guarantees.
- Offline-only release, daemon-stop restore, side-container restore, bypass flags, or temporary fixes as a delivery milestone. Post-restore restart is a verification step, not part of activation.
- General-purpose corruption repair, audit history deletion or rewriting, or unrelated CLI/schema redesign. New suspected issues are findings for human triage only, not added release commitments or new GitHub issues.
- Production experiments, vulnerability exploitation, or production code, PRs, ADRs, or knowledge writes during the spike.

## Breadth

`code-only` — code-dominant internal research: repository code, tests, release workflows, Compose packaging, issue records and Unimatrix prior art. Use local Docker/Compose to validate actual deployment behavior; no standalone ecosystem survey.

## Prior Art / Background Research

- [#953](https://github.com/dug-21/unimatrix/issues/953) / `product/features/vnc-048/SCOPE.md` established literal-slug resolution, existing-store checks, round-trip portability, and a fresh audit-empty restore target. Unimatrix #5714 records the existing cloud and local proof; it does not prove live activation. #6273 explains why simply removing the live-PID guard is unsafe. #1206's four-project 0.12.1 upgrade check covers a different operation and is complementary, not a substitute.
- `docker-compose.yml` and `README.md` define the packaged workflow: distroless, nonroot, `/data` state, `/shared` models, and the current stop/import/start procedure. `main.rs`, `http/router/project_resolver.rs`, and `http_provision.rs` show boot-built slug routing and provisioning. Inventory the other consumers of these handles: MCP and observation routing, per-slug maintenance, detached rebuild/compaction and shutdown persistence. A router change alone does not retire a writer (#6375, #5550).
- `projects.rs` and `projects/slug_lock.rs` currently use a shared directory flock for served slugs and exclusive flock for purge; server handles are process-lifetime (#6219). Register/import do not share this boundary, and the import PID is path-hash scoped. Directory inode changes, creation of missing slugs and a second daemon under another `--project-dir` are part of #1139, not resolved by checking a PID or configuration stanza. Preserve the existing token/purge rules (#6323).
- `http_provision.rs` bootstraps registry defaults; `import/inserters.rs` inserts exported agents directly. A provisioned slug can have no knowledge or audit yet still collide (#1217). `import/mod.rs` clears tables including `counters` before `BEGIN IMMEDIATE`, then rebuilds vectors and records provenance after DB commit. `unimatrix-store/src/migration.rs` uses the schema counter. Both sides of commit therefore matter for #1218 and activation safety.
- `export.rs` opens the store with a migration-capable API and writes to the final file or stdout without a supersession verdict; check the actual transaction/connection lifetime. `import/mod.rs` invokes `unimatrix-store/src/chain_verify.rs`, which recomputes content hashes and checks populated predecessor links, but an empty `previous_hash` skips the link check, and the loop does not prove reciprocal links or absence of cycles. `write_ext.rs` has a normal correction path taking the original hash; trace current and historical writers/migrations before attributing #1219.
- `import/inserters.rs` and `unimatrix-store/src/counters.rs` trust imported audit IDs and reconcile the allocator with both the table maximum and its counter (#1030). #5697 and #4359 explain why `--force` cannot erase existing audit history. `product/PRODUCT-VISION.md` makes provenance and append-only audit architectural constraints. #6321 supplies precedent for a permission-controlled, binary-only distroless operator action, not an admin grant on the network.

## Approach

`investigation` + `evaluation` + `proof-of-concept`. Trace the CLI, storage, transport, and lifecycle code first. Compare these two candidates against the same evidence matrix, without selecting a winner in Phase 1:

| Candidate | Evaluate |
|---|---|
| **Daemon-owned import** over a permission-checked private local interface | A binary invoked with Compose exec passes an already-local input to the daemon, which owns ingest, rebuild, and activation. Evaluate operator identity/authorization, ownership and modes (and peer identity for a local socket), input provenance, bounded work and impact on shared inference, cancellation, and ownership of durable state and the result. |
| **Isolated CLI staging with daemon-owned activation** | CLI stages and validates an unserved slug generation using safe local storage; daemon authorizes and verifies the staged identity and completeness before making it durable and routable. Evaluate lock handoff, stage ownership and integrity, prevention of mutation after validation, interrupted activation, orphan cleanup, retry, and cost of duplicate embedding/runtime setup. CLI must not write through a serving daemon's live handles or publish a generation itself. |

For each candidate, map states and authority from registration through staged ingest, rebuild, activation, and restart. Evaluate quiesce/reload as a per-slug mechanism, not permission to stop the daemon. Compare an unserved new slug, a bootstrapped but unused target, and replacement of a served, nonempty target. Specify what drains or fences HTTP/MCP and observation work, sessions, writers and delayed saves; what happens to credentials and audit history; and when a request can see the old or new generation. Recommend explicit same-slug inclusion criteria or a supported refusal with rationale for human decision. Fresh slug is mandatory either way; existing refusal is the baseline, not approval to defer the question or to broaden `--force`.

Evaluate #1219 using one integrity contract for export and strict import:

- Validate the exact emitted row set using a single consistent read snapshot, including its filtering policy. Check unique entry identities; existing, reciprocal `supersedes`/`superseded_by` links as defined by the store's linear correction model; no self-links, dangling references, contradictory links or cycles. Structural checks run even when a legacy hash is empty. Where a stored supersession graph edge represents the same link, define the expected consistency for each supported format.
- Recompute content hashes using the existing canonical calculation. A successor's `previous_hash` must match the referenced predecessor's `content_hash`; a root must not carry a predecessor hash. Identify a self-reference by topology and the authoritative predecessor, not solely by equal hash strings. Define the accepted format/schema range and what counts as legitimate legacy genesis versus missing or corrupt chain evidence. No blanket skip, coercion, hash rewrite, or new bypass.
- Trace whether the writer is still reachable and require its fix if so. For existing affected corpora, evaluate an explicit audited repair or a versioned compatibility/migration path for only provably recoverable chains; preserve content/provenance, audit history, and valid chains. Make ambiguous cases actionable refusals. Export is read-only: no source migration, repair, or other source mutation. On invalidity, nonzero exit with safe diagnostics and no newly published file, backup bytes on stdout, or success summary. Preserve a pre-existing destination on validation failure. Prove supported filtered exports still satisfy the same restore contract or refuse them before publication.

## Confidence Required

`validated` — a working, disposable Compose PoC for the recommended path is required, using candidate release-image packaging, actual slug routing and embedding, and the synthetic fixture below. Use the matrix to state exactly what the PoC proves and what remains for release delivery. Record timings, peak resource use, and per-slug availability as observations, not a substitute for behavioral proof. If the PoC cannot run or cannot meet the constraints, report no-go or unvalidated, not a validated recommendation.

**PoC and release fixture:** Generate a representative synthetic ~50 MB JSONL baseline with knowledge entries and tags, graph edges, observations, cycle events, agent registry rows, audit history, and associated counters and metadata. Use only synthetic, non-sensitive data: no production rows or credentials. Include valid correction chains in the baseline and separate synthetic variants reproducing the reported #1219 legacy shapes: a root whose `previous_hash` equals its own `content_hash` despite having no predecessor, and a linked successor whose `previous_hash` equals its own content hash instead of the predecessor's. Use the baseline for successful restore and the variants for rejection and compatibility/repair evidence.

## Acceptance / Evidence Matrix

These are the required downstream release behaviors, not claims that Phase 1 or the PoC has passed them. The findings must map each row to PoC evidence or to a named release test and gap. Run the release tests against the same distroless candidate artifact in one fail-closed release gate before publication. A failed, missing, or skipped required case blocks release.

| ID / Issue | Required acceptance and observable evidence |
|---|---|
| AC-01 · [#1220](https://github.com/dug-21/unimatrix/issues/1220) | Restore the representative synthetic ~50 MB JSONL baseline to a fresh fifth slug via `docker compose exec`, with the actual nonroot runtime, state/model mounts and existing HTTPS/MCP read/write surface. No shell in the service, secondary restore container, daemon restart, or public admin endpoint. Prove the authorized local caller succeeds and an unauthorized local caller is refused before staging or activation. Record unchanged daemon/container identity during the restore and continuously exercise authenticated MCP reads, writes and semantic search on **each** of the four other slugs before, during and after it; include already-open sessions and record failures without retries masking them. Assert no restore-related errors, downtime, routing changes, or unexplained data/credential/index deltas; compare against expected probe writes, audit rows and routine maintenance. |
| AC-02 · #1220, [#1217](https://github.com/dug-21/unimatrix/issues/1217) | Restore without `--force` into a freshly registered target, including the provisioned/bootstrap-default collision case, with overlapping default agent IDs and distinct non-default agents in the dump. Assert no duplicate error, no silent loss or privilege change, and correct restored agent semantics under the documented default-conflict rule. Verify authenticated MCP get, graph/correction traversal and a target-specific real vector search immediately, after maintenance/compaction, and after a separate controlled graceful restart. Compare corpus counts/digests, representative observations and audit history against source, allowing only documented derived state and new provenance. |
| AC-03 · [#1218](https://github.com/dug-21/unimatrix/issues/1218), #1220 | Exercise the supported force/reset path on an eligible pre-existing store and reject ineligible targets without change. Inject malformed ingest, validation failure, re-embedding/save failure and interruption at staging/reset, pre-activation and commit/ack boundaries. On pre-activation failure the old target (or absent route) remains intact; assert data, `schema_version`, openability, audit, config and index are unchanged. At ambiguous client disconnect/late failure, status and safe retry must show either no activation or one fully committed activation, never partial data or duplicate provenance. Resume probes after recovery; a whole-daemon crash test is separate from the no-downtime live operation. |
| AC-04 · [#1219](https://github.com/dug-21/unimatrix/issues/1219) | Exercise valid correction chains, the reported legacy root/successor self-referencing hash pattern, missing/non-reciprocal/self/cyclic links, wrong predecessor hashes and legitimate legacy-format rows. Include concurrent source corrections and filtered outputs to show validation covers the bytes actually exported. On invalid export, verify no source changes, publication or success signal on file and stdout paths. Prove a repaired or explicitly supported legacy corpus exports and restores under strict import, and unrepairable/corrupt input is rejected without activation. Prove any still-live writer fix with a current correction round-trip. |
| AC-05 · [#1139](https://github.com/dug-21/unimatrix/issues/1139), #1220 | Exercise same-slug register/import/purge contention and daemon boot/serving with the same volume under different `--project-dir` values, including a second daemon where supported. Check missing-directory creation and changed-directory identity handling. A conflicting operation must serialize or fail without side effects; an unrelated slug stays usable. Prove delayed maintenance, compaction and shutdown cannot save a stale index into the activated generation. Exercise the approved same-slug replacement or refusal semantics; whichever is selected must preserve data, auth and audit invariants. |
| AC-06 · [#1030](https://github.com/dug-21/unimatrix/issues/1030), #1218 | Reject non-positive, duplicate and too-large imported audit event IDs with actionable errors before publication; validate the restored allocator counter as well as row IDs so accepted data leaves allocation headroom. Test boundary/counter reconciliation, `i64::MAX`, and allocator error rather than wrap, invalid ID or partial change. On a valid restore, new audited operations allocate positive unused IDs above prior history. Verify original rows and append-only triggers survive; no force/reset override or silent audit loss. |
| AC-07 · #1220, #1217–#1219, #1139, #1030 | Aggregate the above into one release-blocking verdict, with candidate digest, Compose topology, fixture summary, probe log, pass/fail by ID, and a negative check that a failed case blocks publication. Reuse current release smoke infrastructure; release upgrade evidence from [#1206](https://github.com/dug-21/unimatrix/issues/1206) or pre-existing #953 round-trip evidence does not replace this gate. |

## Constraints

**Hard**

- Shipped distroless single daemon, nonroot Compose exec as the operator action, actual per-slug resolver and volume layout. Keep the daemon and four unrelated slugs running during live restore. No added public interface or requirement to remotely upload the dump.
- Fresh slug support is mandatory. No partial activation, stale index saves, unsafe retry, wrong-slug writes, or changes to unrelated projects beyond normal traffic. Preserve strict validation and the append-only audit/provenance contract; do not bypass either to permit replacement.
- #1220, #1217, #1218, #1219, #1139 and #1030 are hard coverage in one integrated release gate. No interim release, temporary workaround, stop requirement, or manual database edits as the supported route. Keep the existing live refusal until equivalent protection is established by the supported path.
- Local disposable environments only. Use synthetic representative data, no production rows or credentials, and defensive permissions and integrity tests only.

**Hypotheses to challenge**

- A permission-checked local daemon command may be simpler than a CLI stage/daemon activation handoff. Conversely, staging may better isolate resource use if the handoff can be made durable and safe. Neither is selected.
- Fresh-slug activation may avoid quiescing a serving generation, but previously provisioned empty targets and boot snapshots may still need a reload or fence. Same-slug replacement may be useful, but it is not presumed mandatory or approved for deferral.
- A recognizable legacy signature with intact reciprocal topology might permit an audited, deterministic repair without compromising existing hashes or evidence. Prefer rejection when provenance is ambiguous.

## Dependencies

- Phase 2 requires human approval of this scope and a disposable Docker/Compose environment with the release image build path and usable model cache. Generate the synthetic fixture for validation; no sanitized export is available or required. No dependence on a production copy or completion of #1206.
- The findings unblock human selection of the operator path, same-slug scope and legacy policy, followed by design and delivery of a single release package and gate. No release or issue disposition is authorized here.

## Target Outputs

`product/research/ass-113/ass-113-findings.md`: answers to all Goal questions with code/issue references; ranked comparison and go/no-go for the recommended path; lifecycle and lock ownership map; same-slug and compatibility/repair recommendations for human decision; sanitized Compose PoC commands/results, availability/resource observations and limits; issue-to-test mapping and rollout/rollback design inputs. List unvalidated claims and out-of-scope discoveries separately. No GitHub mutations or retained implementation code are part of this draft.

## Open Questions for Human Review

1. Is there an operator workflow that specifically requires same-slug replacement (for example, preserving existing bundle URLs), and if so, what target-only disruption is acceptable? The spike will evaluate both inclusion and safe refusal; the four other slugs must stay up either way.
2. Are there hard latency or resource budgets beyond uninterrupted service for the four slugs?

## Tracking

Local track: `ass-113`. The linked live issues in the matrix remain the release coverage record. No new tracking issue is assigned.
