# Scope Risk Assessment: nan-025

## User-Facing Entry Points & Behavioral Outcomes

Carried from SCOPE UO-01..UO-14. Each outcome holds no matter which workflow, job or script layout the architect picks.

| UO | Entry point (how the user/agent invokes it) | Path-independent outcome they must observe |
|---|---|---|
| UO-01 | Open or push to a PR targeting `main` | T1 runs. A broken MCP response, install layout, Node cell, fmt, clippy or non-quarantined unit test turns it red, and the failing check is named |
| UO-02 | PR that is behavior-safe (e.g. a module split) | T1 is green. Moving code alone does not redden infra-001 |
| UO-03 | `just ci-pr` or `just <target>` run locally | Same commands, toolchain and binary resolution as CI, with the same pass/fail on the Linux subset |
| UO-04 | Push a branch with no PR, or dispatch manually | T1 runs on that exact HEAD SHA, including the cross-OS Node cells |
| UO-05 | Gate 3c validator or tester (delivery and bugfix) | Runs `just ci-pr` and cites a T1 run ID for the HEAD SHA. "Will run on PR" is a blocker |
| UO-06 | Change T1 machinery (workflow, justfile, CI scripts, harness) | The negative proof runs, and is red if an injected break no longer turns T1 red |
| UO-07 | Change only unrelated files | The negative-proof check completes as an explicit no-op pass and is never left pending |
| UO-08 | Add a flaky test to quarantine | Accepted only with a linked GH issue. An unlinked entry turns T1 red |
| UO-09 | Grow a file past its W0 baseline or cap | A warning names the file and its counts. T1 stays green |
| UO-10 | Dependency with an advisory, ban or license issue | It appears in the T1 cargo-deny report, one result per check. T1 stays green |
| UO-11 | Tag a release | `release.yml` behaves exactly as before: same toolchain, same harness behavior, green |
| UO-12 | nan-026 fills `just contract` | Its checks run in T1 against the build-once binary with no restructuring |
| UO-13 | Fork contributor opens a PR | T1 runs with no secrets and read-only permissions |
| UO-14 | Anyone looks for "how to run CI" | Only the `just` targets exist. No retired command form remains in workflows, protocols, validator or docs |

## Technology Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---|---|---|---|---|
| SR-01 | A repo-root `rust-toolchain.toml` overrides `dtolnay/rust-toolchain@1.89` inside `release.yml`, the root Dockerfile and the infra-001 Dockerfile, silently changing the release toolchain. T1 stays green, because nothing in T1 exercises release | High | High | Choose a pin mechanism that cannot reach release jobs (e.g. an explicit `+toolchain` in `just` targets or an env var). Prove that release's effective toolchain is unchanged with a check, not by assertion |
| SR-02 | Clippy `-D warnings` at the chosen pin exposes large debt (#756, #688). The remediation size is unknown, and a newer pin multiplies it | High | High | Measure the clippy delta at 1.89 and at the candidate pin before fixing the pin. If remediation is too large, escalate the cut list under D-012 rather than loosening `-D warnings` |
| SR-03 | Neither the cold `cargo build --release` time nor the native smoke time on GH runners has been measured. T1 has a 15-minute budget, and with one build every consumer sits behind it on the critical path | High | Med | Measure early (spike-grade). Design the smoke subset split and the cargo/ORT cache keys so a cold-cache run is survivable. Report cold and warm times separately |
| SR-04 | Model cache miss: the first run, a cache eviction or a key change falls back to HuggingFace, which is flaky (#1062, #851), so PRs go red for reasons unrelated to the change | Med | High | On a miss, retry the download with a bounded timeout and report the miss explicitly. Key the cache on a pinned model revision or hash, not on `latest` |
| SR-05 | glibc or ORT mismatch: the binary is built on ubuntu-22.04, but a consumer runs on `ubuntu-latest` or lacks ORT next to the binary (rpath `$ORIGIN`), and the exec bit is dropped | Med | Med | Pin every binary consumer to ubuntu-22.04. Put `chmod +x` and ORT install inside a shared `just` provisioning step, not copied per job |
| SR-06 | `just` on the Windows and macOS Node cells: the recipe shell, path quoting and the Windows 8.3 TMP path (#5912) differ from Linux, so a cell can pass vacuously or fail on shell semantics | Med | Med | Run Node-cell targets through a fixed, explicitly set shell. Assert the expected test count runs in each cell (reuse the test-count guard) |

## Scope Boundary Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---|---|---|---|---|
| SR-07 | Size: 15 goals, 23 ACs, protocol edits, Dockerfile changes, a new ratchet, cargo-deny and the negative proof, all with no cuts (D-012) | High | Med | Have the architect publish component sizing early, so any D-012 escalation happens at design and not at Gate 3b |
| SR-08 | Under D-019 and AC-23 every superseded path must be enumerated. Missing one (USAGE-PROTOCOL, README, skills, agent defs, the Docker smoke instructions) leaves two CI methods in place | Med | High | Base the inventory on a repo-wide search for the retired command forms (`cargo test --workspace`, `pytest -m smoke`, `cargo clippy`, the Docker compose smoke). Make that search the AC-23 test |
| SR-09 | The W0 split between "test file" and production file is ambiguous (`tests/` directories vs inline `mod tests` vs `*_tests.rs`). A wrong split misreports the 139 over-limit files and poisons the baseline | Med | Med | Define the classification rule explicitly in the spec. Generate the baseline from the same script that checks against it |
| SR-10 | Warn-only checks (W0, cargo-deny) can fail open on config or tool errors: a `deny.toml` parse error or a crashed script reports as a "warning" | Med | Med | Warn-only applies to findings only. Tool, config or parse failures must turn T1 red, using a distinct exit code (#5180) |

## Integration Risks

| Risk ID | Risk | Severity | Likelihood | Recommendation |
|---|---|---|---|---|
| SR-11 | Edits to release-shared files (`install-ort-linux.sh`, the infra-001 harness `conftest.py`, `release-gate-lib.sh`, smoke scripts) pass T1 but break `release.yml`, and that only shows at tag time, after npm has published (the v0.12.0 failure class) | High | Med | Minimize edits to shared files. For each one that is unavoidable, T1 (or the negative-proof path set) must exercise the release-side call path, e.g. a parity-gate dry run. "Release-neutral" must be backed by evidence |
| SR-12 | The quarantine list drifts: a renamed or moved test is silently un-quarantined (flaky red), or a stale or over-broad filter excludes more tests than listed (silent coverage loss) | Med | Med | A listed entry that matches no test fails the target, and each entry matches exactly one test. Keep the format stable for nan-029 |
| SR-13 | The binary fallback in `conftest.py` (`UNIMATRIX_BINARY` → `target/release` → `target/debug`) plus a version-only preflight (GH#685) lets a stale local binary with the same version pass `just infra-smoke` | Med | High | `just` targets set `UNIMATRIX_BINARY` explicitly and fail if it is missing. Locally they build or verify a same-SHA binary rather than falling through |
| SR-14 | Removing the Dockerfile `cargo test --lib` gate (#979) changes the local Docker smoke path that USAGE-PROTOCOL still documents | Low | Med | Retire or redirect the Docker smoke instructions in the same change (ties to SR-08) |
| SR-15 | Bootstrap: this feature's own Gate 3c uses protocol edits and a workflow that exist only on the feature branch. A `workflow_dispatch` trigger on a workflow that is not yet on `main` cannot be dispatched | Med | High | The pre-PR HEAD run for this feature must come from a push trigger on the branch. Document the dispatch limitation |

## Path-Divergence Risks

| Risk ID | Entry point | Divergence (path that works vs. path the user invokes) | Recommendation |
|---|---|---|---|
| SR-16 | UO-03, local `just ci-pr` | CI uses the pinned toolchain, a clean tree and the build-once artifact. Locally the toolchain is 1.97.1, `target/` is stale and binary resolution falls back, so local green does not equal CI green | `just` targets enforce the pin themselves (e.g. `cargo +<pin>`) and reject an implicit binary (SR-13). `ci-pr` prints which subset it ran and which cells it did not |
| SR-17 | UO-05, Gate 3c | The validator runs `just ci-pr` (Linux subset only) and cites a T1 run whose SHA is not HEAD, because fix commits landed after the run. The macOS and Windows cells were never proven on that HEAD | The citation must name the HEAD SHA, and the validator checks that it matches `git rev-parse HEAD`, for every cell including the non-Linux ones (#5915) |
| SR-18 | UO-04, push before PR, versus UO-01, PR | Dedupe (D-017) chosen so pushes are skipped when a PR exists, or the reverse, leaves one of the two entry points with no run on HEAD. Fork PRs never get push runs | Both entry points must give exactly one run per SHA. Test both: a branch with no PR, and a branch with a PR (same repo and fork) |
| SR-19 | UO-06 and UO-07, negative proof | In-job path evaluation computes the diff wrongly (shallow clone, no merge base on a push run, a renamed path), sees "untouched" and passes as a no-op. The proof never ran: a false green | Fail closed. If the diff base cannot be resolved, run the injections. Log the evaluated paths |
| SR-20 | UO-06, negative-proof assertion | The injection "turns T1 red" for the wrong reason (a setup error, a missing binary or a timeout), so the proof passes while the real detection is broken | Assert that the specific named gate failed on the injected fault (exit code plus gate name), not just any non-zero exit (#5180) |
| SR-21 | UO-11, release | T1 green is used as evidence of release safety, but release consumes shared files through a different path (Docker, `test_https_uds_parity.py`) | Same as SR-11. Release safety is never inferred from T1 green alone |
| SR-22 | UO-08, quarantine | An unlinked entry is accepted locally (the format check runs only in CI), or the check validates format but not that the issue exists | Run the same check in `just rust-test` locally and in CI. A format check is enough, because there are no secrets or API calls (D-020) |

## Assumptions

- **Proposed Approach §3**: infra-001 smoke can run natively on GH ubuntu-22.04 with only ORT plus a cached model. Not yet demonstrated; hidden dependencies (UDS paths, the HTTPS cert, tmp dirs) are possible.
- **Constraints, Budget**: T1 fits in 15 minutes including a cold release build. Unmeasured, and only warm runs (about 3 minutes) have been observed.
- **Codebase findings**: 1.89 can stay the pin without large clippy fallout. Unknown until the delta is measured (SR-02).
- **Goal 11 and AC-15**: an in-job path set can cover "T1 machinery" completely. A path left out of the set silently exempts it.
- **Non-Goals**: leaving T1 non-required is safe for this feature. A red T1 remains advisory, so UO-01 "cannot merge" is not yet true. That is accepted per scope, but it must not be reported as delivered PL-SHIP (#5980).
- **Goal 13**: validators can reach GH run metadata (`gh run list --commit`) from the delivery environment.

## Design Recommendations

1. SR-01 and SR-16: decide the pin mechanism first. It must reach local runs and T1 and must not reach release.
2. SR-03 and SR-02: measure cold build, smoke time and the clippy delta before finalizing the job graph. These numbers drive the subset split and any D-012 escalation.
3. SR-10, SR-19 and SR-20: every check that skips, warns or no-ops fails closed on tool or evaluation errors, with distinct exit codes (#5180).
4. SR-17 and SR-18: SHA identity is the contract. The trigger set and the Gate 3c citation both key on the exact HEAD SHA.
5. SR-11 and SR-21: list every release-shared file touched, each with release-path evidence.
6. SR-08: make the retired-command search the executable test for AC-23 and UO-14.
