# nan-025 — PR Gate: a PR cannot merge if behavior breaks (CI tier T1)

## Problem Statement

Behavior is first proven at the tag, not at the PR. v0.12.0 (#1060) merged green and broke on release: install-layout drift and an embed-readiness race were only caught by `release.yml` after npm had published. Today:

- PR CI (`ci.yml`) is JS-client-only. No PR job builds or tests the Rust server, runs `fmt`/`clippy`, or runs infra-001 (Unimatrix #5973: "Rust validation lives in protocol gates and release.yml").
- `nan-024-e2e.yml` builds a release server binary per PR, but only for two Node consumers. It also carries a stale `push: feature/nan-024` trigger and duplicates the `test-count` guard.
- CI pins Rust 1.89; local runs 1.97.1. Clippy debt (#756, #688) is invisible to CI (#1044).
- infra-001 runs only locally or via Docker, whose builder stage hard-gates on `cargo test --lib --workspace`, so a model-load unit flake blocks the integration gate (#979).
- `ci.yml` is `pull_request`-only, so it has never run on HEAD when delivery Gate 3c executes. This has recurred three times (vnc-026, bugfix-995, nan-024; lesson #5915, #1039).
- Local runs, CI and Gate 3c use different commands. No single entry point means "the PR checks".

Affected: every PR author, delivery/bugfix validators (Gate 3c), and the V2 Stage 0 refactor programme (W0/W1/W2 splits need a layout-resilient behavioral gate). This is the first feature of the tier series (nan-026–030). Its job layout and entry points are the frame the others extend.

## Goals

1. One consolidated T1 PR workflow, running on every PR to `main`, that integrates every check now in `ci.yml` and `nan-024-e2e.yml` with no check, OS cell or Node cell lost (D-005, D-006, D-011).
2. Shared `just` entry points (`just ci-pr` plus per-check targets). Local runs, the T1 workflow and delivery Gate 3c call the same commands (D-003).
3. One release binary built once per PR and reused by every T1 consumer: infra-001, wiring-e2e-local, parity-layer2, real `init` and the negative proof (D-007).
4. Rust hygiene in T1: a pinned toolchain used by local runs and CI, `cargo fmt --check`, and `cargo clippy -D warnings` (#1044, #756, #688).
5. Rust unit tests in T1 with an issue-linked quarantine list, decoupled from the infra-001 gate (#979).
6. infra-001 smoke run natively with pytest against the build-once binary, with the ONNX model restored from a hash-keyed cache (D-009).
7. Real Node `init` into a temp home against the built binary, with projectHash read-back (#1063, init part).
8. W0 file-size ratchet: an in-repo script, a committed per-file baseline and a T1 job. It ships warn-only, but the mechanism is able to enforce later. It uses the ass-111 S8 limits (D-018).
9. `cargo-deny` advisories, bans and licenses, each warn-only and each promotable to deny on its own.
10. T1 runnable on HEAD before Gate 3c (#1039), with a trigger set that avoids duplicate runs (D-017) and never uses `pull_request_target` (D-020).
11. An automated, committed negative proof: an injected broken MCP response and an injected broken install layout each turn T1 red. A committed mechanism guarantees the proof runs whenever T1 machinery changes (D-004, D-008).
12. Smoke timing measured on the first T1 runs, and the T1/T2 subset rule applied and recorded.
13. Delivery and bugfix Gate 3c (protocols plus validator) run `just ci-pr` and cite the T1 run ID on HEAD (D-003, D-019).
14. Exactly one CI method remains: the shared `just` entry points. Superseded local and workflow paths are retired (D-019).
15. infra-001 Dockerfile builder-stage `cargo test --lib` gate removed; #979 closed (D-016).

## Non-Goals

- Making T1 a **required** status check. That follows the green-baseline sweep (T1 green for a week, quarantine list shrinking). Branch protection on `main` has no required status checks today. This feature does not change that.
- Migration, schema-snapshot, backup-before-migrate, MCP tool-schema and hook-payload contract checks. These belong to nan-026 (#1065). This feature only provides the named slot.
- Changing `release.yml`, and T4 promotion-by-digest. nan-028 owns these (D-010). T1 must not break `release.yml`.
- T2 work (nan-027): full infra-001, HTTPS parity, container build and smoke, version skew, `init --bundle` round-trip (#814), SHA-tagged candidates, and the gate-execution manifest (P4). This feature only designs job outputs so P4 can be added later.
- T3 work: nightly eval, the flake detector, self-hosted runners (nan-029/030). No self-hosted label is reachable from any T1 trigger.
- Promoting any `cargo-deny` check to deny. Promotion is a later change per check.
- Fixing the quarantined tests themselves (green-baseline sweep bugfixes: #1038, #1054, #1055, #1051, #958, #757, #746, #815, #976, the 15 xfails).
- Fixing #1062 (the misleading readiness message). T1 only stops model readiness from gating PRs by caching the model.
- Expanding or narrowing the platform matrix. Rust stays Linux-only and the Node grid stays as it is today (D-011). No Windows package-suite cell and no macOS Rust build.
- Re-enabling latency enforcement. It stays report-only (nan-024 D-096).
- Moving Layer 1 parity regeneration or drift checks (`scripts/check-parity-drift.sh`) into CI. They stay local.
- `q9-windows-mcp-proof.yml`, `collective-adoption.yml` and `collective-preadoption-check.yml`. These are untouched.
- W0 hard enforcement, and any refactor or split to satisfy W0 limits (W1/W2 belong to V2; D-018). The ratchet ships warn-only.
- Any `pull_request_target` trigger or repo secret in T1 (D-020).

## Background Research

### Current check inventory (must be preserved; D-005, D-006, D-011)

Nothing listed here is a required status check today. "Gating" means the job turns the workflow red. "Report-only" means the job never fails the run.

| # | Workflow | Job | OS / Node cells | Command(s) | Needs binary | Gating? | Disposition in T1 |
|---|----------|-----|-----------------|------------|--------------|---------|-------------------|
| 1 | ci.yml | enforce-inference-sites | ubuntu-latest (1) | `bash scripts/check-inference-sites.sh` | no | gating | Keep. Rust convention check, Linux-only |
| 2 | ci.yml | hook-client-matrix | Node 18/20/22/24 × ubuntu/macos/windows (12) | `npm run test:hook-client` (unit + Layer 1 replay; fd-0 path on Windows) | no | gating | Keep all 12 cells |
| 3 | ci.yml | package-suite | Node 18/20/22/24 × ubuntu/macos (8; Windows excluded by design, #5781) | `npm run test:package`, `npm run test:opencode-plugin` (serial) | no | gating | Keep all 8 cells. Windows stays excluded |
| 4a | ci.yml | hook-client-audit | ubuntu / Node 20 (1) | `node test/check-zero-deps.js` | no | gating | Keep |
| 4b | ci.yml | hook-client-audit | same | `node test/check-hook-client-size.js` | no | gating | Keep |
| 4c | ci.yml | hook-client-audit | same | `npm run test:audit-suites` (orphan-suite audit) | no | gating | Keep |
| 4d | ci.yml | hook-client-audit | same | `node test/check-test-count.js` (NFR-04) | no | gating | Keep, once. Merges with #10 |
| 5 | nan-024-e2e.yml | build-server | ubuntu-22.04 (1), Rust 1.89, cargo cache, ORT wheel | `cargo build --release` (rpath `$ORIGIN`) → artifact `unimatrix-server-linux` | produces | gating | Becomes the single build-once job (D-007) |
| 6 | nan-024-e2e.yml | wiring-e2e | Node 20/24 × ubuntu/macos/windows (6), TLS cert via openssl | `npm run test:wiring-e2e` (HTTPS stub) | no | gating | Keep all 6 cells |
| 7 | nan-024-e2e.yml | wiring-e2e-local | ubuntu-22.04 / Node 20 (1) | `E2E_REQUIRE_LOCAL=1 E2E_SERVER_BINARY=… npm run test:wiring-e2e` | yes | gating | Keep. Consumes the build-once artifact |
| 8 | nan-024-e2e.yml | parity-layer2 | ubuntu-22.04 / Node 20 (1) | `npm run test:hook-client:layer2` | yes | gating (AC-08) | Keep gating. Consumes the build-once artifact |
| 9 | nan-024-e2e.yml | latency-gate | ubuntu/macos/windows / Node 22 (3) | `benchmark-wiring.js --report-only` + JSON artifact | no | **report-only** (`continue-on-error`, D-096) | Keep report-only on 3 OSes |
| 10 | nan-024-e2e.yml | test-count | ubuntu / Node 20 (1) | `node test/check-test-count.js` | no | gating | Duplicate of 4d. Collapse to one (D-005) |

Totals: ci.yml has 22 job cells; nan-024-e2e.yml has 13. Triggers: ci.yml runs only on `pull_request` to `main`. nan-024-e2e.yml runs on `pull_request` to `main`, on `push` to `feature/nan-024` (stale) and on `workflow_dispatch`. Both use `permissions: contents: read` and per-ref concurrency with cancel-in-progress.

The platform split per D-011:
- Rust work is Linux-only: build, fmt, clippy, unit tests, infra-001, inference-site check, cargo-deny, the W0 ratchet, wiring-e2e-local and parity-layer2.
- The Node grid is ubuntu/macos/windows × Node 18–24 as listed above.

### New T1 checks (from #1064)

These have no current equivalent. All run on Linux (D-011).

| Check | Source | Gating? |
|-------|--------|---------|
| Pinned toolchain + `cargo fmt --check` | #1044 | gating |
| `cargo clippy --workspace --all-targets -- -D warnings` | #1044, #756, #688 | gating |
| Rust unit tests minus the issue-linked quarantine list | #1064 | gating |
| infra-001 smoke, native pytest against the build-once binary | #1064, D-009, #979 | gating |
| Real Node `init` into temp HOME + projectHash read-back | #1063 | gating |
| W0 size ratchet vs committed baseline | V2 plan step 7, D21 | gating |
| cargo-deny advisories / bans / licenses | #1064 | warn-only, per check |
| Negative proof (broken MCP response, broken install layout) | D-004, D-008 | gating when it runs |
| Smoke timing measurement | #1064 | report (decides split) |

### Codebase findings

- **No `justfile` exists.** No `rust-toolchain.toml` and no `deny.toml` either. `rust-version = "1.89"` (MSRV) is in the root `Cargo.toml`, which is at version 0.12.1.
- **The toolchain pin interacts with untouchable files.** `release.yml` (×2), `nan-024-e2e.yml`, the infra-001 Dockerfile (`rust:1.89-bookworm`) and the root Dockerfile all pin 1.89 independently. A repo-root `rust-toolchain.toml` overrides `dtolnay/rust-toolchain@1.89` inside `release.yml` jobs and would silently change the release toolchain, which conflicts with D-010. The pin mechanism must be chosen with that in mind.
- **`.cargo/config.toml`** sets `build.jobs = 6` and ORT env defaults. The comment says this is local-only, but it applies on CI runners too. `CARGO_BUILD_JOBS` can override it.
- **ORT** comes from `.github/scripts/install-ort-linux.sh`, which installs a hash-pinned PyPI wheel; the GitHub release asset returns 404 (#5912). `release.yml` and both Dockerfiles share this script, so changes to it reach release.
- **infra-001 binary resolution** (`harness/conftest.py`): it uses `UNIMATRIX_BINARY`, then `target/release`, then `target/debug`. A session preflight runs `<binary> version` and must match the workspace `Cargo.toml` version (GH#685). This holds for a same-SHA build. The harness needs Python 3.11+ (`tomllib`) plus pytest, pytest-timeout and pytest-json-report.
- **infra-001 size**: 37 `@pytest.mark.smoke` occurrences (pytest.ini says "~15 tests, <60s" and #840 says 23), 21 xfail references, and 9+ suites. Smoke duration on GH runners is unmeasured.
- **Embedding model**: the server polls for "embedding model loaded". The cache dir comes from `UNIMATRIX_MODEL_CACHE`, else `dirs::cache_dir()/unimatrix/models`. `unimatrix model-download` warms it; `release.yml` does this before its parity gate (#851). The model comes from HuggingFace (`sentence-transformers/all-MiniLM-L6-v2`).
- **#979**: the infra-001 Dockerfile builder stage runs `cargo test --lib --workspace` as a hard gate. The native-pytest mode (D-009) decouples T1 by construction. The Docker path is still used by local USAGE-PROTOCOL instructions.
- **Rust unit tests**: 38 `#[ignore]` sites today. No quarantine-list mechanism exists. `cicd.md` mentions `nextest` for T0.
- **W0**: 139 `.rs` files under `crates/` exceed 500 raw lines. ass-111 S8 measured 138 raw, of which 37 are production files over 500 and 15 are test-only files over 1,000. D-018 adopts the S8 limits (R2 production 500 raw, R3 test file 1,000 raw, R5 baseline-only exemptions; R1 inline-test and R4 fn-length are warn-only if included).
- **Recent run (2026-11-27)**: both workflows completed in about 3 min wall-clock, with build-server warm-cached. This is not a cold-build figure.
- **Gate 3c today**: the delivery protocol tells the tester to run `pytest -m smoke` and the validator to verify it. The validator's bugfix check set runs `cargo test --workspace` (timeout wrapper) and `cargo clippy --workspace -- -D warnings`. No command is shared with CI.
- **release.yml** depends on `product/test/infra-001/scripts/release-gate-lib.sh`, `docker-*-smoke.sh`, `suites/test_https_uds_parity.py -m parity` and the harness conftest. T1 edits to infra-001 harness files therefore reach the release path.

### Unimatrix knowledge applied

- #5973: CI model and the CI-vs-Gate-3c contract. Layer 1 is replayed in CI and never regenerated there. Package-suite tests must be registered in an explicit file list and pass the orphan audit.
- #5915: Gate 3c must cite each merge-gating workflow's run ID on HEAD. "Will run on PR" is never a PASS.
- #5912: CI traps. ORT comes from the PyPI wheel. Windows TMP is an 8.3 short path. `$GITHUB_WORKSPACE` must be used under `working-directory`. Latency is noise-dominated, hence report-only.
- #840: infra-001 commands and xfail triage rules.
- #5327: the stale-binary preflight. A same-SHA build-once artifact satisfies it.
- #5980: PL-SHIP `done_when (1)`. A broken MCP response or install layout must fail a *required* PR check. This feature makes it fail T1; the "required" part follows the sweep.

## Proposed Approach

1. **Entry-point layer first.**
   - Add a repo-root `justfile` with `ci-pr` as the aggregate target and one target per check, for example `rust-fmt`, `rust-clippy`, `rust-test`, `build-release`, `infra-smoke`, `node-hook-client`, `node-package`, `node-audit`, `node-wiring-e2e`, `node-wiring-local`, `parity-layer2`, `init-temp-home`, `size-ratchet`, `deny`, `inference-sites` and `negative-proof`, plus a reserved `contract` target for nan-026.
   - Workflow steps call `just <target>` and contain no inline logic.
   - Targets that consume the binary read it from `UNIMATRIX_BINARY` (or `E2E_SERVER_BINARY`), so local runs and CI resolve it identically.
   - CI installs `just` at a pinned version.
2. **One consolidated T1 workflow.**
   - Integrate ci.yml and nan-024-e2e.yml (D-005, D-006). The workflow file name is an architect decision (D-014).
   - Trigger set: `pull_request` plus whatever mechanism runs T1 on HEAD before Gate 3c (#1039). The architect designs it so that one SHA is not run twice for push and pull_request (D-017).
   - Never `pull_request_target`, no repo secrets, `contents: read` (D-020). No self-hosted labels.
   - One Linux `build` job builds the release binary once (cargo and ORT cached) and uploads it. Every binary consumer `needs:` it and downloads that artifact (D-007, D-012).
   - Node matrix jobs keep their exact cells (D-011).
3. **infra-001 native.**
   - On ubuntu-22.04 (glibc-matched to the build): install ORT, restore the model from an `actions/cache` keyed by model hash (key definition is the architect's call, D-014), set `UNIMATRIX_BINARY`, and run `just infra-smoke`.
   - Record wall-clock time as a job output or summary.
   - Apply the split rule (all of smoke in T1 if it takes ≤ ~10 min, otherwise a subset in T1 and the rest in T2), decided from the measured times.
4. **Quarantine list.** A committed, issue-linked list that the unit-test target excludes and the nan-029 flake detector can consume. The mechanism (nextest or otherwise) is the architect's call (D-014).
5. **Negative proof** (D-004, D-008, D-015).
   - All injection is harness-side. There is no fault hook in the production binary.
   - (a) A stdio MCP shim corrupts a response around the build-once binary.
   - (b) An install-layout break is applied to the fixture **after** `init`, where the projectHash read-back observes it. This proves the read-back, not init's repair.
   - The job triggers on every PR and evaluates a committed path set covering T1 machinery. When that set is touched it runs the injections and asserts each one turns red. Otherwise it passes as an explicit no-op.
6. **Job outputs for later tiers.**
   - Each gate job emits a stable name and result output, so P4 and nan-026's contract slot plug in without layout changes.
   - The three cargo-deny checks run independently, each with its own warn/deny switch.
7. **W0 ratchet** (D-018).
   - An in-repo script plus a committed per-file baseline, using the ass-111 S8 limits: production `.rs` 500 raw lines, test files 1,000 raw lines, no-grow baseline, exemptions only through the baseline.
   - It ships warn-only, but is built so it can switch to enforcing later without restructuring.
   - R1 (inline tests) and R4 (function length) are included only as warn-only.
   - No source refactors.
8. **Gate 3c, delivery and bugfix** (D-003, D-019).
   - Edit `uni-delivery-protocol.md` (Stage 3c tester and Gate 3c), `uni-bugfix-protocol.md` and `uni-validator.md` (3c and bugfix check sets).
   - The tester and validator run `just ci-pr` (the Linux-runnable subset) and cite the T1 run ID on HEAD for every cell.
   - These edits are delivered on the feature branch.
9. **#979** (D-016). Remove the `cargo test --lib --workspace` builder-stage gate from `product/test/infra-001/Dockerfile`.
10. **Retire superseded paths** (D-019). After delivery exactly one CI method remains. The architect enumerates and retires every superseded path:
    - `nan-024-e2e.yml`, including its stale `feature/nan-024` trigger
    - the ad-hoc `cargo test` / `cargo clippy` / `pytest -m smoke` command blocks in the protocols and validator
    - any duplicate check
    - any local instruction that no longer matches the `just` targets (e.g. USAGE-PROTOCOL.md smoke commands)

    Each one is replaced by the matching `just` target or removed.
11. **Do not touch** `release.yml` (D-010). Edits to release-shared files (ORT install, infra-001 harness, `release-gate-lib.sh`, smoke scripts) must keep `release.yml` green (D-014).

## User-Facing Entry Points & Behavioral Outcomes

| # | Actor / entry point | Behavioral outcome |
|---|---------------------|--------------------|
| UO-01 | PR author opens or pushes to a PR to `main` | T1 runs automatically. A change that breaks an MCP response, the install layout, a Node cell, fmt, clippy or a non-quarantined unit test turns T1 red, and the failing check is named. Merge blocking takes effect once T1 is made required after the baseline sweep (out of scope). Until then, red is visible but advisory. |
| UO-02 | PR author whose change is behavior-safe (e.g. a module split) | T1 is green. infra-001 is layout-resilient, so moving code does not redden it. |
| UO-03 | Developer runs `just ci-pr` (or one target) locally | The Linux checks run with the same commands, toolchain and binary resolution as CI, and give the same pass/fail. |
| UO-04 | Developer pushes a feature or bugfix branch before any PR, or dispatches T1 manually | T1 runs on HEAD, so cross-OS Node cells are proven before Gate 3c (#1039, #5915). |
| UO-05 | Delivery and bugfix Gate 3c validator (and Stage 3c tester) | Runs `just ci-pr` locally and cites the T1 run ID on HEAD. "Will run on PR" is a blocker, not a PASS. |
| UO-06 | Contributor changes T1 machinery (workflow, `justfile`, CI scripts, infra-001 harness) | The negative-proof job runs, and is red if an injected break no longer turns T1 red. |
| UO-07 | Contributor changes only unrelated files | The negative-proof job completes as a no-op pass. It never sits pending. |
| UO-08 | Author adds a test that flakes | The test can be quarantined only with a linked GH issue. An unlinked entry fails T1. |
| UO-09 | Author grows a file past its W0 baseline, or adds a new file over the cap | The W0 ratchet reports a warning naming the file and its counts. T1 stays green (warn-only, D-018). |
| UO-13 | Fork contributor opens a PR | T1 runs under `pull_request` with no secrets and read-only permissions. No `pull_request_target` path exists. |
| UO-14 | Developer or agent looks for "how to run CI" | One method exists: the `just` targets. No superseded workflow or protocol command remains. |
| UO-10 | Dependency with an advisory, ban or license issue | It appears in the T1 cargo-deny report. T1 stays green (warn-only). |
| UO-11 | Release maintainer tags a release | `release.yml` behaves exactly as before. |
| UO-12 | nan-026 author adds contract checks | Fills the reserved `just contract` target and T1 slot, using the build-once binary, with no T1 restructuring. |

## Acceptance Criteria

- AC-01: A single T1 workflow runs on every `pull_request` to `main` and can be run on HEAD before Gate 3c without a PR (#1039). One SHA does not produce duplicate push and pull_request T1 runs (D-017). Every T1 job step invokes a `just` target, with no inline test logic beyond environment provisioning.
- AC-02: Every check in the inventory table (rows 1–10) is present in T1 with an identical OS/Node cell set and identical gating status. parity-layer2 is gating. latency-gate is report-only on ubuntu/macos/windows. package-suite has no Windows cell. The test-count guard runs exactly once.
- AC-03: Rust jobs run only on Linux. The Node matrices remain ubuntu/macos/windows × Node 18/20/22/24 (hook-client), ubuntu/macos × 18–24 (package-suite) and ubuntu/macos/windows × 20/24 (wiring-e2e). No cell is added or removed (D-011).
- AC-04: `nan-024-e2e.yml` is deleted. No check exists in two workflows.
- AC-05: Exactly one job per T1 run executes `cargo build --release`. infra-001, wiring-e2e-local, parity-layer2, init-temp-home and the negative proof all consume its artifact. No other T1 job compiles the server binary.
- AC-06: A committed toolchain pin is used by both local `just` targets and T1. `just rust-fmt` (`cargo fmt --check`) and `just rust-clippy` (`-D warnings`, workspace, all targets) pass on the feature branch and are gating in T1. `release.yml`'s effective toolchain is unchanged (D-013).
- AC-07: `just rust-test` runs the workspace unit tests minus a committed quarantine list. Every entry carries a GH issue reference, and an entry without one fails the target. The list format is documented as consumable by nan-029. The unit-test job is independent of the infra-001 job: a unit failure does not prevent infra-001 from running (#979).
- AC-08: `just infra-smoke` runs infra-001 `-m smoke` natively with pytest against the build-once binary via `UNIMATRIX_BINARY`, with no docker compose. The GH#685 version preflight passes.
- AC-09: The embedding model is restored from an `actions/cache` entry keyed by a model hash. A warm-cache T1 run makes no model network download.
- AC-10: `just init-temp-home` runs real Node `init` into a temporary HOME against the built binary and asserts projectHash read-back. It is gating, and it never touches the real `~/.unimatrix` (#1054).
- AC-11: `just size-ratchet` checks production `.rs` files against 500 raw lines and test files against 1,000 raw lines, with a committed per-file no-grow baseline as the only exemption path (D-018). It emits warnings naming each violating file (a new file over the limit, or a baselined file that grew) and never fails T1. Switching to enforcing is a single configuration change. No source file is refactored to satisfy it.
- AC-12: `just deny` runs cargo-deny advisories, bans and licenses as three independently reported checks. All are warn-only. Promoting one to deny is a single-line change per check.
- AC-13: Negative proof (MCP): a committed job injects a broken MCP response through a harness-side stdio shim and asserts the infra-001 T1 target exits non-zero, naming the failed gate. The production binary contains no fault hook (D-015).
- AC-14: Negative proof (install layout): the job breaks the install layout after `init` and asserts the projectHash read-back target exits non-zero (D-015).
- AC-15: The negative-proof job triggers on every PR. It runs the injections whenever a committed path set covering T1 machinery is touched, and otherwise passes as an explicit no-op. A PR that touches T1 machinery cannot complete T1 green unless the injections ran and failed as expected.
- AC-16: Smoke wall-clock time is captured from the first T1 runs. The T1/T2 split decision is recorded with the measured figures in the feature's testing report.
- AC-17: Each T1 gate job exposes a stable job name and result output. A reserved `just contract` target and T1 slot exist for nan-026 (a real no-op that passes; no TODO stub).
- AC-18: `uni-delivery-protocol.md` (Stage 3c and Gate 3c), `uni-bugfix-protocol.md` and `uni-validator.md` (Gate 3c and bugfix check sets) instruct running `just ci-pr` and citing the T1 run ID on HEAD. These edits are delivered on the feature branch (D-003, D-019).
- AC-19: `release.yml` is byte-identical to `main`. Any change to a file it consumes is justified as release-neutral, and `release.yml` stays green (D-010, D-014).
- AC-20: On the feature branch's own PR, T1 runs green on HEAD across all cells. Gate 3c cites that run ID.
- AC-21: No T1 workflow uses `pull_request_target`, references a repo secret or targets a self-hosted runner. Permissions are `contents: read` (D-020).
- AC-22: `product/test/infra-001/Dockerfile` no longer runs `cargo test --lib --workspace` in its builder stage. #979 is closed by the feature PR (D-016).
- AC-23: Exactly one CI method remains (D-019). The design enumerates every superseded workflow, protocol, validator and doc command path, and each is removed or replaced by a `just` target. A repo search for the retired command forms (e.g. inline `cargo test --workspace` / `pytest -m smoke` gate instructions in protocols and the validator) finds only `just` invocations.

## Constraints

- **D-020 fork-PR security.** T1 runs on `pull_request` only, uses no repo secrets and never uses `pull_request_target`. The repo is public and fork PRs run their own workflow files.
- **D-012 sizing.** No deferral and no cuts at scope time. If size forces a cut, escalate to the human with the cut list. Clippy cleanup (#756/#688) is the first candidate.
- **D-018 W0 limits.** Production `.rs` 500 raw lines and test files 1,000 raw lines, with a no-grow per-file baseline and exemptions only through the baseline (ass-111 S8 R2/R3/R5). Warn-only, no refactors. This limit supersedes the #693 standard (code-only, 1,000 hard / 600 soft) for this ratchet. #970 (mechanize the Gate 3b modularity check) overlaps: this ratchet either narrows it to the Gate 3b auto-file step or absorbs it. The architect and synthesizer confirm which and update #970/#693 accordingly.
- **D-011 platform split.** Rust components (server binary, infra-001, Rust lint/test) are Linux-only. The Node client keeps its OS × Node grid exactly as listed. Consolidation must neither narrow nor expand either side.
- **D-010 / release isolation.** `release.yml` is not edited. It shares `install-ort-linux.sh`, `ort-requirements.txt`, the infra-001 harness, `release-gate-lib.sh` and the 1.89 pin pattern. A root `rust-toolchain.toml` would override release's `dtolnay/rust-toolchain@1.89`.
- **glibc match.** The binary is built on ubuntu-22.04 and must run on the consumer runners. Consumers must use ubuntu-22.04, not `ubuntu-latest`, or the build must target a compatible glibc. The artifact carries only the binary; ORT is installed on each consumer (rpath `$ORIGIN`).
- **Artifacts drop the exec bit.** Consumers must `chmod +x`. `download-artifact` paths are repo-root relative (#851).
- **ONNX model** comes from HuggingFace. Cold fetches are slow and flaky (#1062, #851). The server's readiness wait depends on model load.
- **Budget**: T1 ≤ 15 min (cicd.md). The smoke split rule triggers at about 10 min. A cold `cargo build --release` of the workspace on GH runners is unmeasured. `.cargo/config.toml` caps jobs at 6.
- **Public repo.** All logs and artifacts are public, so no secrets and no live-store data in T1.
- **GH Actions path filters** leave required checks pending when skipped. The negative-proof trigger must use in-job path evaluation, not workflow-level `paths:`.
- **Clippy debt.** `-D warnings` fails today on newer toolchains (#756 lists dozens of `collapsible_if` sites; #688). The chosen pin decides how much remediation is in scope.
- **Package suites** require serial execution (`--test-concurrency=1`), an explicit file-list registration, and home isolation (`home-guard.js`; #5972).
- **Layer 1 goldens** are replayed in CI and never regenerated there.
- **Anti-stub rule** (CLAUDE.md): the nan-026 slot cannot be a TODO.
- **Bootstrap.** This feature's own Gate 3c is the first to use the new contract, so T1 must exist and have run on HEAD before Gate 3c.

## Resolved Decisions (scope review, D-021)

| Former question | Resolution |
|-----------------|------------|
| Q1 D-007 sizing | D-012: no deferral and no cuts. Escalate to the human with a cut list if size forces one |
| Q2 Toolchain pin | D-013: architect decides after measuring the clippy delta. Must not change release.yml's effective toolchain |
| Q3 Quarantine mechanism | D-014: architect ADR. Issue-linked, consumable by the nan-029 flake detector |
| Q4 W0 policy | D-018: ass-111 S8 limits, warn-only, baseline, no refactors |
| Q5 Model cache key | D-014: architect ADR |
| Q6 Injection seam | D-015: harness-side stdio shim plus a fixture layout break after init. No prod fault hook |
| Q7 Fate of ci.yml | D-014: architect ADR |
| Q8 #979 Docker gate | D-016: removed; nan-025 closes #979 |
| Q9 Bugfix Gate 3c | D-019: bugfix Gate 3c uses `just ci-pr`. One CI method remains and superseded paths are retired |
| Q10 projectHash read-back | D-014: architect ADR. Must keep release.yml green if release-shared files change |
| Push + PR double run | D-017: architect designs the trigger set to avoid it |

## Architect Decisions (to be made in design, within the constraints above)

- Toolchain pin version and mechanism (D-013).
- Quarantine mechanism and list format (D-014).
- Model cache key definition (D-014).
- T1 workflow file name and check names (D-014).
- projectHash read-back implementation and sharing (D-014).
- Trigger set for pre-PR runs without duplicates (D-017).
- Committed path set for the negative-proof trigger (D-008).
- Inventory of superseded paths to retire (D-019).
- Whether W0 includes R1/R4 (warn-only if included), and how #970/#693 are updated (D-018).

## Tracking

GH #1064. Absorbs #1044, #1039, #979, #756, #688 and #1063 (init part). Capability PL-SHIP (#5980).
