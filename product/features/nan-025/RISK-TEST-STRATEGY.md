# Risk-Based Test Strategy: nan-025

Inputs: SCOPE.md, SCOPE-RISK-ASSESSMENT.md (SR-01..SR-22), DECISIONS.md (D-001..D-034), ARCHITECTURE.md (simplified, D-024), SPECIFICATION.md, and these ADRs:

| ADR | Unimatrix ID |
|---|---|
| ADR-001 | #5982 |
| ADR-002 | #5983 |
| ADR-003 | #6022 |
| ADR-004 | #6013 |
| ADR-005 | #5986 |
| ADR-006 | #6005 |
| ADR-007 | #6023 |
| ADR-008 | #5989 |
| ADR-009 | #5990 |
| ADR-010 | #6015 |
| ADR-011 | #6021 |
| ADR-012 | #6020 |
| ADR-013 | #5994 |
| ADR-014 | #6018 |

Revision 4 conforms this strategy to the simplified architecture (D-024) and to decisions D-022..D-034. It drops scenarios for artifacts that were removed, adds R-32 for the D-023 Gate 3b size gate, and re-rates residual risk. D-034 (amending D-027) approves up to 16 short-lived canary branches, one per scenario, each deleted once its evidence is captured. [CANARY] evidence is therefore sanctioned. FR references follow the renumbered spec.

**Evidence rule (lesson #5915, spec §5).** This feature's tests are mostly CI and self-test fixtures. A scenario marked **[GH-RUN]** is discharged only by a real T1 run whose `headSha` is the cited SHA, read from job logs, `T1-GATE` markers, `t1-gates.json` and step summaries. Reading YAML is not evidence for it. **[CANARY]** means a throwaway same-repo branch pushed from feature HEAD with one deliberate change, cited by run ID and then deleted. A canary run counts as GH-RUN evidence for that canary SHA. **[LOCAL]** means a recipe run on HEAD. **[SELFTEST]** means a `scripts/ci/test/*.test.js` case that executes in `t1 / ci-selftest` on HEAD.

## Risk Register

| Risk ID | Risk Description | Severity | Likelihood | Priority |
|---|---|---|---|---|
| R-01 | Negative proof goes red for the wrong reason. The `infra-smoke FAIL` and `init-temp-home FAIL read-back` markers can come from bad provisioning (no model, no leg-C output) rather than from the injected fault, so the proof reports PASS while detection is broken | High | High | Critical |
| R-02 | Nextest's one-process-per-test model changes behavior compared with `cargo test`: shared-state and static-mutex tests, fixed temp paths, a model load in every process. The result is new reds, flakes or a 1200 s timeout | High | High | Critical |
| R-03 | The MCP shim's argv match misses the harness's real invocation (`unimatrix --project-dir <d> serve --stdio`; daemon tests use `serve --foreground`). Framing, stdin EOF or child cleanup bugs cause hangs, so case (a) passes through or times out | High | Med | High |
| R-04 | `t1-verdict` turns green when it should not: a gating job is missing from `needs`, `skipped` or `cancelled` is treated as success, or `continue-on-error` lands on a gating job | High | Med | High |
| R-05 | `t1-evidence` is wrong. It may miscount runs (re-run attempts, a second run on the same SHA from dispatch or another branch), misread report-only latency `failure` conclusions, or omit cells. The outcome is a false blocker or a false PASS | High | Med | High |
| R-06 | Exit codes get swallowed through `setsid -w timeout`, log redirection, `just` or `pwsh -Command` (where 2 collapses to 1, and a vacuous 0 is possible). The run goes green or misclassifies (#4873, #5189) | High | Med | High |
| R-07 | The matrix translation drifts. A lost cell, `fail-fast` defaulting to true (today both files set `false`), a changed OS label, or a lost Windows exclusion on package-suite | High | Med | High |
| R-08 | The negative-proof path set or scope evaluation gives a false no-op. Possible causes: an incomplete pathspec list (e.g. `real-server.js`, `packages/unimatrix/package.json`, `ort-requirements.txt`, `check-inference-sites.sh`), `:(glob)` semantics, or a wrong base on fork or main pushes | High | Med | High |
| R-09 | Provisioning drifts between `infra-smoke`, `init-temp-home` and `negative-proof`. Python 3.11, `py-deps`, the model cache, ORT and the e2e cert are each provisioned per job. A missing one causes ERROR, or feeds R-01 | Med | High | High |
| R-10 | The Rust cache is keyed by the runner's default `rustc` rather than the 1.89.0 pin, because `rust-cache` runs outside `just`. Three cache classes plus release share 10 GB, so runs go cold and the warm budget (NFR-01) is blown | Med | High | High |
| R-11 | `one-method-guard` false negatives: quoted or variant forms (`pytest -m "smoke"`, `python -m pytest … -m smoke`, double spaces), and files outside its scope (CLAUDE.md, `ndp/`, legacy protocols, `product/**` docs). False positives fire on explanatory text. Either way two CI methods survive, or the gate is noisy | Med | High | High |
| R-12 | The model cache path or key does not match. The workflow cache path and the `just` default for `UNIMATRIX_MODEL_CACHE` (XDG) can disagree. An upstream HF revision can change sha256 so the lock fails. A failed job never saves. Each causes repeated downloads or all-PRs-red | Med | Med | Medium |
| R-13 | Native infra-001 on the GH runner hits hidden environment dependencies: UDS path length under `$GITHUB_WORKSPACE` or tmp, ports, the 3.11 `tomllib` requirement, pytest-json-report summary keys missing when zero | Med | Med | Medium |
| R-14 | init-temp-home fails or passes vacuously. Causes: projectHash canonicalization (realpath of `RUNNER_TEMP`), a real-home assertion that is vacuous when `~/.unimatrix` is absent, leg-C stub or cert provisioning, side effects of the sourced lib under `set -u` | Med | Med | Medium |
| R-15 | The W0 classifier misparses Rust: `cfg(all(test, …))`, interleaved attributes, `#[path]` relative to a non-`mod.rs` parent, `mod` declared in a macro. A nondeterministic baseline or an unresolvable merge-base (shallow checkout) gives exit 2, red T1 | Med | Med | Medium |
| R-16 | cargo-deny's advisory-DB fetch flakes or diagnostics are misclassified. Exit 2 turns a PR red for a reason unrelated to its change, or a finding is folded into ERROR or PASS | Med | Med | Medium |
| R-17 | The toolchain pin leaks or fails to apply. Steps outside `just` (install-action cargo installs, rust-cache) use stable. `toolchain-guard` compares major.minor only. A local rustup without 1.89.0 behaves unpredictably | Med | Med | Medium |
| R-18 | Trigger-set side effects. The same-repo PR shows a skipped `t1` check. Merge skew goes untested. A rebase-merge runs twice on `main`. A tag push could trigger T1. Cancel-in-progress can leave no completed run on HEAD | Med | Med | Medium |
| R-19 | The Gate 3c protocol and validator edits break future gates: a bugfix flow with no push before 3c, `gh` unauthenticated, a local Linux-only `ci-pr` misread as covering every cell | Med | Med | Medium |
| R-20 | Quarantine identifiers are brittle. Nextest `binary_id` naming for integration tests, lib vs bin, and renames make exact-match validation red on unrelated refactors. Doctests cannot be quarantined | Med | Med | Medium |
| R-21 | The `ci-pr` aggregate stops at the first failing dependency, has an undefined exit precedence when FAIL and ERROR both occur, or omits the NOT RUN LOCALLY list | Med | Low | Low |
| R-22 | The `real-server.js` change to resolve `UNIMATRIX_BINARY` first alters package or hook-client tests for developers who already export `UNIMATRIX_BINARY` (e.g. a debug build) | Low | Med | Low |
| R-23 | `binary-verify` accepts a dirty tree locally, so local green can come from uncommitted code. On fork PRs, `build-info.sha` is the merge SHA, not `headSha` | Low | Med | Low |
| R-24 | Shell and log injection. `T1_NEEDS='${{ toJSON(needs) }}'` interpolated into `run:` breaks on quotes. Changed-path logging echoes filenames that can contain `::` workflow commands | Low | Med | Low |
| R-25 | Lint and fmt remediation (the `cap_ceiling.rs` attribute and test-only edits) changes behavior, or the W0 baseline is generated before remediation | Low | Low | Low |
| R-26 | The `t1-provision` composite action is a single point of failure for every job. Possible faults: `if: inputs.x` is truthy on the string `"false"`; a composite `run:` step has no `shell:` (Windows); the local action is used before checkout; `GITHUB_ENV` writes from `just ci-env` under pwsh. A wrong input silently over- or under-provisions every cell | High | Med | High |
| R-27 | Registry drift after merge. D-024 removed the inventory floor and the YAML parser. The only automated workflow↔registry check is the `t1-verdict` `needs` equality, so after merge a cell or gating status removed from *both* `t1-jobs.yml` and the registry passes T1 and `t1-evidence`. Accepted residual: AC-02/AC-03 are closed once at Gate 3c by comparing the `t1-evidence` cell listing with SCOPE rows 1–10 | High | Med | Medium (accepted) |
| R-28 | `nextest.toml` `serial` overrides drift. D-032 restored validation: each filter must match ≥ 1 test, otherwise exit 2. The residual is that an override can serialize away a real concurrency bug. A slow-timeout kill (300 s) on a cold model load is FAIL, not ERROR | Med | Med | Medium |
| R-29 | `t1-evidence.js` maps GitHub job names (`t1 / node-hook-client (ubuntu-latest, 18)`) to registry cells. The mapping depends on matrix key order, the reusable-workflow prefix and the `gh` JSON fields (`attempt`). A newer failing dispatch on the same SHA blocks behind an older green push | Med | Med | Medium |
| R-30 | ~~Allow marker escape hatch~~. **Eliminated**: D-024 removed allow markers, so matching prose is reworded instead | — | — | — |
| R-32 | The D-023/D-028 Gate 3b `size-ratchet-gate` misjudges created or grown files. A move that git's `-M` (50% similarity) does not detect as a rename counts as a created file. If that file is over its limit, Gate 3b FAILs until an issue-linked `approved_raises` is added (intended friction, D-028). A `git fetch` failure where the validator runs blocks Gate 3b with exit 2. The `approved_raises` issue number is format-checked only | Med | Low | Low |
| R-31 | The proof's positive controls roughly double the `negative-proof` job's time (critical path on machinery PRs). The shim's corrupted `result` can surface as fixture-setup *errors* (populated fixtures call `tools/call`) instead of test failures. If it does, `failed = 0` and case (a) is ERROR | Med | Med | Medium |

## Disposition against simplified design (revision 4)

Status: **Mitigated** = the mechanism is closed in design and the listed scenarios verify it. **Accepted** = the residual is knowingly carried, with where it is closed. **Eliminated** = the artifact was removed.

| Risk | Design response | Status | Residual | Still required |
|---|---|---|---|---|
| R-01 | ADR-011 #6021: same-job positive control per case, shim log count ≥ 1, `failed + error ≥ 1`, marker assertions | Mitigated | High until GH-RUN | R-01 scenarios 1–2 [GH-RUN], canaries 3–4, D-030 canaries 15/16 (scenario 5) |
| R-02 | ADR-007 #6023: `ci` profile, `serial` group, slow-timeout, Wave 1 3× delta triage | Mitigated pending Wave 1 | High | R-02 scenarios 1–3 |
| R-03 | ADR-011 #6021: exact argv contract. No shim selftest; every proof run validates the shim (`binary-verify` `version` passthrough, control PASS, count ≥ 1) | Mitigated | Low | R-03 scenario 3 [GH-RUN]. A broken shim gives proof ERROR, never PASS |
| R-04 | ADR-010 #6015: `t1-verdict` checks `needs` equality against the registry (exit 2), success-only | Mitigated | Low | R-04 scenarios 2–3 |
| R-05 | ADR-014 #6018: newest completed run, latest attempt, registry classification, name template, `t1-evidence` selection selftest | Mitigated | Low | R-05 scenarios 1–2 and 5 |
| R-06 | D-024: probe dropped. Covered by UO-01 canary (iii), whose macOS and Windows `node-hook-client` cells must go red | Mitigated by canary | Low | UO-01 (iii) must cite the macOS and Windows cell conclusions; Linux alone does not discharge R-06 |
| R-07 | ADR-010 #6015: registry cells plus `fail-fast: false`. Cell set proven once at Gate 3c by comparing the `t1-evidence` listing with SCOPE rows 1–10 | Accepted (see R-27) | Medium | R-07 scenarios 1 and 3 |
| R-08 | ADR-011 #6021: broad globs (`.github/**`, `justfile`, `scripts/ci/**`, `product/test/infra-001/**`, `packages/unimatrix/{lib,bin,test/helpers}/**`, `package.json`). No self-audit | Mitigated | Low | R-08 scenarios 1, 3, 4, 5 (D-030 canaries 15/16 scope logs). Broad globs run the proof more often, which feeds R-31 runtime |
| R-09 | The positive control catches under-provisioning, and recipes exit 2 on a missing prerequisite | Mitigated | Low | Covered by R-01 and R-26 |
| R-10 | ADR-006 #6005: `ci-env` exports the pin before rust-cache | Mitigated | Medium | R-10 scenarios 1–2 [GH-RUN]. D-026: the budget is warm-run only |
| R-11 | ADR-014 #6018: strict guard, no allow marker, `uni` scope plus the CLAUDE.md line (D-022). `ndp/*` and legacy protocols excluded, with a follow-up issue | Mitigated | Medium | R-11 scenarios 1–2. Scenario 3 becomes the D-022 follow-up issue reference |
| R-12 | `ci-env` is the single source for cache path and key | Accepted | Medium | An upstream HF change is fail-closed red until `model.lock` is updated. R-12 scenario 1 |
| R-13 | `failed + error ≥ 1` with `collected > 0` is FAIL; a session abort is ERROR | Mitigated | Medium | R-13 scenario 2 |
| R-18 | ADR-003 #6022 plus D-025: the required-check handoff makes only `t1 / t1-verdict` required and turns on "require branches up to date" | Mitigated (future handoff) | Medium | R-18 scenarios 1–2. The handoff text exists (R-18 scenario 4) |
| R-24 | Lint selftest dropped. A one-time `${{` grep at Gate 3c. `T1_NEEDS` via `env:`. Logged paths neutralized | Accepted | Low | The Gate 3c grep has 0 hits. Regressions after merge are unchecked until a later tier |
| R-26 | ADR-004 #6013: string `if`, `shell: bash`, `ci-env` Linux-only, recipes exit 2 on a missing prerequisite. No static input check | Mitigated | Low | R-26 scenarios 2 and 4 |
| R-27 | D-024: floor and parser removed. AC-02/AC-03 proven once at Gate 3c by comparing the `t1-evidence` cell listing with SCOPE rows 1–10 | Accepted | Medium | R-27 scenario 1 (one-time Gate 3c comparison). After merge, a cell removed from both workflow and registry is caught only by review |
| R-28 | ADR-007 #6023, D-032: every `serial`-group filter must match ≥ 1 test via `cargo nextest list -E` (exit 2 otherwise). `# shared:` comment reviewed at Gate 3b | Mitigated | Low | R-28 scenarios 1–3 |
| R-29 | ADR-004 #6013, ADR-014 #6018: explicit name template, `t1-evidence` selection selftest | Mitigated | Low | R-29 scenarios 2–3 |
| R-30 | D-024: no allow marker | Eliminated | — | — |
| R-31 | ADR-011 #6021: `failed + error` counts as detection | Mitigated | Medium | R-31 scenario 1. Broad globs (R-08) make the doubled-runtime job more frequent |
| R-32 | ADR-012 #6020, ARCH §3.9, D-028: a `-M` rename is the same file. Any other created or grown file over its limit FAILs unless `approved_raises` links an issue. `git fetch` plus merge-base, with a failure exiting 2 | Mitigated | Low | R-32 scenarios 1–4. The issue-existence check is accepted as format-only |

R-14..R-17, R-19..R-23 and R-25 are unchanged.

## Risk-to-Scenario Mapping

### R-01: Negative proof red for the wrong reason
**Severity**: High. **Likelihood**: High (R-09 makes the negative-proof job's provisioning differ from the gate jobs). **Impact**: AC-13 and AC-14 report detection proven when it is not, and D-004's guarantee is void.

**Test Scenarios**:
1. [GH-RUN] Inside the `negative-proof` job, a **positive control** runs before each injection: unshimmed `just infra-smoke` must give PASS, and unbroken `init-temp-home-verify` must give PASS. If a control is not PASS, the proof is ERROR (exit 2).
2. [GH-RUN] Case (a) asserts *cause*, not just the gate name. The shim writes a corruption counter (count of `tools/call` responses rewritten), and the proof requires counter > 0 and `failed ≥ 1` in `smoke-report.json`.
3. [CANARY] Remove the model cache step from the `negative-proof` job only. The proof must be ERROR (control fails), not PASS.
4. [CANARY] Make leg C produce no `remote.json`. Case b1 must be ERROR via its control, never PASS on `FAIL read-back`.

5. [CANARY] D-030 canaries 15 and 16 (real-source #1060 install-layout regression; real MCP tool response broken in Rust source) turn `init-temp-home` and `infra-smoke` red with the same markers the proof asserts. This shows that the proof's assertions match how a real break shows up.

**Coverage Requirement**: every injection case is bracketed by a same-job positive control and asserts a fault-specific signal. Scenarios 1 and 2 are mandatory; 3 and 4 run once before Gate 3c. Scenario 5 is required (D-030).

### R-02: Nextest semantics change
**Severity**: High. **Likelihood**: High. **Impact**: `t1 / rust-test` is red on `main`-equivalent code, the quarantine balloons, or the job times out, blocking AC-20.

**Test Scenarios**:
1. [LOCAL] Wave 1 runs `just rust-test` 3× on HEAD with a cold and a warm model cache. It reports wall-clock time, newly failing tests compared with `cargo test --workspace`, and per-test model-load time.
2. [GH-RUN] `t1 / rust-test` is green with JUnit XML present and wall time recorded in the testing report.
3. [LOCAL] Every quarantine entry added during delivery links an issue whose body states "nextest-only failure" or "pre-existing flake". No entry may exist only to make nextest green without that triage.

**Coverage Requirement**: the per-process behavior delta is measured and triaged before Wave 2 closes. Any timeout is ERROR (exit 2), not FAIL.

### R-03: MCP shim misses or hangs
**Severity**: High. **Likelihood**: Med. The harness runs `[bin, "--project-dir", d, "serve", "--stdio"]` (client.py:110), and the `daemon_server` tests run `serve --foreground` (conftest.py:345). **Impact**: the proof is FAIL, or slow ERROR.

**Test Scenarios** (shim selftest removed by D-024; validated end to end per run):
1. [GH-RUN] The feature run's case (a) log shows `binary-verify` PASS on the staged shim, control PASS, shim log count ≥ 1, and `failed + error ≥ 1`.
2. [GH-RUN] Case (a) wall time is under 10 min. No orphan `unimatrix` process is left (the job ends without a cleanup kill).

**Coverage Requirement**: scenario 1 on HEAD. Any shim defect must surface as proof ERROR.

### R-04: `t1-verdict` false green
**Severity**: High. **Likelihood**: Med. **Impact**: the future required check passes with a gate red.

**Test Scenarios**:
1. ~~Workflow-parse selftest~~: dropped (D-024). The verdict's `needs` equality against the registry replaces it.
2. [SELFTEST] Verdict truth table:
   - `success` is the only pass.
   - `failure`, `cancelled` and `skipped` give exit 1.
   - A `needs` key set that differs from the registry's non-report-only ids gives exit 2.
3. [CANARY] Break `build`. Consumers are skipped, and `t1-verdict` is red naming `build`.

**Coverage Requirement**: scenarios 2–3.

### R-05: `t1-evidence` wrong
**Severity**: High. **Likelihood**: Med. **Impact**: Gate 3c is blocked on a valid run, or passes on an invalid one (#5915 recurrence).

**Test Scenarios**:
1. [LOCAL] `just t1-evidence` on HEAD after its T1 run completes. It prints the run ID, `headSha` equal to HEAD, and 40+ job and cell conclusions, including the macOS and Windows cells.
2. [LOCAL] On an unpushed local commit: non-zero exit, with "no run on HEAD" as a blocker.
3. [LOCAL] After "re-run failed jobs" turns a run green: it accepts the latest attempt. The run is not counted twice.
4. [LOCAL] On a SHA with two runs (push to two branches): defined behavior, documented. It accepts the newest completed run, or blocks with a named reason, but never a silent pick.
5. [SELFTEST] Classifying fixture JSON: a report-only `latency` job with conclusion `failure` does not block. A gating cell with `cancelled` blocks.

**Coverage Requirement**: scenarios 1, 2 and 5 are mandatory. Scenarios 3 and 4 are mandatory if the implementation counts runs.

### R-06: Exit code swallowed
**Severity**: High. **Likelihood**: Med. **Impact**: false green.

**Test Scenarios** (cross-OS probe dropped, D-024):
1. [SELFTEST] `rust-test.sh` with a stub nextest exiting 100 or 101, and with `timeout` firing (124), classifies as FAIL or ERROR, never 0.
2. [CANARY] UO-01 (iii): a failing hook-client assert gives `t1 / node-hook-client` red in **all 12 cells**. The citation lists the macOS and Windows cell conclusions explicitly.

**Coverage Requirement**: scenario 2 is mandatory and is the only cross-OS proof.

### R-07: Matrix drift
**Severity**: High. **Likelihood**: Med.

**Test Scenarios**:
1. [GH-RUN] At Gate 3c, the `t1-evidence` cell listing for HEAD is compared with SCOPE inventory rows 1–10: hook-client 12, package 8 with no Windows, wiring-e2e 6, latency 3 report-only, single-cell OS labels verbatim.
2. ~~Workflow-parse selftest~~: dropped (D-024).
3. [CANARY] UO-01 (iii): one failing cell does not cancel its siblings. All 12 report a conclusion, which proves `fail-fast: false`.

**Coverage Requirement**: scenarios 1 and 3. This is a one-time proof; see R-27.

### R-08: Negative-proof false no-op
**Severity**: High. **Likelihood**: Med. **Impact**: a machinery change merges unproven.

**Test Scenarios**:
1. [SELFTEST] Scope evaluator on a fixture repo:
   - unrelated change → no-op;
   - machinery change → run;
   - rename → run;
   - no base, zero SHA or unreadable path file → run.
2. ~~Path-set self-audit~~: dropped (D-024). Broad globs replace it.
3. [GH-RUN] The feature run logs `run=true`, the base and the matched paths.
4. [CANARY] Change only `scripts/ci/infra-smoke.sh` so it always exits 0. The negative proof is red (detection broken) and `t1-verdict` is red.

5. [CANARY] D-030 canaries 15 and 16 change real install code (`packages/unimatrix/lib/**`) and Rust source. Canary 15's diff matches the proof globs, so it must log `run=true`. Canary 16 touches only `crates/**`, which is outside the proof globs, so it logs `run=false` (no-op) while `infra-smoke` itself goes red. That is the intended split: the proof guards the machinery, and the gates guard behavior. Each run's scope log is cited.

**Coverage Requirement**: scenarios 1, 3, 4, 5.

### R-09: Per-job provisioning drift
**Severity**: Med. **Likelihood**: High. **Impact**: ERROR reds, or feeds R-01.

**Test Scenarios**: Covered by the R-01 positive control and R-26 scenario 4. The static superset check was dropped (D-024).

**Coverage Requirement**: as for R-01 and R-26.

### R-10: Rust cache keyed off the pin / budget
**Severity**: Med. **Likelihood**: High. **Impact**: NFR-01 overrun and a slow PR loop.

**Test Scenarios**:
1. [GH-RUN] Wave 1 reports cold and warm times for `build`, `rust-test` and `rust-clippy`, and the total T1 wall time, with run IDs (FR-31, AC-16).
2. [GH-RUN] A second push to an unchanged SHA tree (empty commit) shows a rust-cache hit in all three classes, and a warm total of 15 min or less.
3. [REPO] The cache key inputs include the pinned toolchain (job-level `RUSTUP_TOOLCHAIN` env or a rust-cache `key:` input carrying `rust_pin`).

**Coverage Requirement**: warm budget evidence on HEAD. Any overrun triggers FR-32 and is recorded.

### R-11: `one-method-guard` false negatives and positives
**Severity**: Med. **Likelihood**: High. **Impact**: AC-23 and UO-14 unmet while the gate is green.

**Test Scenarios**:
1. [SELFTEST] Mutation table. Each of these variants must hit:
   - `cargo test --workspace`
   - `cargo  test --workspace`
   - `cargo test --lib`
   - `cargo clippy --workspace`
   - `pytest -m smoke`
   - `pytest -m "smoke"`
   - `python3 -m pytest suites/ -m smoke`
   - `PYTEST_ARGS="-m smoke"`
   - `cargo audit`
2. [SELFTEST] Allowed forms do not hit: `cargo test -p unimatrix-store`, `just rust-test`, and files under `justfile` and `scripts/ci/`. There is no allow marker. Matching prose is reworded.
3. [REPO] The D-022 follow-up issue for the `ndp/*` and legacy protocol keep-or-archive decision is filed and cited in the testing report. CLAUDE.md states the single method.

**Coverage Requirement**: scenarios 1–3.

### R-12: Model cache mismatch
**Severity**: Med. **Likelihood**: Med. **Impact**: AC-09 fails silently (a warning on every run), or every PR goes red on an upstream change.

**Test Scenarios**:
1. [GH-RUN] Run 1 shows `::warning::model cache miss`, download, and verify PASS. A later run shows a cache hit on `t1-model-v1-<hash>` and no `model-download` invocation in `infra-smoke` or `rust-test`.
2. [SELFTEST] Or [REPO]: the actions/cache `path` and the resolved `UNIMATRIX_MODEL_CACHE` come from one source (a recipe writes it to `$GITHUB_ENV` before the cache step).
3. [LOCAL] Corrupt one cached file: `model-ensure` re-downloads and verifies. A tampered lock gives exit 2.

**Coverage Requirement**: hit and miss both evidenced on real runs.

### R-13: Native infra-001 environment gaps
**Severity**: Med. **Likelihood**: Med. **Impact**: session ERROR, red T1 on every PR.

**Test Scenarios**:
1. [GH-RUN] `t1 / infra-smoke` is PASS with no docker, `binary-verify` PASS, the GH#685 preflight passing, and `smoke-timing.json` present.
2. [SELFTEST] Classifier, per ARCH §3.6 round 2:
   - exit 0 with the `failed` key absent → PASS
   - `error`-only with `collected > 0` → FAIL
   - `collected: 0` → ERROR
   - pytest 1 with no failed or error (session abort) → ERROR
   - exit 5 → ERROR
3. [LOCAL] Forced preflight abort (version mismatch binary) gives ERROR (exit 2), not FAIL.

**Coverage Requirement**: classification fixtures plus one real green run.

### R-14: init-temp-home correctness
**Severity**: Med. **Likelihood**: Med. **Impact**: a false red, or a false green on read-back and home isolation (#1054).

**Test Scenarios**:
1. [GH-RUN] Legs L and C are logged. The four check IDs (`read-back`, `install-layout`, `cred-mode`, `installed-version`) are each PASS.
2. [LOCAL] With a pre-existing real `~/.unimatrix`, the listing and mtime are unchanged. With no real `~/.unimatrix`, the assertion reports "absent before, absent after" rather than skipping.
3. [LOCAL] Run under a symlinked `TMPDIR`: the hash still matches (canonicalized on both sides).

**Coverage Requirement**: the isolation assertion is non-vacuous in both home states.

### R-15: W0 classifier and baseline
**Severity**: Med. **Likelihood**: Med. **Impact**: warning noise, a poisoned baseline, or a red T1 from exit 2.

**Test Scenarios**:
1. [SELFTEST] Classifier fixtures: `#[cfg(all(test, feature = "x"))] mod m;`, attribute between `cfg` and `mod`, `#[path = "..."]` from both `foo.rs` and `foo/mod.rs` parents, `tests_*` out-of-line module, `mod` inside `macro_rules!` (prod, documented).
2. [REPO] `--write-baseline` run twice gives byte-identical output, which also matches the committed baseline (AC-11).
3. [SELFTEST] Shallow clone gives exit 2 with reason. [GH-RUN] `t1 / size-ratchet` checks out with `fetch-depth: 0` and is green with warnings.

**Coverage Requirement**: AC-11 fixtures plus the classifier edge table.

### R-16: cargo-deny classification and network
**Severity**: Med. **Likelihood**: Med. **Impact**: unrelated reds, or silent loss of findings.

**Test Scenarios**:
1. [SELFTEST] Classifier fixtures: diagnostics with exit 1 give WARN (warn mode) or FAIL (deny mode). No diagnostics with non-zero exit gives ERROR. A DB fetch failure message gives ERROR. A config parse error gives ERROR.
2. [GH-RUN] Three `T1-GATE deny-<check>` markers, and the job is green.

**Coverage Requirement**: classification by execution. A DB fetch flake is accepted as fail-closed red; any retry is recorded.

### R-17: Toolchain pin leak or miss
**Severity**: Med. **Likelihood**: Med. **Impact**: local and CI divergence (SR-16), or a silent release toolchain change (SR-01).

**Test Scenarios**:
1. [LOCAL] With a default of 1.97.1, `just rust-clippy` reports `rustc 1.89.0` (AC-06).
2. [LOCAL] `toolchain-guard` negative cases: a temp `rust-toolchain.toml` and a mutated pin each give non-zero exit.
3. [GH-RUN] `rust-fmt`, `rust-clippy` and `build` logs show 1.89.0. `toolchain-guard` is green.

**Coverage Requirement**: AC-06 local plus GH-RUN.

### R-18: Trigger-set side effects
**Severity**: Med. **Likelihood**: Med. **Impact**: duplicate or missing runs on HEAD, tag-triggered T1, or untested merge skew.

**Test Scenarios**:
1. [GH-RUN] A branch push with no PR gives one `t1.yml` run on HEAD. After the PR opens, there is one gate-bearing run plus a skipped `t1-pr.yml` `t1` job.
2. [CANARY] A non-`v*` tag push creates no T1 run. Delete the tag afterwards.
3. [GH-RUN] Two quick pushes: the first run is cancelled and `t1-evidence` cites the second.
4. [REPO] The required-check handoff (D-025) names only `t1 / t1-verdict` and "require branches up to date before merging". Merge skew is closed only once that handoff is applied.

**Coverage Requirement**: scenarios 1, 2, 4.

### R-19: Gate 3c edits break future gates
**Severity**: Med. **Likelihood**: Med. **Impact**: every later delivery or bugfix is blocked or under-checked.

**Test Scenarios**:
1. [LOCAL] This feature's own Gate 3c runs the *edited* protocol text verbatim: `just ci-pr` plus `just t1-evidence`, cited in the gate report (bootstrap, AC-20).
2. [REPO] The bugfix protocol includes "push branch, then wait for T1" before its Gate 3c. The validator text states that `gh` auth is a precondition and that its absence is a blocker, not a skip.

**Coverage Requirement**: the bootstrap gate is the live test.

### R-20: Quarantine identifier brittleness
**Severity**: Med. **Likelihood**: Med. **Impact**: unrelated renames turn T1 red. nan-029 inherits an unstable format.

**Test Scenarios**:
1. [SELFTEST] Validation exit 2 cases: no issue, `issue: 0`, empty reason, zero match, multi match (AC-07).
2. [LOCAL] One real entry each for a lib unit test and an integration test (`tests/*.rs` binary_id) validates and is excluded (JUnit shows it absent).
3. [REPO] The schema doc states that doctests are not quarantinable and that a rename requires updating the entry.

**Coverage Requirement**: AC-07 table plus both binary_id shapes.

### R-21: `ci-pr` aggregate behavior
**Severity**: Med. **Likelihood**: Low.

**Test Scenarios**: [LOCAL] With `rust-fmt` forced red, all later gates still run. FAIL plus ERROR together give a documented precedence (ERROR, 2). The NOT RUN LOCALLY list is printed.

**Coverage Requirement**: one local forced-failure run recorded.

### R-22: `real-server.js` resolution change
**Severity**: Low. **Likelihood**: Med.

**Test Scenarios**: [LOCAL] `UNIMATRIX_BINARY` set to a missing path gives a hard fail with a message. Unset keeps the old fallbacks. [GH-RUN] package and hook-client cells green.

**Coverage Requirement**: both branches executed.

### R-23: Dirty-tree and fork SHA identity
**Severity**: Low. **Likelihood**: Med.

**Test Scenarios**: [LOCAL] A dirty tree gives a `binary-verify` warning, and `ci-pr`'s table flags DIRTY. [SELFTEST] or post-merge fork run: `build-info.sha` equals checkout HEAD (merge SHA), and `binary-verify` passes.

**Coverage Requirement**: the dirty flag is visible in `ci-pr` output.

### R-24: Interpolation and log injection
**Severity**: Low. **Likelihood**: Med.

**Test Scenarios**:
1. [REPO] Gate 3c grep: no `${{` inside any `run:` body in `t1*.yml` or `t1-provision/action.yml`. `T1_NEEDS` is passed via `env:`.
2. [SELFTEST] Scope evaluator: a logged path starting with `::` is printed inert.

**Coverage Requirement**: both. This is a one-time check (accepted, D-024).

### R-25: Lint remediation
**Severity**: Low. **Likelihood**: Low.

**Test Scenarios**: [REPO] The `cap_ceiling.rs` diff is attribute-only. [GH-RUN] `rust-test` and `infra-smoke` are green on the remediated build. [REPO] The baseline commit follows the remediation commit.

**Coverage Requirement**: diff review plus green gates.

### R-26: `t1-provision` composite action faults
**Severity**: High. **Likelihood**: Med. **Impact**: every job is mis-provisioned at once.

**Test Scenarios** (static action parse dropped, D-024):
1. [REPO] Gate 3b review: every `if:` compares `== 'true'`, every `run:` declares `shell: bash`, and checkout is step 1.
2. [GH-RUN] Linux jobs log `tools-check` showing `RUSTUP_TOOLCHAIN=1.89.0` and the model-cache path. Windows and macOS Node cells execute no `ci-env` or rustup step.
3. [SELFTEST] Prerequisite guards: run each binary, model or ORT consumer recipe with its prerequisite missing. It exits 2 with `T1-GATE <gate> ERROR`, never 0.
4. [CANARY] Drop `model` from the `infra-smoke` provisioning. `infra-smoke` is ERROR, not PASS.

**Coverage Requirement**: scenarios 2–4.

### R-27: Registry drift after merge
**Severity**: High. **Likelihood**: Med. **Impact**: after merge, a cell or gating status removed from both `t1-jobs.yml` and the registry passes T1 and `t1-evidence`.

**Test Scenarios** (floor and parser removed, D-024):
1. [LOCAL] Gate 3c, once: the `t1-evidence` cell listing for HEAD is compared line by line with SCOPE inventory rows 1–10 (same as R-07 scenario 1) and recorded in the gate report.

**Coverage Requirement**: scenario 1. The residual after merge is accepted and noted in the nan-027 handoff.

### R-28: `nextest.toml` override drift
**Severity**: Med. **Likelihood**: Med.

**Test Scenarios** (validator restored, D-032):
1. [SELFTEST] Or within `rust-test`: each `[[profile.ci.overrides]]` filter in the `serial` group is evaluated with `cargo nextest list --profile ci -E '<filter>'`. A filter matching 0 tests exits 2 with `T1-GATE rust-test ERROR`, before any test runs. The same check runs locally and in CI. Fixture: rename a serial-grouped test, and the result is exit 2.
2. [REPO] Each `serial` override has a `# shared:` comment, reviewed at Gate 3b.
3. [LOCAL] A cold-model `rust-test` run has no slow-timeout kills, or the fix is recorded.

**Coverage Requirement**: scenarios 1–3.

### R-29: `t1-evidence` job-name mapping
**Severity**: Med. **Likelihood**: Med.

**Test Scenarios**:
1. [SELFTEST] Recommended: a jobs fixture captured from a real T1 run, with the run ID recorded. Every registry cell maps to exactly one job.
2. [SELFTEST] Selection fixtures:
   - a newer failed run and an older green run on the same SHA → blocker;
   - a re-run → counted once;
   - an `in_progress` run → blocker;
   - a missing cell → blocker;
   - an unmapped `t1 / ` job → blocker.
3. [LOCAL] `just t1-evidence` on HEAD lists 40+ cells, including macOS and Windows.

**Coverage Requirement**: scenarios 2–3.

### R-30: Allow marker escape hatch (eliminated)
D-024 removed allow markers, so there are no scenarios. Its residual, a false positive on explanatory prose, is handled by rewording under R-11.

### R-31: Proof runtime and error-vs-failure classification
**Severity**: Med. **Likelihood**: Med.

**Test Scenarios**:
1. [GH-RUN] The `negative-proof` job wall time is recorded in the testing report. The total T1 warm wall time on the feature run (which is a machinery PR) is ≤ 15 min, or the FR-32 split is applied.
2. [GH-RUN] Case (a)'s `smoke-report.json` shows `failed ≥ 1` among stdio-fixture tests. If corruption only produces `error`, the infra-smoke classification or the shim's choice of corrupted calls is revised before Gate 3c. Accepting ERROR as proof is not allowed.

**Coverage Requirement**: both scenarios.

### R-32: Gate 3b `size-ratchet-gate` misjudges created or grown files (D-023, D-028)
**Severity**: Med. **Likelihood**: Low (ADR-012 #6020). **Impact**: a false FAIL blocks a gate, or real growth passes. It runs only on the validator path, so a defect surfaces at Gate 3b, not in T1.

**Precondition (Gate 3b)**: the validator's environment needs network access to `origin` and working git auth for `git fetch origin main`. Without them the gate exits 2, which is a Gate 3b blocker and must not be recorded as a skip or a PASS. Delivery confirms this before Gate 3b (e.g. a `git fetch` dry run in Stage 3b setup).

**Test Scenarios**:
1. [SELFTEST] `--feature-gate` fixture repo:
   - Pure `git mv` of a baselined over-limit file (detected as `R`): exit 0. Moving its baseline entry to the new path is not a raise.
   - Split leaving a created file over its limit, with no `approved_raises`: exit 1.
   - The same split with an issue-linked `approved_raises`: exit 0.
   - Baselined file grown by one line, no `approved_raises`: exit 1.
   - New file under its limit: exit 0.
   - No merge-base: exit 2.
2. [SELFTEST] The T1 warn-mode ratchet treats a `-M` rename identically: no "raised" WARN for a pure move.
3. [LOCAL] Freshness:
   - The recipe prints the fetched base SHA and its date.
   - With fetch forced to fail (unreachable remote), it exits 2 and never passes against a stale `origin/main`.
4. [CANARY] The UO-02 module-move canary SHA (a pure `git mv`): `just size-ratchet-gate` exits 0.

**Coverage Requirement**: scenarios 1–4. Accepted residual: the `approved_raises` issue number is checked for format only (D-031: no secrets or API calls in T1). An undetected rename (under 50% similarity) that is over its limit needs an `approved_raises` entry, by design (D-028).

## Behavioral-Outcome Coverage (from the scope behavioral lens)

Each row drives the user's real entry point: a branch push or PR (T1 on GitHub), `just` locally, or the Gate 3c agent. A selftest alone never discharges a row, except where noted as a bounded pre-merge exception.

| Outcome | Entry point | Required scenario |
|---|---|---|
| UO-01 Break turns T1 red, gate named | Push to a same-repo branch | [CANARY] ×4, each from feature HEAD: (i) fmt violation, (ii) a failing non-quarantined unit test, (iii) a failing hook-client assert, which must turn all 12 `node-hook-client` cells red, with the macOS and Windows conclusions cited (this discharges R-06), (iv) a clippy violation. Each gives `t1 / <gate>` red and `t1-verdict` red listing that gate. MCP and layout breaks are covered by the `t1 / negative-proof` cases on the feature run, and by the D-030 real-source canaries: canary 15 reintroduces the #1060 install-layout regression in real install code, giving `t1 / init-temp-home` red with `FAIL read-back` or `install-layout`; canary 16 breaks a real MCP tool response in Rust source, giving `t1 / infra-smoke` red with `FAIL`. Both also turn `t1-verdict` red. Reported as advisory (not required), and PL-SHIP is not claimed (OQ-06) |
| UO-02 Behavior-safe change stays green | Push, then Gate 3b | [CANARY] Move one Rust module (`git mv` plus path fix, no logic change). T1 is green, with size-ratchet WARN allowed, and `just size-ratchet-gate` on that SHA exits 0 (R-32) |
| UO-03 Local parity | `just ci-pr` | [LOCAL] On a clean HEAD with a 1.97.1 default, `ci-pr` per-gate results equal `t1-gates.json` of the T1 run on that SHA for every Linux gate, and `rustc 1.89.0` is reported. Stale `target/release` from another SHA plus unset `UNIMATRIX_BINARY` gives the consumers exit 2 |
| UO-04 Pre-PR run on HEAD | Branch push with no PR | [GH-RUN] Before the PR opens, a `t1.yml` run on HEAD includes all macOS and Windows cells. Dispatch is post-merge only (FR-11), and is recorded at retro |
| UO-05 Gate 3c cites run on HEAD | Validator or tester agent | [LOCAL] The Gate 3c report contains `just ci-pr` output plus `just t1-evidence` output (run ID, SHA equal to HEAD, all cells). Negative: `t1-evidence` on an unpushed commit exits non-zero, and the gate treats that as a blocker |
| UO-06 Machinery change runs proof; red if detection broken | Push touching machinery | [GH-RUN] Feature run: `run=true` with all three cases asserted, positive controls PASS. [CANARY] R-08 scenario 4: detection neutered, so negative-proof is red. [CANARY] D-030 canaries 15 and 16 show that the gates the proof exercises also catch real-source breaks, not only the shim and fixture faults |
| UO-07 Unrelated change gives no-op pass, never pending | Push of unrelated change | Bounded exception (C-3): [SELFTEST] fixture-repo cases run inside the real HEAD run. Post-merge: the first unrelated PR's `t1 / negative-proof` log shows `PASS no-op`, recorded at retro |
| UO-08 Unlinked quarantine entry fails | Push, and `just rust-test` | [CANARY] Add an entry with no `issue`. `t1 / rust-test` is red with exit 2 before tests run. [LOCAL] same exit locally |
| UO-09 W0 growth warns, T1 green | Push | [CANARY] Grow a baselined file by one line (it can share the UO-02 canary). The `t1 / size-ratchet` annotation names the file, kind, count and baseline, and the job is green |
| UO-10 cargo-deny findings reported, green | Push | [GH-RUN] Three `deny-<check>` markers. If no live finding exists, [CANARY] add a ban on a present crate in `deny.toml`: WARN plus a green job |
| UO-11 Release unchanged | Tag (not exercised) | [REPO] `git diff --exit-code origin/main` over `release.yml` and every release-shared file. [GH-RUN] `toolchain-guard` is green. [CANARY] A non-`v*` tag push creates no T1 run. A release tag is never pushed for test |
| UO-12 nan-026 fills `contract` | Edit the `contract` recipe body, then push | [CANARY] Change only the `contract` recipe body to run one real check that fails. `t1 / contract` is red and `t1-verdict` is red, with no other file changed |
| UO-13 Fork PR safe | Fork PR | [REPO] Gate 3c audit (AC-21, D-031 trigger posture). Post-merge: first fork PR run cited at retro (`t1-pr.yml`, `contents: read`, no secrets). Pre-merge [GH-RUN]: the same-repo PR shows the `t1-pr.yml` `t1` job *skipped* |
| UO-14 One CI method | Repo search, agent reading protocols | [GH-RUN] `one-method-guard` PASS inside `t1 / ci-selftest`. [LOCAL] Re-insert a retired form, which makes it exit non-zero. CLAUDE.md states the single method. The D-022 follow-up issue is cited |

## Integration Risks

- **`build` → consumers**: artifact exec bit, repo-relative path, ORT per consumer, glibc (ubuntu-22.04). A `build` failure must surface as red `build` plus skipped consumers counted red (R-04).
- **Reusable workflow boundary**: concurrency lives in the callers. `needs` and outputs do not cross `workflow_call`, so the verdict must sit inside `t1-jobs.yml`. Check names are `t1 / <job>` on both paths. Third-party actions inside a called workflow still need SHA pins.
- **`binary-verify` ↔ shim**: the shim passes only through its copied `build-info.json` and `version` passthrough. A change to `binary-verify` (e.g. a hash of the binary) silently breaks case (a) and makes it ERROR. Add that file to the proof path set (it is, under `scripts/ci/**`).
- **`cloud-cycle-lib.sh` sourced unmodified**: T1 now depends on that function's contract without owning it. A release-side edit changes T1 behavior. The path is in the proof set, which covers this.
- **Gate 3c ↔ GitHub API**: `t1-evidence` depends on `gh` auth and on API job naming (`t1 / <job> (<matrix>)`).
- **nextest ↔ quarantine ↔ nan-029**: the identifier format becomes a cross-feature contract (R-20).

## Edge Cases

- First push of a new branch (`before` = zero SHA) leads to scope `run=true` (fail-safe).
- A force-push that rewrites history leads to a recomputed merge-base. A cancelled earlier run means no evidence for the old SHA.
- An empty commit (no diff) leads to scope no-op, while all other gates run.
- Smoke `collected: 0` (marker typo, deselect file too broad) gives ERROR, never PASS.
- The quarantine list is empty, so the filterset expression must be valid when empty.
- A baseline entry for a deleted file is a stale finding (WARN), not ERROR.
- Cache 10 GB eviction mid-week leads to a cold run. Budget is reported, not failed.
- Windows 8.3 TMP short paths in `e2e-cert` and the wiring-e2e cells (#5912).
- `main` push via rebase-merge produces a second run on the head SHA (documented, ARCH §13.5).

## Security Risks

- **Untrusted input**: fork PR code runs with a read-only token and no secrets. D-031 (rewording D-020): no `pull_request_target`, no repo secrets, and a read-only token on every T1 trigger, with push for same-repo branches and `pull_request` for forks (ADR-003 #6022). Blast radius is the runner VM and the PR-scoped cache. Fork PR caches cannot be written to `main`'s scope. Accepted.
- **Supply chain**: `taiki-e/install-action` and `Swatinem/rust-cache` are SHA-pinned. `actions/*` are major-tagged (status quo). `just`, `nextest` and `deny` versions are pinned, and `tools-check` verifies them. Python deps are exact-pinned. The model is sha256-locked (a tampered download fails verify with exit 2).
- **Expression injection**: R-24. No `${{ }}` inside `run:` bodies carrying event-derived or job-derived data. Use `env:`.
- **Workflow-command injection**: changed-path and test-name logging must neutralize a leading `::`.
- **Public logs and artifacts**: init-temp-home leg C writes stub credentials only. No real `~/.unimatrix` read (FR-37). `t1-gates.json` and `smoke-timing.json` contain no store data.
- **Production attack surface**: there is no fault hook (FR-51). [REPO] Grep of `crates/` for shim identifiers, `NEGATIVE_PROOF` and injection env vars returns 0 hits.
- **Required-check spoofing (future)**: a skipped same-repo `t1` job is reported as passing by GitHub. Only `t1 / t1-verdict` may ever be made required. Record this in the nan-027 handoff.

## Failure Modes

| Failure | Expected behavior |
|---|---|
| Tool, config or parse error in any warn-only gate | Exit 2, `T1-GATE <gate> ERROR`, job red (NFR-04) |
| Model download fails 3× | `model-ensure` exits 2. infra-smoke and rust-test are ERROR, with the warning naming the cache miss |
| `build` fails | Consumers are skipped. `t1-verdict` is red, naming `build` and each skipped consumer |
| `UNIMATRIX_BINARY` unset or stale SHA | `binary-verify` exits 2 with a message naming expected vs found SHA |
| Negative-proof control fails | Proof ERROR (exit 2). Never PASS |
| Scope evaluation error | `run=true` with the reason logged |
| `gh` unavailable at Gate 3c | `t1-evidence` exits non-zero. The gate is BLOCKED, not PASS |
| Warm T1 over 15 min | Smoke split rule applied (FR-32), figures recorded. Not a cut |

## Scope Risk Traceability

| Scope Risk | Architecture Risk | Resolution |
|---|---|---|
| SR-01 | R-17 | No toolchain file. `RUSTUP_TOOLCHAIN` via `just`. `toolchain-guard` parity with release, Dockerfiles and MSRV (ADR-002) |
| SR-02 | R-25 | Measured: 4 findings at 1.89.0. `-D warnings` kept. No D-012 cut |
| SR-03 | R-10, R-02 | Wave 1 cold and warm measurements. Warm budget. Smoke split selector (ADR-006, ADR-008) |
| SR-04 | R-12 | `model.lock` key, verify after restore, bounded retry (ADR-008) |
| SR-05 | R-09, R-26 | Consumers on ubuntu-22.04. `binary-verify` chmod, SHA and version check. ORT via the `t1-provision` composite (ADR-005, ADR-004 #6013) |
| SR-06 | R-06, R-07, R-27 | bash and pwsh shells, `[linux]` guards. Cross-OS failure propagation proven by UO-01 canary (iii) on all 12 cells (D-024) |
| SR-07 | — | Sizing in ARCH §7. No cut. Escalation-only list. Accepted |
| SR-08 | R-11 | 16-row inventory plus strict `one-method-guard`, no allow marker. The `uni` scope plus CLAUDE.md line (D-022). `ndp/*` goes to a follow-up issue (ADR-014 #6018) |
| SR-09 | R-15, R-32 | Path plus `cfg(test)` declaration classification (ADR-012 #6020). Edge-case table required. Gate 3b feature gate (D-023, D-028) is rename-aware |
| SR-10 | R-15, R-16, R-06 | Exit 2 distinct from findings (ADR-010, ADR-012, ADR-013) |
| SR-11 | R-14 | No release-shared edits planned. Byte-identity at Gate 3c. Deviation rule FR-53 |
| SR-12 | R-20, R-28 | Exact-one-match quarantine validation, plus serial-override match validation (ADR-007 #6023, D-032) |
| SR-13 | R-23 | Mandatory `UNIMATRIX_BINARY` plus SHA verify. No recipe-layer fallback |
| SR-14 | R-11 | USAGE-PROTOCOL Docker smoke relabelled in the same change (ARCH §8 row 14) |
| SR-15 | R-18, R-19 | Bootstrap via branch push of its own `t1.yml`. Dispatch post-merge |
| SR-16 | R-17, R-21, R-23 | Pin export, `binary-verify`, NOT RUN LOCALLY list. Parity proven by UO-03 |
| SR-17 | R-05, R-29 | `t1-evidence` keyed on `headSha` with every cell. Attempt and duplicate handling required |
| SR-18 | R-18 | Push for same-repo, `pull_request` for forks (ADR-003 #6022). Fork path proven post-merge. Merge skew closed by the D-025 handoff |
| SR-19 | R-08 | Merge-base, `--no-renames`, fail-safe run. Broad globs (ADR-011 #6021, D-024) |
| SR-20 | R-01, R-03, R-31 | Marker plus exit-code contract (ADR-010, ADR-011). Positive control and fault-specific signal adopted in ADR-011 #6021. Residual: R-31 |
| SR-21 | R-14 (shared lib), UO-11 | Release safety never inferred from T1. Byte-identity plus `toolchain-guard` |
| SR-22 | R-20 | Validation inside `just rust-test`, identical locally and in CI, no network |

## Coverage Summary

Residual priorities after revision 4. Counts are approximate and include the retained verification scenarios.

| Priority | Risks | Required Scenarios |
|---|---|---|
| Critical | 0 | — |
| High | R-01, R-02 (2, pending GH-RUN or Wave 1 evidence) | 7 |
| Medium | R-07, R-10, R-11, R-12, R-13, R-14..R-20, R-27, R-31 (16) | 39 |
| Low | R-03..R-06, R-08, R-09, R-21..R-26, R-28, R-29, R-32 (16) | 29 |
| Eliminated | R-30 (1) | 0 |
| Behavioral outcomes | UO-01..UO-14 (14) | 14 rows, up to 16 canary branches, one per scenario (D-034, amending D-027; deleted after evidence is captured) |

Accepted residuals: R-07 and R-27 (cell drift after merge), R-12 (upstream model change), R-24 (no `${{` lint after merge), R-32 (issue number format-only).

**Open questions**
1. ~~R-32 rename handling~~: resolved by ADR-012 #6020 and D-028 (a `-M` rename is the same file; anything else over its limit needs an issue-linked `approved_raises`; fetch failure exits 2).
2. Proof globs beyond the D-024 list (`packages/unimatrix/{bin,test/helpers}/**`, `package.json`): the SM accepted them, and they will be flagged to the human in the design return. Not a risk-strategy blocker.
3. Gate 3b precondition (R-32): the validator needs network and git auth for `git fetch origin main`. A failure is exit 2, a blocker, never a skip. Delivery verifies this before Gate 3b.
