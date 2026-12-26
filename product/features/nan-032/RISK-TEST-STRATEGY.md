# Risk-Based Test Strategy: nan-032

GH #1133. Sources: `SCOPE.md`, `DECISIONS.md`, `SCOPE-RISK-ASSESSMENT.md` (SR), `architecture/ARCHITECTURE.md` (ARCH), `specification/SPECIFICATION.md` (SPEC), ADRs in `architecture/ADR-INDEX.md`. `#NNNN` = Unimatrix entry.

Proof levels: **selftest** (`just ci-selftest`), **canary** (K1, K2, K4, K5; ARCH 9.3), **dry run** (ARCH 9.1), **delivery** (real run on the delivery HEAD), **inspection**. A selftest never replaces a canary or delivery proof named here.

All questions are decided (D-023 to D-037); the scenarios use the decided values. There is no K3: it proved an evidence change that D-028 declined.

## Risk Register

Severity and likelihood are rated before the mitigations of the architecture. Priority: High×High = Critical; High×Med or Med×High = High; High×Low, Med×Med or Low×High = Medium; the rest Low.

| Risk ID | Risk Description | Severity | Likelihood | Priority |
|---------|-----------------|----------|------------|----------|
| R-01 | Suites that never ran on arm64 expose several defects, one after another | High | High | Critical |
| R-02 | An `-arm64` job runs on an x64 runner and still reads as arm64 evidence | High | Med | High |
| R-03 | An arm64 job is green although its tests skipped themselves | High | Med | High |
| R-04 | The new `openssl` check misses an unusable `openssl`, or stops healthy jobs | Med | Med | Medium |
| R-05 | Changes to the evidence script loosen the rule that an unfinished or unsuccessful run is not evidence | High | Low | Medium |
| R-06 | An arm64 `latency` cell without a runner delays Gate 3c, or a failed one blocks it | Med | Med | Medium |
| R-07 | The verdict is green although an arm64 gating job is missing or not `success` | High | Low | Medium |
| R-08 | No arm64 runner: merges stall without a visible cause, or something bypasses the gate | High | Low | Medium |
| R-09 | Timing- or float-sensitive tests fail intermittently on arm64 once the gate is required | High | Med | High |
| R-10 | A warm run exceeds its limit: 20 minutes with the full `negative-proof`, otherwise 15 | Med | Med | Medium |
| R-11 | Cache growth evicts the caches of `main`, so T1 runs cold | Med | Med | Medium |
| R-12 | Cache state or time limit is misreported, so AC-12 is judged wrongly | Med | Low | Low |
| R-13 | Step aliases are rejected or behave differently in a called workflow | High | Low | Medium |
| R-14 | An arm64 consumer gets the x64 binary, or one report replaces the other | High | Low | Medium |
| R-15 | arm64 provisioning depends on image tools or on step order | Med | Med | Medium |
| R-16 | Re-pinned recipes fail, or run fewer tests, on Node 24 | Med | Med | Medium |
| R-17 | Node 18 or 20 stays in a pin, doc, comment or `engines` field | Low | Med | Low |
| R-18 | Registry, `needs`, matrices and fixtures disagree, or an arm64 job lacks the scope condition | High | Med | High |
| R-19 | The PR weakens the gate that judges it, or a proof is stale at merge | High | Low | Medium |
| R-20 | macOS legs are misreported after 18 and 20 are removed | Med | Low | Low |
| R-21 | The breaking-change marker is lost at merge | Med | Med | Medium |
| R-22 | A red check does not show that arm64 failed, or local `ci-pr` is read as arm64 proof | Med | Low | Low |
| R-23 | The fork-PR path behaves differently | Med | Low | Low |
| R-24 | The devcontainer pin is merged without a rebuild (accepted, D-026) | Low | High | Medium |
| R-25 | A product fix or loosened test enters as "trivial" or "test fault" | Med | Med | Medium |
| R-26 | The one-time purge deletes caches of `main` or of an open PR, or leaves entries it should delete | Med | Med | Medium |
| R-27 | The PR-close workflow deletes caches of `main` or of another open PR | Med | Med | Medium |
| R-28 | The PR-close workflow gives untrusted code or input a token with `actions: write` | High | Low | Medium |
| R-29 | Caches of closed PRs stay behind unnoticed | Med | Med | Medium |
| R-30 | The cache records are missing, late or not comparable | Low | Med | Low |

## Risk-to-Scenario Mapping

### R-01: Layered first-run defects on arm64
**Severity**: High. **Likelihood**: High (#5788: three defects surfaced in sequence).
**Impact**: Delivery stalls, or a real arm64 defect is hidden behind an earlier failure.

**Test Scenarios**:
1. Dry run: every suite in SPEC FR-22 has a recorded result; one suite's failure stops only consumers of a failed build.
2. After each fix, the failed suite and every suite that uses a changed file repeat (D-025). The evidence lists what was not repeated and why.
3. The T1 run of commit C is a full green pass over all arm64 suites after the last fix. A partial repeat does not replace it.
4. The dry run contains #1130 and #1136, and the HNSW suite shows as executed on arm64.

**Coverage Requirement**: Run ID, commit, result, class and disposition per recipe, created before the first arm64 job-graph commit (AC-23).

### R-02: `-arm64` job on an x64 runner
**Severity**: High. **Likelihood**: Med. `runs-on` is hand-written in 11 jobs, and a single-cell job name does not carry the OS, so evidence takes it from the registry.
**Impact**: x64 results stand in for arm64 (against D-019).
**Mitigation under test**: the runner check in `tools-check.js` (#6221, ARCH 5). It compares `process.arch` with the registry cells of `GITHUB_JOB`.

**Test Scenarios** (1 to 5 are selftests; the architecture is injected as a function argument. At least one mismatch also runs `tools-check.js` as a process, with `GITHUB_JOB` naming a job of the other architecture, to prove exit 2, #4876):
1. Wrong architecture, both directions: an `-arm64` job on x64 and an x64 job on arm64 give `T1-GATE tools-check ERROR wrong-arch job=<id> expected=<list> found=<arch>`, exit 2.
2. Every registry job: the 11 `-arm64` ids expect only `arm64`, `latency` accepts both, all others expect only `x64`. A match passes and prints the `runner job=...` line.
3. Unknown job with `T1_GRAPH=true`: `GITHUB_JOB` missing, empty, or not in the registry (for example the caller's id `t1`) gives `ERROR unknown-job`, exit 2.
4. Unknown job without `T1_GRAPH` (local run, `macos-remote`, `macos-status`): not checked, no error. A known job with a wrong architecture is still exit 2, in any workflow.
5. Several faults at once: all are printed, and the marker names the first in the order wrong-arch or unknown-job, missing-tool, version-drift.
6. Dry run: inside the called workflow, `GITHUB_JOB` prints `rust-test` and `rust-test-alias`. If it prints the caller's id, use the job-level `env` of ARCH 5 before commit C.
7. Delivery: `runner job=<id> ... found=arm64` in all 14 gating arm64 cells and in the arm64 `latency` cell, and `found=x64` in the x64 jobs. For `latency` the check accepts both, so its line must be read together with the label in the job name.
8. Inspection: `T1_GRAPH: 'true'` is set once, in the workflow-level `env` of `t1-jobs.yml`, and no job overrides it. Losing it switches off only the unknown-job case.

**Coverage Requirement**: All 15 arm64 cells, not a sample. The selftests clear `GITHUB_JOB`, `T1_GRAPH` and `CI` before each case, because the `ci-selftest` job sets all three itself.

### R-03: Green arm64 job, tests skipped
**Severity**: High. **Likelihood**: Med (#5788, #5180).
**Impact**: arm64 looks covered but is not.

**Test Scenarios**:
1. Dry run and delivery: executed and skipped counts per suite, arm64 against x64, same commit. Every difference is explained.
2. TLS cases show as executed, not skipped, on arm64 for Node 22 and 24.
3. Both `rust-test` logs are searched for the `skip_if_no_model` message; none found.
4. Tests skipped on **both** architectures are listed too, because a comparison cannot show them. Known: `headless-smoke.test.js` runs in `node-package`, which has no server binary.
5. No arm64 suite reports zero executed tests (NFR-04). `contract` is judged by `binary-verify`, because it registers no checks.

**Coverage Requirement**: A count table for every arm64 suite in the evidence.

### R-04: `openssl` check (C-2)
**Severity**: Med. **Likelihood**: Med. It runs in every Linux T1 job on both architectures except `scope` and `t1-verdict`. `macos-status` in `t1-macos.yml` is exempt too.
**Impact**: Too weak: TLS cases vanish silently after an image change. Too strict: all of T1, or docs-only PRs, are red.
**Mitigation under test**: `tools-check.js` calls `makeCaFixture()`, the helper whose `null` makes the TLS suites skip.

**Test Scenarios** (1 to 9 are selftests that run `tools-check.js` as a process and check exit code and marker):
1. `CI` set, Linux, `openssl` absent from `PATH`: exit 2, `T1-GATE tools-check ERROR missing-tool openssl`.
2. `CI` set, Linux, stub `openssl` that always fails: same marker, exit 2.
3. `CI` set, Linux, stub that fails only for `x509 -req` (CA signing): same marker, exit 2. A self-signed certificate alone would miss this.
4. `CI` set, Linux, working `openssl`: PASS, and the fixture directory is removed.
5. The helper throws or cannot be loaded: same marker, exit 2, never a pass.
6. `CI` unset, or platform not Linux: a missing `openssl` does not change the result, and the helper is not loaded.
7. **Exempt jobs (D-031, D-033)**: `openssl` missing with `GITHUB_JOB` `scope`, with `t1-verdict` and with `macos-status`: PASS. The runner check still applies to `scope` and `t1-verdict`: a wrong architecture in either is exit 2. `macos-status` is not in the registry, so it has no expected architecture (R-02 scenario 4).
8. `openssl` missing with every other registry job id, and with no job id: exit 2. The exemption is exactly three ids.
9. Missing `openssl` together with a version drift: both printed; the marker names `missing-tool`.
10. Delivery, x64: the logs of `node-hook-client` and `node-package` show `T1-GATE tools-check PASS`, and their TLS cases, `ca-trust-tls` included, executed.
11. Delivery, arm64: the same for `node-hook-client-arm64` and `node-package-arm64`, Node 22 and 24.

**Coverage Requirement**: Cases 1 to 9 run in the x64 `ci-selftest` job; there is no arm64 selftest job, so 10 and 11 are both required (AC-24). Windows and macOS cells stay green. The added time per job (measured locally: 0.8 to 1.0 s) is recorded for the critical path.

### R-05: Evidence rule loosened by accident
**Severity**: High. **Likelihood**: Low. The rule stays as it is (D-028, #6228), but `t1-evidence.js` changes its output next to it.
**Impact**: Gate 3c cites a run whose gates are not proven, as has happened before (#6031).

**Test Scenarios**:
1. `git diff` against the delivery base: `t1-runs.js` and `t1-main-status.js` are unchanged, and so are selftests E-2, E-4, E-7, RR-08 and RR-47.
2. Selftest: every gate `success`, arm64 `latency` queued or running: exit 1, `T1 still running on HEAD (run <id>)`.
3. Selftest: every gate `success`, arm64 `latency` cancelled, run concluded `cancelled`: exit 1, `newest T1 run <id> on HEAD concluded cancelled`.
4. Selftest: `cache_builds` and `full_proof` present, missing or malformed in `t1-gates.json`: the exit code is the same in all three cases.
5. Delivery: the cited run is completed with success on the delivery HEAD.

**Coverage Requirement**: Exit codes checked by running `t1-evidence.js` with the `gh` stub.

### R-06: arm64 `latency` and Gate 3c
**Severity**: Med. **Likelihood**: Med (SR-15).
**Impact**: A queued or cancelled cell delays evidence although every gate passed. The human accepted this (D-028). A failed cell must not block (D-011).

**Test Scenarios**:
1. Selftest: arm64 `latency` completed with `failure`, run concluded `success`: evidence exit 0 (E-7, RR-08, with the arm64 cell in the fixture).
2. Selftest: the verdict does not read `latency`; it is not in `needs`, and adding it is exit 2.
3. Selftest: after a re-run of the failed jobs, with `latency` now `success` and the gating results carried over: exit 0.
4. Selftest: a `main` run that waits only for `latency` reads `running` in `t1-main-status`.
5. Delivery: if `latency` gets no runner, the wait or re-run is recorded and evidence is cited only after it.

**Coverage Requirement**: Selftests with the recaptured fixture. No canary: the rule is today's, and D-028 removed the reason for K3.

### R-07: Verdict green without arm64
**Severity**: High. **Likelihood**: Low.
**Impact**: The core promise of the feature is broken.

**Test Scenarios**:
1. Selftest over all 11 `-arm64` ids: removed from `needs`, exit 2.
2. Selftest over all 11 ids with `failure`, `cancelled`, `skipped`, `abandoned`, empty and an unknown value: exit 1, id named.
3. K1: `rust-test` green, `rust-test-arm64` red, verdict red.
4. K2: x64 `node-hook-client` green, arm64 Node 22 cell red, Node 24 cell green, verdict red.
5. Selftest: a single missing Node cell of an `-arm64` job makes evidence exit 1 and names the cell. The verdict cannot see this.

**Coverage Requirement**: Loops over the registry, not a copied id list, plus a fixed check that there are 11 arm64 gating ids and 14 cells.

### R-08: No arm64 runner
**Severity**: High. **Likelihood**: Low (#6062, #6114).
**Impact**: All code merges stop; D-019 accepts this if it is visible and has no bypass.

**Test Scenarios**:
1. K4 queued, with the approved draft PR (D-025): the required check is not reported, merge is blocked, and the check list shows the queued job. Evidence is exit 1 with `T1 still running on HEAD (run <id>)`; it does not name the job.
2. K4 cancelled: verdict red and evidence exit 1, both naming `build-arm64`; the six consumers are skipped and listed under that build only.
3. K4: x64 jobs are all green, and neither verdict nor evidence accepts them for arm64.

**Coverage Requirement**: Real run in both states. Record the raw `needs` value.

### R-09: Intermittent arm64 failures
**Severity**: High. **Likelihood**: Med. x64-tuned deadlines, scalar float path.
**Impact**: A flaky required check blocks unrelated PRs. Quarantine is not allowed (D-015) and would remove x64 coverage.

**Test Scenarios**:
1. Dry-run repeats as listed in ARCH 9.1: `rust-test` ×3, `infra-smoke` ×3, `node-wiring-local` ×3, `parity-layer2` ×5, Node suites ×3 per version. Any failure counts.
2. The seed-rate check and UDS deadline tests: record duration and margin on arm64 against their limits.
3. All T1 runs of the delivery branch are listed with every arm64 red, including those that passed on re-run.
4. A suspected flake is measured by many runs of that one test before it is classed (#6173).

**Coverage Requirement**: No unexplained arm64 red in any recorded run. A few repeats do not find a flake of about 6% reliably (nan-031 had one), so scenario 3 matters as much as 1.

### R-10: Warm run over its limit
**Severity**: Med. **Likelihood**: Med. Five warm x64-only runs with the full proof took 13.6 to 14.6 minutes; arm64 times are unknown.
**Impact**: AC-12 fails and goes to the human; feedback slows for every PR.

**Test Scenarios**:
1. Dry run: durations of `build`, `infra-smoke` and full `negative-proof` on arm64, compared with x64 (ARCH 13), before the job graph is built.
2. At least two runs on the final HEAD with both builds warm: the duration line shows `limit 20, full negative-proof`, at most 20.0 minutes, and no `OVER`.
3. Only attempts that ran every job are counted; a partial re-run gives no usable time.
4. Queue wait per critical-path job is recorded, so runner limits and slow tests can be told apart.
5. `rust-test-arm64` duration is recorded; above 12 minutes, #6234 names the first step.

**Coverage Requirement**: Every delivery-branch run listed, not only the best. No canary run is used for timing. The 15-minute limit cannot be shown before merge, because every run of this PR runs the full proof; the first ordinary run after merge shows it.

### R-11: Cache capacity and clean-up
**Severity**: Med. **Likelihood**: Med (11.36 GB stored, limit 10 GB).
**Impact**: Cold runs on both architectures, or loss of the caches of `main`.

**Test Scenarios**:
1. The entry list from `just ci-cache-usage` before and after the dry run and right before the warm runs of AC-12. Any entry of `main` that has gone since the purge is named.
2. After runs of `rust-test-arm64`, no ARM64 `t1-dev` cache exists; after `build-arm64`, one ARM64 `t1-release` cache does.
3. After each run of K1, K2, K4 and K5, no Rust cache exists for its ref on any architecture (AC-24).
4. Inspection: `save-if` is false for `canary/*`, for ARM64 outside `t1-release`, and for the `pull_request` event (forks, D-036). The fork case cannot be shown live (D-032).
5. Clean-up of each throwaway branch (ARCH 9.4): list, delete by ID, list again is empty; the entries of `main` are the same before and after.
6. Dry-run branch: the same push starts T1 with the changed `save-if`, so besides the arm64 release cache it may save an x64 `t1-release` cache and the model cache (worst case about 1 GiB). Clean-up starts only when both the dry run and that T1 run have finished, covers all entries of the ref, and is complete before the next dry run. No arm64 `t1-dev` entry exists.

**Coverage Requirement**: Actions cache API output, not workflow inspection.

### R-12: Misreported cache state or time limit
**Severity**: Med. **Likelihood**: Low.
**Impact**: AC-12 passes on a cold run, or against the wrong limit.

**Test Scenarios**:
1. Selftest of `cacheStates`: all nine combinations of warm, cold and unknown.
2. Selftest of `fullProof`: either output `'true'` gives `true`; both `'false'` give `false`; one or both missing, empty or another value, with none `'true'`, give `null`.
3. Duration line: 17 minutes is `OVER` at limit 15 and not at 20; 21 minutes is `OVER` at 20; `full_proof` `false`, `null` or missing uses 15. The exit code never changes.
4. A manifest without the new fields prints `unknown` for both builds and for `negative-proof`, never `warm`. A negative time prints `?`.
5. A manifest whose new fields hold unexpected text, a newline and `T1-GATE` included, prints `unknown` and no forged line.
6. Delivery: the state of each build matches its rust-cache log, and `full_proof` matches the scope step of both `negative-proof` jobs.

**Coverage Requirement**: One cold and one warm real run compared with their logs.

### R-13: Step aliases
**Severity**: High. **Likelihood**: Low.
**Impact**: T1 does not start at all, or an arm64 job runs without its provisioning output.

**Test Scenarios**:
1. Dry run through `workflow_call`: `rust-test-alias` runs the same steps as `rust-test`; its `provision` output is set and its report exists.
2. Delivery: `build-arm64` reports `cache-hit` as warm or cold, not `unknown`.
3. Inspection: each of the 11 jobs aliases the `steps` of its own counterpart, not of another suite; condition, timeout and `needs` match SPEC FR-01.
4. Delivery: step names and `just` commands in each arm64 log equal those of the x64 log.

**Coverage Requirement**: Scenario 1 before commit C. If GitHub rejects aliases, stop and revisit #6221.

### R-14: Artifact mix-up
**Severity**: High. **Likelihood**: Low.
**Impact**: arm64 suites test the wrong binary; one architecture's report is lost.

**Test Scenarios**:
1. Delivery: the run holds `t1-server-linux-X64` and `-ARM64`, both junit and both infra-smoke reports. Download all; each is non-empty and the binaries have the right ELF machine type.
2. Each of the six arm64 consumer logs names the `-ARM64` server artifact and shows `binary-verify` PASS with the HEAD SHA.
3. Dry run: `binary-verify` on arm64 with an x64 binary exits 2, because it executes the binary.
4. Search of workflows, scripts, docs and protocols: no use of the three old artifact names remains.

**Coverage Requirement**: Real artifacts of the delivery run.

### R-15: arm64 provisioning
**Severity**: Med. **Likelihood**: Med (#1031 happened in `release.yml`).
**Impact**: All arm64 jobs go red at once after an image change.

**Test Scenarios**:
1. Delivery: `setup-python` runs before `ort-install` in every arm64 job that installs ORT, and the interpreter path is the provisioned one.
2. x64 logs show no extra Python step, so x64 is unchanged.
3. The tools in ARCH 5 are compared with what the arm64 logs show as taken from the image. `python3` in the Node suites is included: only jobs with `ort` or `python` provision it.
4. Jobs without a Node pin (`rust-test-arm64`, `infra-smoke-arm64`, `contract-arm64`, `build-arm64`) run gate scripts on the image's Node. Record that version.

**Coverage Requirement**: Logs of all arm64 job types.

### R-16: Node 24 on re-pinned recipes
**Severity**: Med. **Likelihood**: Med. `ci-selftest` already fails there.
**Impact**: Red T1, or a selftest that runs nothing and passes.

**Test Scenarios**:
1. Commit A: full T1 green on x64, before arm64 joins the graph.
2. `just ci-selftest` on Node 24 (T1) and on the current Node 18 container: the same test count, at least the higher of 362 and the count at the delivery base.
3. Recipe with no matching file: non-zero exit, observed by running it (#4876).
4. A failing test file makes the recipe exit non-zero.
5. The recipe expands `scripts/ci/test/*.test.js`, which does not descend into subdirectories. On the delivery HEAD, a recursive search for `*.test.js` under `scripts/ci/test/` finds only files directly in that directory (17 of 17 today; the only subdirectory is `fixtures/`), so none is missed.
6. A Node 24 failure in the dry run is repeated on x64 with the same version before it is classed.

**Coverage Requirement**: Test count from the T1 log.

### R-17: Leftover Node 18 or 20
**Severity**: Low. **Likelihood**: Med.
**Impact**: Users read a wrong floor, or CI tests a dead version.

**Test Scenarios**:
1. Search of the four files in AC-14: only 22 and 24; `latency` on 22.
2. Search of `packages/`, `scripts/`, `README.md` and `docs/` for 18 and 20 as supported versions.
3. `npm install` of each packed package on Node 20 warns `EBADENGINE`; on 22 and 24 it does not.

**Coverage Requirement**: Scenario 3 uses the packed tarball, because `npm ci` in the repository does not show what a user sees.

### R-18: Registry, workflow and fixtures disagree
**Severity**: High. **Likelihood**: Med. The skip fixture was already missed in SCOPE.
**Impact**: Red docs-only PRs, or a real skip read as `incomplete`.

**Test Scenarios**:
1. K5: a docs-only push from the stand-in main skips every arm64 job; verdict SCOPE-SKIP, exit 0; evidence exit 3.
2. Selftest: the recaptured `scope-skip-run.json` reads as `scope-skip`; with any one arm64 job removed or not skipped it reads as `incomplete`.
3. Each pushed commit A to E has a green `ci-selftest` and no unmapped, missing or duplicate cell.
4. Delivery: 45 cells. The x64 and Windows cells equal those of the base commit minus the six dropped ones, with single pins at 24.
5. `registry.test.js` fails if a listed client job ID is not in the registry, and checks `modes` of the arm64 cells.
6. Before Gate 3c, neither fixture is labelled synthetic; each cites its source run.

**Coverage Requirement**: K5 is mandatory.

### R-19: Self-judging change and stale proofs
**Severity**: High. **Likelihood**: Low.
**Impact**: The gate merges in a weaker form than was proven.

**Test Scenarios**:
1. Expected markers of K1, K2, K4 and K5 are committed before each push; differences go to the register, not only to the evidence (#6128).
2. A plain `git diff` between canary base D and the merge candidate over `scripts/ci/**`, `.github/**` and `justfile` lists only `scope-skip-run.json`. Otherwise the affected canaries are repeated, and those not repeated are listed with a reason.
3. Stand-in main: the byte check of #6105 passes. At most seven throwaway branches and one draft PR were used (D-025).
4. After a strict update from `main`, scenario 2 and `t1-evidence` run again on the new HEAD.
5. No `canary/*` branch or open canary PR remains.

**Coverage Requirement**: Evidence cites D, E and the merge candidate SHA.

### R-20: macOS legs
**Severity**: Med. **Likelihood**: Low.
**Impact**: A leg reads `missing` or `passed` wrongly.

**Test Scenarios**:
1. Selftests: legs 22 and 24 only; `started` from leg 22; an empty `n22_node-wiring-e2e` output reads missing.
2. `t1-macos-leg.sh` runs the three suites for 22 and 24.
3. Delivery: `just t1-macos-status` is valid or `missing`; the measured leg-22 time, or that no runner was supplied, is recorded.
4. Inspection: step limits add up to 16 of 30 minutes, and the 300 s step limit is above the 270 s leg limit.

**Coverage Requirement**: Output names in the workflow match the registry-derived names that `t1-macos.js` reads.

### R-21: Breaking-change marker
**Severity**: Med. **Likelihood**: Med. Rebase keeps commit subjects and drops the PR title.
**Impact**: Users on Node 18 or 20 get no notice.

**Test Scenarios**:
1. Gate 3c: the subject of commit A, which changes `engines`, equals the text in ARCH 8. No other commit has `!:` in its subject or `BREAKING CHANGE` in its body.
2. The changelog rule of `/uni-release`, applied to that subject, lists it under Breaking Changes and not under Features.
3. The merge recommendation gives the exact rebase command (D-024). A squash would replace commit A's subject.
4. After merge: `git log origin/main --format=%s` contains the subject of commit A once. This closes AC-20.

**Coverage Requirement**: 1 to 3 before merge. Until 4, AC-20 is reported as pending, never as passed.

### R-22: Unclear failure
**Severity**: Med. **Likelihood**: Low.
**Impact**: Authors cannot tell that arm64 failed, or trust a local x64 run.

**Test Scenarios**:
1. K1 and K2: the verdict line and the run summary contain the `-arm64` id; the check list and evidence show the Node version.
2. Evidence output on the delivery HEAD: 15 rows identifiable as arm64, none truncated.
3. `just ci-pr` on x64 lists "every linux-arm64 job" as not run locally; with `uname -m` stubbed to `aarch64` it names linux-x64.

**Coverage Requirement**: Text read from real output.

### R-23: Fork PR
**Severity**: Med. **Likelihood**: Low.
**Impact**: arm64 does not gate outside contributions.

**Test Scenarios**:
1. Inspection: `t1-pr.yml` calls the same `t1-jobs.yml` with a read-only token, and no arm64 job needs a secret or write scope.
2. Selftest: evidence in fork mode accepts a full run with arm64 cells and blocks on a failed one.

**Coverage Requirement**: The live path is unproven before merge. The human accepted this gap (D-032); the merge recommendation states it.

### R-24: Devcontainer
**Severity**: Low. **Likelihood**: High. Nothing in this feature rebuilds the container (D-026).
**Impact**: A wrong pin is noticed only when the human rebuilds later.

**Test Scenarios**:
1. File check: `.devcontainer/devcontainer.json` is valid and pins the Node feature to `"24"` (AC-21).

**Coverage Requirement**: The file check only. The evidence says that no rebuilt container was tested.

### R-25: Wrongly classed fixes
**Severity**: Med. **Likelihood**: Med.
**Impact**: Product changes or weaker tests enter with a CI feature.

**Test Scenarios**:
1. Diff of all test files, `quarantine.json`, nextest settings and retries against the delivery base: no skip, loosening or new entry without a human register row.
2. Diff of shipped files: only the planned Node-floor changes, or a trivial fix (D-023: one shipped file, at most 10 changed lines, all other SPEC conditions) with its register row and both run IDs.
3. Every failure in the dry run and later runs has exactly one class.

**Coverage Requirement**: Checked against the delivery base, not the previous commit.

### R-26: One-time purge
**Severity**: Med. **Likelihood**: Med. Deleted caches cannot be restored, only rebuilt.
**Impact**: `main` and open PRs run cold just before AC-12 is measured, or old entries keep the space.

**Test Scenarios** (1 to 6 are selftests with the extended `gh` stub):
1. Without `apply`: every entry is listed as `keep` or `delete`, and no delete call is made.
2. Kept: `refs/heads/main`, the head branch of an open same-repo PR, `refs/pull/<n>/merge` of an open PR, fork PRs included. Deleted: branches without a PR, closed PRs, tags.
3. An open fork PR whose head branch is `foo` does not protect `refs/heads/foo`.
4. The cache list, open PR list or repository cannot be read, or the default branch is not `T1_MAIN`: exit 2 and no delete call.
5. More than 100 cache entries and more than 100 open PRs: all pages are read. A truncated PR list would delete caches of open PRs.
6. A 404 on delete is not an error; an entry to delete that appears in the second list gives exit 1.
7. Real run (AC-25): the evidence holds the open PRs, the list before, the deleted entries and the list after. The list after has only refs the rule keeps, and none of the deleted entries belongs to `main` or an open PR.
8. The purge comes after commit P and before the dry run, with no T1 or release run in progress on another branch. The listing without `apply` was read first.

**Coverage Requirement**: Selftests green before the first `apply`. The keep and delete sets of the real run are compared by entry ID.

### R-27: PR-close workflow deletes the wrong caches
**Severity**: Med. **Likelihood**: Med. A branch name does not say which repository it is in or which PR it belongs to.
**Impact**: `main` or another PR runs cold after an unrelated PR closes.

**Test Scenarios** (1 to 7 are selftests of `just ci-cache-pr-close`, AC-27; the script must hold without the job's `if`):
1. Fork PR with head branch `main`: only `refs/pull/<n>/merge` is deleted, never `refs/heads/main`.
2. Same-repo PR with head branch `main`: `refs/heads/main` is kept.
3. Another open PR of this repository has the same head branch: the branch ref is kept and the merge ref deleted. A fork PR with the same branch name does not protect it.
4. The PR is open again: nothing is deleted.
5. Refs that only resemble the PR's refs are kept: `refs/pull/12/merge` for PR 1, `feature-x2` for `feature-x`.
6. Head repository missing, as when a fork was deleted: treated as another repository.
7. Open PR list cannot be read: exit 2, no delete call. More than 100 open PRs: all pages are read.
8. Real run on the K4 PR: the two seed entries are gone, and every other entry of the list before is still there.

**Coverage Requirement**: Cases 1 and 3 are named in AC-27 and mandatory. Each case checks the delete calls made, not only the exit code.

### R-28: Write token in the PR-close workflow
**Severity**: High. **Likelihood**: Low.
**Impact**: PR code or a crafted branch name could delete caches or misuse other Actions rights of the token.

**Test Scenarios**:
1. Inspection: the trigger is `pull_request` with `types: [closed]` only. No `pull_request_target`, `workflow_run`, schedule or dispatch.
2. Inspection: `permissions: {}` at workflow level; the job has `actions: write`, `contents: read` and `pull-requests: read`, and no secret.
3. Checkout uses the base branch with `persist-credentials: false`; PR code is never checked out. The log of the real run shows the base commit.
4. Inspection: no `${{` inside `run:`; PR number, head branch and head repository reach the script through `env`.
5. Selftest: branch names with `#`, `&`, a newline and `T1-GATE` text are encoded in the request, escaped in the output, and match only their own ref. A missing or non-numeric PR number is exit 2 without any request.
6. Inspection: the job is skipped for fork PRs. The live fork case is unproven (D-032).
7. Inspection: the T1 workflows keep their read-only permissions, and the new workflow pins its actions to the SHAs already in use.

**Coverage Requirement**: The security reviewer reads the workflow file and `ci-cache.js` together.

### R-29: Caches left behind
**Severity**: Med. **Likelihood**: Med. ARCH 9.6 lists cases that the workflow does not cover.
**Impact**: Space fills up again and T1 returns to cold runs without a red signal.

**Test Scenarios**:
1. Selftest: a PR without caches is exit 0 with `deleted=0`; an entry left after deletion is exit 1; a failed list or delete is exit 2.
2. Real run before merge (AC-26), K4 PR with its base changed to the stand-in main: one seed entry on the branch ref and one on the merge ref are listed, the PR closes unmerged, the run ends in PASS and both are gone. The T1 run started by the seed commit has ended before the first listing.
3. Real run after merge: the close of this feature's PR deletes its caches. This proves the merged case.
4. If GitHub does not start the run in 2, that is recorded and the proof moves to the first PR closed after merge. Until then AC-26 is reported as pending.
5. A base branch without the recipe makes the run red, not green. It is not a required check, and T1 is unaffected.
6. The verdict, `t1-evidence` and the registry do not see the new workflow: 45 cells, no unmapped job.
7. The known leftovers are listed in the evidence: a PR closed with a conflict, a T1 run that saves after the close, branches without a PR, fork model caches.

**Coverage Requirement**: One real unmerged close and one real merged close.

### R-30: Cache records
**Severity**: Low. **Likelihood**: Med. The third record is due after merge, when the delivery session has ended.
**Impact**: Nobody can tell whether D-035 helped, or why a run was cold.

**Test Scenarios**:
1. Selftest: `ci-cache-usage` sums entries and bytes per ref over all pages, makes no delete call, and gives exit 2 if the list cannot be read.
2. The records before and after the purge are in the delivery evidence with date, SHA and open PRs. Entries that differ without having been deleted by the purge are explained.
3. The merge recommendation names who takes the third record: after the merge push's T1 run and `pr-cache-clean` of the feature PR have both finished, as a comment on #1133.

**Coverage Requirement**: AC-28 is reported as pending until the third record exists.

## Behavioral-Outcome Coverage (from the scope behavioral lens)

| Outcome (from scope lens) | Entry point | Required scenario |
|---|---|---|
| Verdict is green only if every arm64 gating suite passed; an arm64-only failure is red | Push a code change to a same-repo branch | Pushes of K1 and K2: verdict red with green x64 counterparts. Push of the delivery HEAD: green with 14 gating arm64 cells on ARM64 runners (R-02, R-07) |
| Same outcome for forks | Open or update a fork PR | **Unproven before merge**, accepted by the human (D-032) and stated in the merge recommendation; R-23 does not discharge it |
| No arm64 job runs; check is green and reads as a scope-skip | Push a docs-only change | K5 docs-only push; read the required check and its summary (R-18) |
| Author sees that arm64 failed, and which suite | Read a red required check | K1 and K2: read the check page and summary as an author would (R-22) |
| Separate arm64 rows; bad gating cell blocks and is named; a failed `latency` does not block, an unfinished one means wait or re-run (D-028) | `just t1-evidence` on HEAD | Run the command on the delivery HEAD (exit 0), on K2 and on K4 after cancelling (exit 1, cell named), and on K4 while queued (exit 1, `T1 still running`). `latency` states by selftest of the command (R-05, R-06) |
| Merge stays blocked with a visible reason; x64 never stands in | Merge without an arm64 runner | K4 queued and cancelled, seen through its draft PR (R-08) |
| Both architectures' reports present and distinguishable | Download reports from a T1 run | `gh run download` of the delivery run (R-14) |
| Full selftest set on Node 24; zero or fewer tests never pass | `just ci-selftest`, `just ci-pr` | Run both commands; compare counts; run the empty-list case (R-16) |
| Node 22 and 24 only, each complete, or `missing` | Push, then `just t1-macos-status` | Run the command on the delivery HEAD (R-20) |
| npm reports the unsupported engine below 22 only | `npm install` of either package | Install the packed tarballs on Node 20, 22 and 24 (R-17) |
| Node >= 22 stated; changelog lists the drop as breaking | Read `README.md`, `docs/client-setup.md`, next changelog | Read both files; commit subject before and after merge (R-21). The changelog itself appears at the next release |
| `node --version` reports v24 | Rebuild the devcontainer | **Not proven in this feature**: the human rebuilds later (D-026). The file check in R-24 does not discharge it |
| The PR's caches are gone; those of `main` and other open PRs are untouched (AC-26, AC-27) | Close a PR, merged or not | Close the K4 PR before merge; this feature's own PR after merge (R-27, R-29) |
| Only caches of `main` and open PRs remain (AC-25) | `just ci-cache-purge`, then `apply` | The real purge, lists compared by ID (R-26) |
| Cache size and entry count are shown (AC-28) | `just ci-cache-usage` | Three real records (R-30) |

The last three rows come from D-035 and are not in the scope lens. The draft PR on K4 is titled as a canary and closed without merging.

## Integration Risks

- **Verdict and evidence see different things.** `needs` holds job ids, evidence holds cells. A dropped Node cell passes the verdict (R-07, scenario 5).
- **`needs` and the jobs API use different words** for an unassigned job: `abandoned` and `cancelled` (#6114). Both paths are tested separately.
- **Runner label, registry `os` and artifact suffix** are three independent statements of the architecture. The runner check compares the first two at run time (R-02).
- **`t1-provision` is shared** by T1, the macOS workflow and `scope`. The `openssl` check, the runner check and the Node default therefore reach jobs outside the arm64 set. In the macOS workflow, `scope` shares its id with a registry job: it must run on x64 and is exempt from the `openssl` check. `macos-status` runs on docs-only changes and is exempt too (D-033).
- **`t1-gates.json` has one name for all attempts** and no attempt field, so during a re-run the previous manifest is still there. The unchanged rule blocks any run in progress before the manifest is read (R-05).
- **`full-proof` comes from a step called `scope`** inside `negative-proof`, not from the `scope` job. A wrong reference gives `null` and the 15-minute limit (R-12, scenario 6).
- **Post-merge readers.** `t1-main-status` judges runs by the registry of the checkout. Until the merge run finishes, older runs read `incomplete`; this is expected (#6225).
- **The PR-close recipe comes from the base branch, the workflow file from the PR.** The two can differ in version (R-29, scenario 5).
- **The K4 PR carries two proofs.** Its T1 results are recorded before the seed workflow is added and the base is changed.

## Edge Cases

- The jobs API lists a job only once its `needs` have finished, so waiting consumers are missing, not queued.
- A skipped matrix job is listed once and unexpanded; `node-*-arm64` must map by id.
- More than 100 jobs or attempts: evidence uses the paginated latest-attempt list.
- `workflow_dispatch` and push runs on the same HEAD: the newest counts, an older one in progress blocks.
- A cancelled `latency` cell in a run that still concluded with success does not block evidence.
- Cache hit value empty, `false`, or a partial restore after a `Cargo.lock` change: never warm.
- A branch named `canary` or `x/canary/y` still saves caches; only the prefix `canary/` is excluded.
- `openssl` present but older or built without `-addext`: `makeCaFixture()` returns `null`, exit 2.
- `ubuntu-latest` may move to a newer image than `ubuntu-22.04-arm`; count comparisons then differ by image, not by architecture.

## Security Risks

| Input | Possible damage | Blast radius | Check |
|---|---|---|---|
| Fork PR code on arm64 runners | Runs arbitrary code | Read-only token, no secrets; same as x64 today | Each arm64 job keeps `persist-credentials: false`; permissions stay `contents: read` |
| Matrix, ref and runner values in expressions | Script injection | The job | No new `${{` inside `run:`; new expressions appear only in `with:`, `if:`, `name:` and `outputs:` |
| Job names, conclusions and artifacts read by evidence | Forged marker lines, wrong pass | Gate 3c | The new manifest fields are printed only as known values (R-12, scenario 5); job names go through the existing escaping |
| Downloaded server artifact | Wrong or replaced binary | arm64 consumers | Same-run artifact and SHA check (R-14). `build-info.json` is not signed |
| Cache contents | Poisoned build cache | Later runs on the same ref | GitHub's ref isolation; clean-up, purge and PR-close delete by listed ID only |
| PR number, head branch and head repository in the PR-close workflow | Injection, or deletion of another ref's caches | Actions caches of the repository, through `actions: write` | R-27, R-28 |
| Base-branch code run with `actions: write` | A changed recipe misuses the token | Actions runs and caches | Only people with write access can change a base branch; review of `.github/**` and `scripts/ci/**` |
| Throwaway CA and keys from `tools-check` | Leftover key files | Runner temp directory | Removed on success. When `makeCaFixture()` returns `null` it does not name its directory, so files may stay until the runner is discarded |
| `GITHUB_JOB`, `T1_GRAPH` | A PR edits the workflow to avoid the runner check | That PR's evidence | CI machinery line and review (R-19) |
| Third-party actions | Supply chain | All jobs | No new action; `setup-python` uses the existing SHA pin |

No path traversal or deserialization surface is added beyond JSON already parsed by the readers.

## Failure Modes

| Failure | Required behavior |
|---|---|
| arm64 runner missing for a gating job | Merge blocked; the check list shows the queued job; evidence exit 1; no fallback |
| arm64 runner missing for `latency` | Verdict green, merge possible; evidence exit 1 until the cell finishes or is re-run |
| arm64 `latency` fails | Verdict green; evidence exit 0 |
| `build-arm64` fails | Its six consumers are skipped; verdict red and lists them under that build; x64 results are complete |
| `-arm64` job on an x64 runner, or a job id the registry does not know | That job is exit 2 (`wrong-arch`, `unknown-job`); verdict red |
| Required tool missing | Exit 2 naming the tool; never a skipped test in a green job. A missing `openssl` does not stop `scope`, `t1-verdict` or `macos-status` |
| Artifact missing or wrong architecture | Consumer red (download error, or `binary-verify` exit 2) |
| `t1-gates.json` not downloadable | Evidence exit 2, never a pass |
| Purge or PR-close cannot read the caches or the open PRs | Exit 2, nothing deleted |
| PR-close run fails or does not start | Not a required check; caches stay until GitHub expires them or someone purges |
| Cache evicted | Run is slower and reads `cold`; no gate result changes |
| Non-trivial product defect on arm64 | arm64 commits stop; own bugfix; the Node commit can proceed |
| Intermittent failure | Treated as a failure; no retry setting and no quarantine |

## Scope Risk Traceability

| Scope Risk | Architecture Risk | Resolution |
|-----------|------------------|------------|
| SR-01 | R-01 | Dry run of all suites, affected suites repeated after fixes, with a stop point |
| SR-02 | R-07, R-08 | Comparison with `success` only; K4 |
| SR-03 | R-04, R-15 | Python set up explicitly; tool list; `openssl` check |
| SR-04 | R-09 | Repeats in the dry run; no quarantine |
| SR-05 | R-16 | Commit A runs on x64 alone |
| SR-06 | R-16, R-18 | Separate commits A and C |
| SR-07 | R-25 | Definition in SPEC, confirmed (D-023) |
| SR-08 | R-21 | Marker on commit A; rebase merge (D-024) |
| SR-09 | R-16, R-24 | Recipe works on Node 18 and 24; rebuild outside this feature (D-026) |
| SR-10 | R-10, R-11, R-26 to R-30 | #6234; purge and PR-close clean-up (D-035, #6233); two time limits (D-030) |
| SR-11 | R-12 | State of each build reported; warm means both (D-029, #6229) |
| SR-12 | R-18 | Agreement per commit; both fixtures recaptured |
| SR-13 | R-02, R-14 | Names by `runner.arch`; `binary-verify`; runner check |
| SR-14 | R-19 | Canaries and freshness rule |
| SR-15 | R-05, R-06 | Accepted (D-028): a queued or cancelled arm64 `latency` cell blocks evidence until it finishes or is re-run; a failed one does not. Verdict and merge are not affected |
| SR-16 | R-03 | Count comparison, including tests skipped on both sides |
| SR-17 | R-07, R-22 | Separate `-arm64` ids |
| SR-18 | R-23 | Same job graph; live path unproven, accepted (D-032) |
| SR-19 | R-22 | `ci-pr` names the architecture it does not cover |
| SR-20 | R-16 | `failglob` and count floor |

## Coverage Summary

| Priority | Risk Count | Required Scenarios |
|----------|-----------|-------------------|
| Critical | 1 | 4 |
| High | 4 | 23 |
| Medium | 19 | 101 |
| Low | 6 | 21 |

## Accepted Gaps

| Gap | Decision |
|---|---|
| Live fork-PR path not shown before merge | D-032 |
| No rebuilt devcontainer tested | D-026 |
| arm64 `latency` without a runner delays evidence | D-028 |

Also visible only after merge: AC-20 on `main`, the third cache record (AC-28), the PR-close workflow on a merged PR, and the 15-minute limit on an ordinary run.

## Open Questions

None. SPEC Q-1 (fork PRs save no Rust cache) is decided by D-036, and Q-2 (AC-26 excludes fork PRs and PRs closed with a merge conflict) by D-037.
