# Risk-Based Test Strategy: nan-031

Inputs: `SCOPE.md`, `DECISIONS.md` (binding), `ARCHITECTURE.md`, ADRs in `ADR-INDEX.md`, `SPECIFICATION.md`, `SCOPE-RISK-ASSESSMENT.md`.

ADR numbers are nan-031's unless prefixed "nan-025".

Every AC is proven before merge (D-040, D-041). Evidence stages follow the specification: **L** selftest or fixture, **R** real run before merge on the feature branch, a canary or the stand-in main. "Step n" is a stand-in main step in ARCHITECTURE section 14 (ADR-010 #6105). "DD-n" is a design defect; status is listed at the end. DD-1 to DD-9 are resolved in the design and still need the tests below; no design defect is open. Decisions up to D-043 are applied.

Priority: High x High = Critical; High x Med = High; High x Low or Med x Med = Medium; anything lower = Low.

## Risk Register

| Risk ID | Risk Description | Severity | Likelihood | Priority |
|---------|-----------------|----------|------------|----------|
| R-01 | Skip-path claims (AC-01, 04, 05, 08, 19, 21, 22) are reported as proven when only fixtures ran, or beyond what the stand-in main shows | High | Med | High |
| R-02 | The verdict goes green on a skip that is not a proven scope-skip | High | Med | High |
| R-03 | A malformed allowlist line widens the exclusion, so a code change reads as non-code (DD-5) | High | Med | High |
| R-04 | A PR exempts itself from T1, by editing the allowlist (DD-2) or by rewriting the classifier or a workflow (residual accepted, D-033), and the merge decision is not told | High | Low | Medium |
| R-05 | Base selection hides code commits: docs-only tip, `main` push, non-ancestor `before`, fork merge commit | High | Med | High |
| R-06 | `t1-main-status` reports green over untested code on `main`, or from a run whose gates did not all run (DD-1) | High | Med | High |
| R-07 | `t1-evidence` or its consumers treat a scope-skip as a pass for a code change | High | Med | High |
| R-08 | The macOS job still delays or fails verdict or evidence, or missing coverage reads as passed | High | Med | High |
| R-09 | A guard violation is masked, or the verdict does not name file and line | High | Med | High |
| R-10 | The prune step breaks a gate not yet tested pruned (Rust, infra-001, Windows), or silently prunes nothing | Med | Med | Medium |
| R-11 | Suite-mode classification drops shared remote coverage off Linux, or misses a local suite | High | Med | High |
| R-12 | Moving client refusals to the declaration changes user-visible behaviour or misses a caller | High | Low | Medium |
| R-13 | The new per-file runner loses failures, exit codes, files or concurrency | High | Med | High |
| R-14 | The UDS test clock does not reach spawned clients, or also stretches timeout tests | Med | Med | Medium |
| R-15 | Up to 4 fixture rebuilds (5 builds in total) hide a real vector-search regression, or the loss-rate check that guards them does not work | Med | Med | Medium |
| R-16 | Splitting `pipeline_e2e.rs` drops or renames tests | Med | Low | Low |
| R-17 | Workflow, registry, verdict and fixture disagree, or a report-only `latency` result leaks into the verdict (DD-3) | Med | High | High |
| R-18 | A macOS hang costs other Node versions, or files that never started are not reported (DD-4) | Med | Low | Low |
| R-19 | Warm T1 exceeds 15 min, or a cold run is cited as warm | Med | Med | Medium |
| R-20 | Changed file names or guard hits forge a marker, an output or a summary | High | Low | Medium |
| R-21 | The scope gate masks the two proven breaks (MCP response, install layout) | High | Low | Medium |
| R-22 | macOS records cannot separate superseded runs from lapses, so the completion rate is wrong | Med | Med | Medium |
| R-23 | The stand-in main differs from what ships by more than the name, so its runs prove something else | High | Med | High |
| R-24 | Stand-in evidence is stale, or read from the wrong checkout or branch | High | Med | High |
| R-25 | The stand-in is merged, or its branches and PR are left behind | Med | Low | Low |

## Risk-to-Scenario Mapping

### R-01: Skip-path claims go beyond the evidence
**Severity**: High | **Likelihood**: Med
**Impact**: Gate 3c certifies the feature's main outcome without having seen it. This has recurred across cycles (#6031). Likelihood is Med, not High, because the stand-in main now makes a real skip observable before merge.

**Test Scenarios**:
1. (R) Step 3: a docs, protocol and skill commit cut from the stand-in runs only `scope` and `t1-verdict`, and the verdict is green with its reason.
2. (R) Step 3a: `just t1-evidence` on it exits 3 with `SCOPE-SKIP`. That run replaces the synthetic skip fixture.
3. (R) Step 3c: `gh pr checks --required` passes on a draft PR from it to the real `main`.
4. (L) Any fixture still written by hand is labelled synthetic.
5. Review: `testing/canary-evidence.md` has a run ID and an expected and observed marker for each step, with the expected marker written first (#6039).

**Coverage Requirement**: Gate 3c cites run IDs, never inference from configuration (ER-01). It reports these limits as limits, not as passed:

| Not shown before merge | Covered by |
|---|---|
| The literal name `main` in a live push run | Fixtures, pinning test, byte check (R-23) |
| An actual merge of a docs-only PR | Nothing. The draft PR also contains the feature, so it proves the check, not the diff |
| The real `main` being green | Nothing. Follow-up validation |
| Git errors, no merge-base, non-ancestor `before`, untested code then docs | Fixtures only |
| Fork PRs (E4) | Nothing real. Unproven; fails safe to a full run |

### R-02: Green verdict on an unproven skip
**Severity**: High | **Likelihood**: Med
**Impact**: The only required check passes with nothing tested.

**Test Scenarios**:
1. (L) Every FR-14 row, plus: missing `scope` key; `code` empty, `"False"` or `"true "`; one gate `success` among skips; one gate `skipped` with `code=true`.
2. (L) `build` failed with its consumers skipped: red.
3. (R) Canary with a crashing scope job: all gates skipped, verdict red.
4. (L) Every combination of scope result, `code` value and gate result: exactly two shapes are green.

**Coverage Requirement**: The closed table is tested exhaustively, not by examples.

### R-03: Malformed allowlist line widens the exclusion
**Severity**: High | **Likelihood**: Med
**Impact**: Silent false green for every later PR. Checked with git 2.55.0: `':(exclude,glob)'` (an empty pattern) and `':(exclude,glob).'` each excluded a changed `crates/a.rs`, with exit 0. ADR-002 (#6101) now fixes the file format and makes any invalid line mean code.

**Test Scenarios**:
1. (L) Allowlist with a blank line, a whitespace-only line, a trailing newline, a comment and a CRLF ending: a `crates/**` change is still code.
2. (L) One invalid line among valid ones makes the whole file invalid: code, line number logged. Cases: `.`, `*`, `**`, `/`, `**/*.md`, `:(top)x`, `crates`, `crates/`, `../x/**`, and a pattern followed by a trailing comment.
3. (L) An empty, comment-only, missing or unreadable file: code.
4. (L) Each allowlist line has one positive case. Where applicable it also has a nested negative, such as `product/test/infra-001/USAGE-PROTOCOL.md` against `product/*.md`.
5. (L) Every B1 "code" path classifies as code, alone and mixed with allowlisted paths.

6. (L) The classifier, the prune and `t1-range.sh` give the same result for the same fixture file, and the prune deletes nothing when the file is invalid.

**Coverage Requirement**: Cases run against the real script and a real git repository, not a reimplemented matcher.

### R-04: A PR exempts itself from T1
**Severity**: High | **Likelihood**: Low
**Impact**: Code merges with no gate run. ADR-002 (#6101) closes the allowlist route: `scripts/ci/**`, `.github/**` and `justfile` are code before the allowlist is read.

**Residual, accepted by the human (D-033):** a PR that rewrites the classifier, the prune, the verdict or a workflow can still make itself green. No in-repo check can stop it, and branch protection does not change. The human merge decision is the control. It works only if it is informed, so scenarios 7-11 test the notice, not the prevention.

**Test Scenarios**:
1. (L) A change to only `scripts/ci/noncode-paths.txt`, adding the valid lines `scripts/**` and `crates/**`: code.
2. (L) One change each under `scripts/ci/`, `.github/` and to `justfile`, with an allowlist that covers them: code.
3. (L) An unreadable or invalid allowlist plus an always-code change: code, for the always-code reason.
4. (L) The **real** allowlist matches no tracked file under `crates/`, `packages/`, `patches/`, `scripts/`, `.github/`, `.cargo/` or `product/test/` (`CODE_ROOTS`).
5. (L) The allowlist gains the valid line `scripts/ci/test/**`, with `CI=true` and `GITHUB_ACTIONS=true`: `noncode-prune.sh` exits 2, names the files, and deletes nothing. No file is marked `skip-worktree`. This must hold although the line covers the selftests themselves.
6. (L) The same for one line under each other code root, and for a bad line placed after valid ones: exit 2, nothing deleted.
7. (L) Real git fixture repositories: one change under each of `.github/**`, `scripts/ci/**` and `justfile`, a deletion, and a rename out of `scripts/ci/`: `changed`. Near misses (`scripts/other.sh`, `docs/justfile`): `unchanged`. No `origin/main`, a git error, or HEAD on `main`: `unknown, treat as changed`.
8. (L) 21 files: 20 names and the full total. A file name with a newline and `T1-GATE`: no forged marker or second line.
9. (L) The whole command with a stub `gh`: exactly one line on pass, fail, scope-skip and no run on HEAD. The exit code is the same with and without a machinery change.
10. (R) `just t1-evidence` on the feature branch prints `changed`, and this feature's own merge recommendation calls it out with the files and their effect (AC-23). The existing merge checklist verifies the call-out when the recommendation is written (D-041); it is not a Gate 3c item. Step 3a prints `unchanged` on a real docs-only commit.
11. Review: the merge recommendation repeats the check with a plain `git diff` on the PR's HEAD, running no code from the PR. A missing or `unknown` line counts as changed.

**Coverage Requirement**: Suites are discovered, so pruned test files can disappear without a failure (DD-6). Scenario 4 is itself a discovered test and could be pruned by the line it should catch. Scenarios 5 and 6 therefore test the check inside the prune, which runs before anything is deleted.

**Known limit of the notice:** the path list covers the CI machinery only. Test runners and audits elsewhere, such as `packages/unimatrix/test/run-hook-client.js`, can also weaken a gate, and the line then reads `unchanged`. Normal code review covers those.

**Known limit (ADR-003 #6099):** a discovered test outside `CODE_ROOTS`, under an allowlisted path, could still vanish unseen. A new top-level code directory must be added to `CODE_ROOTS`.

### R-05: Base selection hides code commits
**Severity**: High | **Likelihood**: Med
**Impact**: Code merges untested behind a docs-only tip.

**Test Scenarios**:
1. (L) One fixture per row of the section 4 table, run through **both** `t1-scope` and `negative-proof-scope`, asserting each caller's own policy.
2. (L) Force-push, new branch, rename out of `crates/`, deletion only, mode change only.
3. (R) A docs-only tip commit on the feature branch runs the full graph.
4. (L) Shallow clone and missing `origin/main`: code.
5. (R) Step 1: a new branch with a zero `before` runs the full graph. Step 2: a branch at the stand-in's SHA (empty diff) does too.
6. (R) Step 5: a docs-only push to the stand-in is skipped through the real `event.before`.
7. (L) The push check (`refs/heads/…`) and the base (`origin/…`) both take the branch name from `T1_MAIN`.

**Coverage Requirement**: Every fail-safe row for both callers. The existing `scope.test.js` cases stay green, except the intended non-ancestor change (D-030, confirmed in D-043).

### R-06: `main` reads green over untested code
**Severity**: High | **Likelihood**: Med
**Impact**: Take a green full run Z, a code push A with no run (`[skip ci]`, or a run that GitHub did not create), then a docs push B. B classifies from `before=A`, so it is a scope-skip. ADR-006 (#6088) now compares Z's SHA with the tip and reports `untested-code`.

**Test Scenarios**:
1. (L) Z green, A without a run, B scope-skipped: `untested-code`, commit and paths named.
2. (L) Red full run, then one and then three scope-skips: `failed`, with run and SHA named (AC-21).
3. (L) Non-code `main` run in which every gate was skipped but `latency` ran: `incomplete`, exit 1. It is not passed over as a scope-skip, and not green.
4. (L) Green run with one `gating` job skipped, and one with a `warn` job missing: `incomplete`.
5. (L) Newest full run queued, running, cancelled, failed, timed out; `none`; `no-run-on-tip`; `not-ancestor`: each exits 1 with its state named.
6. (L) Z green followed only by docs commits, and a code change later reverted (empty comparison): exit 0.
7. (L) An allowlist change between Z and the tip: `untested-code`, because `scripts/ci/**` is always code.
8. (L) `git fetch` fails: exit 2, even when the stale local `origin/main` would read green.
9. (L) Two states apply together, such as `failed` and `no-run-on-tip`: never green, and the reported state is deterministic.
10. (L) A re-run of an older run, a dispatch on `main`, and more runs than the list limit: selection follows the documented order, never a false green.
11. Review: no recipe or workflow calls `t1-range.sh`, so it cannot act as a base override (FR-10).
12. (R) Before merge, the command reads red on the current `main`.
13. (R) Step 1: exit 0 on the stand-in's green full run, run ID and SHA named.
14. (R) Step 5: after a docs-only push, the skipped run is passed over and the full run is still named.
15. (R) Step 6: a red code push (A), then two docs-only pushes (B, C): after all three finish, exit 1, naming A and passing over C and B.

**Coverage Requirement**: Every state in ARCHITECTURE section 6 has a fixture. The untested-code sequence is proven by fixture only, and the evidence says so. None of this shows that the real `main` is green: under D-041 that is follow-up validation, not an AC.

### R-07: A scope-skip is used as a pass
**Severity**: High | **Likelihood**: Med
**Impact**: Gate 3c accepts untested code. The reverse also hurts: protocol text that still expects macOS cells or waits for every check would let a runner shortage block delivery, against D-015.

**Test Scenarios**:
1. (L) Proven skip with a local code result: exit 1, deciding paths named.
2. (L) Proven skip with a different base: exit 1, both bases named.
3. (L) Job list and `t1-gates.json` disagree, or the artifact is missing or expired: exit 1 or 2, never 3 or 0.
4. (L) Unexpanded matrix job names in a skipped run map by job ID and are readable.
5. (L) Skip run plus a newer in-progress or completed full run on the same HEAD: the documented selection applies.
6. (L) Through `just`, exit 3 reaches the caller as 3.
7. (R) Full green run on HEAD: exit 0. Step 3a: exit 3 on a real skipped run. Step 5: exit 1 on a skipped push to the stand-in, pointing to `t1-main-status`.
8. Review, in the same change as the code (FR-21): the text approved as written (D-032, D-033, D-042) is in all six files, at every line ARCHITECTURE section 5 lists: `uni-zero-delivery/SKILL.md`, `uni-validator.md`, `uni-tester.md`, `uni-delivery-protocol.md`, `uni-bugfix-protocol.md` and `USAGE-PROTOCOL.md`.
   - Each states the shared rule: exit 0 is the pass, and exit 3 is accepted only for a change with no code.
   - None requires a macOS cell or waits for a macOS check. `uni-validator.md:153` names Linux and Windows only, and `uni-zero-delivery/SKILL.md:38` uses `gh pr checks --required` **with** `t1-evidence`, never alone, because a docs-only skip passes the first.
   - macOS is reported as `passed`, `failed`, `missing` or `pending`; the last three never block and are never written as passed.
   - Reports copy the `CI machinery` line, and `uni-zero-delivery/SKILL.md` has the plain `git diff` item and the `CI machinery:` report line (R-04).
   - `uni-zero-delivery/SKILL.md:42`, `uni-validator.md:149` and `uni-tester.md:158` are unchanged (D-040).
   - A fresh search for `t1-evidence`, `gh pr checks` and "macOS" finds no consumer outside the section 5 list.

**Coverage Requirement**: Exit code **and** marker asserted together (#5180), from the `just` recipe.

### R-08: macOS delays the gate, or missing reads as passed
**Severity**: High | **Likelihood**: Med
**Impact**: Repeats #1092, or hides that arm64 is never tested.

**Test Scenarios**:
1. (R) Canary with an unsatisfiable macOS label: verdict completes and `t1-evidence` cites the run while the job is still queued.
2. (R) Cancel that job: the reporter runs, and summary and record say missing.
3. (L) Every row of the section 2 outcome table, in order, first match wins:
   - job finished, one leg failed and one empty: `failed`, both listed (row 6 before 7);
   - job cancelled after a leg failed: `missing`, failed leg still listed (row 5 before 6);
   - job finished, no leg failed, one leg empty: `missing` (row 7);
   - every leg success but the job cancelled: `missing`, never passed (row 5 before 8);
   - catch-all (row 9): non-code but the job ran, job result `failure` with every leg success, unknown leg value, unknown job result: `missing`, red.
4. (L) `t1-macos-status` with no run, a finished run with no record, a malformed record, a running run (`pending`), and a same-repo PR run whose jobs are all skipped.
5. (L) Push run and dispatch run on the same SHA: selection is defined and stable.
6. (L) The macOS lookup in `t1-evidence` errors or hangs: UNKNOWN, bounded in time, exit code unchanged.
7. (L) Non-code change: `missing (not required: non-code change)`; no separate state (D-028). (R) Step 3b shows it in a real summary and record.

**Coverage Requirement**: Isolation is proven by a job that was never assigned, not by reading configuration.

### R-09: Guard violation masked
**Severity**: High | **Likelihood**: Med
**Impact**: A retired command form merges, and the next code PR turns red.

**Test Scenarios**:
1. (R) Canary with a retired form: verdict red, `file:line` in the verdict output.
2. (R) Step 4: the same on a docs-only commit cut from the stand-in. No gate runs.
3. (L) Classifier step fails and the guard finds a violation: guard still ran, verdict red, hit printed.
4. (L) More than 5 hits, and a guard tool error (exit 2): red, cause named.
5. (L) `just ci-pr` still runs the guard after it leaves the `ci-selftest` job.

**Coverage Requirement**: The verdict log is asserted, not only the scope job log.

### R-10: Prune step
**Severity**: Med | **Likelihood**: Med
**Impact**: Either false reds in jobs checked only by path search, or no protection against allowlist decay.

**Test Scenarios**:
1. (R) First real run: test counts for `rust-test`, `infra-smoke`, `negative-proof` and all Windows cells equal the unpruned baseline.
2. (L) A gate that reads an allowlisted file fails when pruned.
3. (L) The recipe exits 2 unless both `CI=true` and `GITHUB_ACTIONS=true` (D-057), and leaves the work tree untouched.
4. (L) A pattern matching no tracked file, and symlinks under `.agents/skills/`: only the link is deleted, not its target.
5. (R) Each gate log shows a non-zero pruned count, and `binary-verify` still sees a clean build.

**Coverage Requirement**: One real run with the prune active in every gate job.

### R-11: Suite-mode classification
**Severity**: High | **Likelihood**: Med
**Impact**: Repeats #5971, where shared wiring lost all non-Linux coverage.

**Test Scenarios**:
1. (L) Undeclared, duplicate, invalid and contradicted modes, and a stale exception: the audit fails and names the file.
2. (L) A UDS suite declared `remote`: the audit fails (AC-09).
3. (R) Executed-file lists from Windows cells contain no `local` file. The same for macOS if a runner is assigned.
4. Before and after case counts per platform match the section 7 table; any other loss is justified per case.
5. (L) An unguarded local case on Windows throws in `requireLocalMode`.
6. (L) A file opening a UDS through an unlisted primitive: recorded as a known limit of the static check (ADR-005 #6072).

**Coverage Requirement**: Case-level comparison, because file-level lists hide losses inside mixed files.

### R-12: Client refusals change
**Severity**: High | **Likelihood**: Low
**Impact**: macOS and Windows users see a different refusal, or remote mode breaks.

**Test Scenarios**:
1. (L) Existing refusal tests pass unmodified.
2. (L) For each changed caller in section 7, linux, darwin, win32 and an unknown platform give the previous result.
3. (L) `shim-entry.js` agrees with the declaration on every platform.
4. (L) A divergence introduced in the registry or the declaration fails `ci-selftest`.
5. (L) The packed npm tarball contains `lib/platform-modes.js` and the installed client loads it.

**Coverage Requirement**: E12 is driven through the installed CLI, not only module functions.

### R-13: Per-file runner
**Severity**: High | **Likelihood**: Med
**Impact**: `run-hook-client.js` now starts one process per file. A lost exit code or skipped file is a false green in every gating Node cell.

**Test Scenarios**:
1. (R) Canary with a hung test file: killed after 180 s, named in the log, other files still run, job red.
2. (L) A failing file first, middle and last; a crash by signal; a syntax error; a file with zero tests: non-zero exit, file named.
3. (L) An empty selection after mode filtering: error, not success.
4. (L) A hung file with a live grandchild: the process tree is gone, on Linux and Windows.
5. (R) Files and cases executed per set equal the pre-change baseline, less the justified losses.
6. (R) Suite duration does not regress beyond the job limits.

**Coverage Requirement**: Exit propagation shown with real failures on Linux and Windows (#4876).

### R-14: UDS test clock
**Severity**: Med | **Likelihood**: Med
**Impact**: The flake remains, or timeout behaviour is no longer tested.

**Test Scenarios**:
1. (L) With a stall of at least 60 ms injected, each exposed success-path test passes with the clock. At least one is shown to fail without it.
2. (L) The same through spawned clients: `c14-verifier`, `pkg-binary-copy`, `wiring-e2e-local`, `parity-layer2-uds`.
3. (L) Timeout tests never load the clock and fail if `TIMEOUT_MS` changes.
4. (L) The restore function works after a failing test; no 10 s timer holds the process open.

**Coverage Requirement**: The stall test covers in-process and spawned clients.

### R-15: Rebuilds hide a regression
**Severity**: Med | **Likelihood**: Med
**Impact**: Setup makes at most 5 builds in total: the initial build plus 4 rebuilds (D-038). With that limit, a defect that loses a seed in half of all builds still passes about 97% of the time. D-036 requires a check on the rate. ADR-009 (#6098) adds one for each of the three fixtures that may be rebuilt: 10,000 fresh index builds, failing at 200 or more losses (2.0%). A 2-point fixture gets one build and is never rebuilt.

**Test Scenarios**:
1. (L) A permanently unreachable seed in a 3- or 4-point fixture: exactly 5 builds in total (initial + 4 rebuilds), then fails, naming the seed and #1099. Each of the 4 rebuilds is printed, and there is no sixth build. A seed that first appears in the fifth build passes.
2. (L) **2-point fixture (`all_seeds_deprecated_no_panic`) with the seed lost: fails on the first build**, naming the seed. No rebuild is attempted or printed.
3. (L) The loss-rate check passes on today's index for all three: `retains_terminal_active_head`, `superseded_but_active_is_retained`, and the shared 4-point fixture. The loss count is printed.
4. (L) `rate_exceeded`: 199 of 10,000 passes and 200 fails.
5. (L) `count_losses` with a build function that leaves the seed out of every 20th build (5%): the check fails.
6. (L) The check uses the tests' own `ef`, allowed IDs and embeddings, so it measures the search the tests depend on.
7. (R) On the feature branch the three checks run in `rust-test`: not skipped, not quarantined, duration recorded. With `CI` set, a missing model fails them.
8. (L) At least 1,000 repetitions of each affected test with no failure, with the rebuild count recorded (AC-17).
9. Review: every fixture that allows a rebuild has its own check, and tests that assert only absence are listed as such.

**Coverage Requirement**: Scenarios 4 and 5 show that the check can fail; a passing check alone proves nothing. The limit is never raised to turn a red run green.

**Known limits**: at a true loss rate of 2.0% one check fails only about half the time; at 2.5% it fails 99.96% of the time. A rise that stays under about 2% goes unseen. So does a partial loss outside the vector index (embedding, store, filter). The product defect stays in #1099.

### R-16: Test file split
**Severity**: Med | **Likelihood**: Low
**Impact**: Coverage disappears without a red.

**Test Scenarios**:
1. (L) From `cargo nextest list`, every test name from before the split is still there. The only additions are the new reachability and loss-rate tests.
2. (L) The size ratchet passes with the tightened baseline.

**Coverage Requirement**: The list comparison is attached to the coverage report.

### R-17: Shared contract files disagree
**Severity**: Med | **Likelihood**: High
**Impact**: Permanent exit 2, or a gate outside the verdict's view.

**Test Scenarios**:
1. (R) First real run: needs keys equal the registry, and every registry cell maps to exactly one job.
2. (L) `latency` failing on a code change: verdict and evidence are unchanged (nan-025 ADR-010 #6078, nan-025 ADR-014 #6103, FR-14).
3. (L) `latency` running on a non-code change: the verdict stays SCOPE-SKIP because it cannot see that job, `t1-evidence` exits 1, and `t1-main-status` reports `incomplete` (R-06, scenario 3).
4. (L) A registry entry with an unknown mode, or a version 1 registry: exit 2.
5. (R) The full-run fixture is recaptured after the graph changes.

**Coverage Requirement**: One owner for C2 and C3; fixtures come from the real run.

### R-18: A macOS hang costs other Node versions
**Severity**: Med | **Likelihood**: Low
**Impact**: Coverage for a healthy Node version is lost to a hang in another. ADR-001 (#6094) and ADR-007 (#6086) now stop each leg after 270 s inside a 5 min step limit; all step limits add up to 28 of 30 min.

**Test Scenarios**:
1. (Stage 3c, once) A command shows that the step limits in `t1-macos.yml` add up to no more than the job limit; its output is pasted into `testing/RISK-COVERAGE-REPORT.md`. No fixture or selftest, so a later change is not caught (accepted, D-046).
2. (L) A leg with a hung file and a short test deadline: the file is killed and named, files never started are listed, exit is non-zero.
3. (L) A deadline that falls before the 180 s file limit, after it, and in the past: the earlier limit applies. An invalid value fails, and never means "no limit".
4. (L) Every version hangs: each version is still attempted and has its own result.
5. (L) A hang outside the Node runner (`e2e-cert`, `latency-report`): the step limit ends it, suites already finished keep their outcomes, the rest are empty.
6. (L) `t1-macos-leg` with the wrong Node major version: exit 2, not a result under the wrong name.
7. (R) If a runner is assigned, record each leg's duration against 270 s and provisioning against its 1 min limit.

**Coverage Requirement**: FR-29 is covered for one hang and for a hang in every version. A hang may still cost the remaining suites of its own version; those must read as not run. The 270 s and 1 min limits come from summed or partial timings, so scenario 7 is their first real check.

### R-19: Budget and cache class
**Severity**: Med | **Likelihood**: Med
**Impact**: AC-12 is claimed on the wrong evidence.

**Test Scenarios**:
1. (R) A warm feature-branch run that includes `negative-proof`: at most 15 min, with run ID, timestamps, recorded `cache-hit` and scope-job time.
2. (L) `cache-hit` of `true`, `false`, empty and absent map to warm, cold, unknown and unknown.
3. (R) The first cold run is recorded separately.

**Coverage Requirement**: The class comes from `t1-gates.json`. The branch's first run is expected to be cold, so plan a second.

### R-20: Untrusted names forge output
**Severity**: High | **Likelihood**: Low
**Impact**: A fork PR could forge `code=false` or a marker line.

**Test Scenarios**:
1. (L) File names with a newline followed by `code=false`, `::set-output`, `T1-GATE t1-verdict PASS`, quotes, backticks, `$(...)`, ANSI escapes and Markdown: outputs unchanged, log escaped.
2. (L) The same names through the guard's `file:line` output, the verdict summary and local `t1-evidence`.
3. Review: no `${{` inside `run:`; no `secrets.*`; no `pull_request_target`; read-only token in all four workflow files.

**Coverage Requirement**: Every place a path is printed or passed on.

### R-21: The gate masks proven breaks
**Severity**: High | **Likelihood**: Low
**Impact**: PL-SHIP's proven clause regresses.

**Test Scenarios**:
1. (R) Canary with a broken MCP response: verdict red, at the gate named before the push.
2. (R) Canary with a broken install layout: the same.

**Coverage Requirement**: One break per canary, red for the predicted reason (#6039).

### R-22: macOS record quality
**Severity**: Med | **Likelihood**: Med
**Impact**: A push that supersedes another cancels its macOS run. If that is recorded like an unassigned runner, nan-029's rate shows false lapses.

**Test Scenarios**:
1. (L) Unassigned, cancelled after starting, superseded and timed-out jobs: `reason` distinguishes them, or the limit is documented for #1068.
2. (L) Every record has all FR-31 fields and parses without logs.
3. (R) A re-run replaces the artifact and raises `attempt`.

**Coverage Requirement**: A sample completion rate can be computed from fixture records alone.

### R-23: The stand-in differs by more than the name
**Severity**: High | **Likelihood**: Med
**Impact**: A skip is proven on a branch that is not what merges. A missed use of `main` could also make the stand-in behave partly as an ordinary branch.

**Test Scenarios**:
1. (R) At the exact stand-in SHA of step 1, `git diff --name-only <feature tip> <stand-in>` lists only the five files of ADR-010. Replacing the name back gives the feature tip's files, byte for byte.
2. (L) The pinning test fails when any one of the four places is not `main`, including when only `cancel-in-progress` or only `group` differs within one `concurrency` block.
3. Review: a search for `main` in `scripts/ci/**`, `.github/**` and `justfile` finds no other use in scoping, run reading or grouping. Known others that stay: the file-size ratchet and the `pull_request` triggers.
4. (L) Selftest fixtures take the name from the constants. `scope.test.js` hard-codes `refs/heads/main` today; left as it is, `ci-selftest` fails on the stand-in and step 1 cannot be green.
5. (L) No environment variable, input or file changes the name: setting `T1_MAIN` in the environment has no effect.
6. (L) The classifier and readers accept a main-branch name with a slash. A failure here would be a stand-in artefact, not a product fault.

**Coverage Requirement**: The byte check is cited with both SHAs. Without it, no stand-in run counts as evidence.

### R-24: Stand-in evidence is stale or misread
**Severity**: High | **Likelihood**: Med
**Impact**: Evidence describes an older version, another branch, or a behaviour the step does not test.

**Test Scenarios**:
1. Review (DD-9): `git diff --name-only <feature tip used for the stand-in> <merge candidate>` lists nothing under `scripts/ci/**`, `.github/**` or `justfile`, except the captured skip fixture. Otherwise the stand-in is rebuilt, the byte check redone and every step that file can affect repeated. The evidence says which steps were not repeated, and why.
2. (R) The readers run from a checkout of the stand-in, after fetching it. From a feature-branch checkout, `t1-main-status` reads the real `main`. The evidence records the branch and SHA printed.
3. (R) **Run grouping (AC-08, DD-8), step 6.** Three separate pushes: A breaks one cheap gate, not `build`; B and C are docs-only and are pushed while A runs.
   - B and C each finish as a green skip **before A finishes**, none of the three is cancelled, and A ends red. Start and finish times of all three are cited.
   - Under the old shared group, B would wait and C would cancel it, so this result cannot come from the unfixed behaviour.
   - If A ends before B and C, the step proves nothing and is repeated.
   - The `t1-macos.yml` runs of B and C also finish uncancelled.
4. (R) Steps run in order, and the docs-only commit of step 5 is not the one of step 3, so no run is counted twice.
5. (R) The run cited for each step matches by workflow file, branch, event and SHA.

**Coverage Requirement**: For every step, state what result the unfixed behaviour would give. If it is the same, the step proves nothing.

### R-25: The stand-in is merged or left behind
**Severity**: Med | **Likelihood**: Low
**Impact**: `main` would carry the wrong name. Real pushes to `main` would be classified and grouped as an ordinary branch, so a later push would cancel an earlier run. The pinning test does not catch it, because its expected name changes in the same commit.

**Test Scenarios**:
1. Review before the merge recommendation: all four places in the feature HEAD say `main`, and the stand-in commit is not in its history.
2. (R) Step 7: the draft PR is closed unmerged, and no stand-in branch is left on the remote.
3. Review: the draft PR is titled as a canary and uses no closing keyword for #1080.

**Coverage Requirement**: Both reviews are recorded in `testing/canary-evidence.md`.

## Behavioral-Outcome Coverage (from the scope behavioral lens)

| Outcome (from scope lens) | Entry point | Required scenario (drives the real entry point, asserts the outcome) |
|---|---|---|
| No gate runs; green with a reason; mergeable | E1 | (R) Step 3 for the job list and reason; step 3c for the required check on a draft PR to the real `main`. A real merge is follow-up validation |
| Full graph runs; verdict reflects it | E2 | (R) Push a mixed change, then a docs-only tip, to the feature branch. Assert every registry cell ran |
| Red verdict naming file and line | E3 | (R) Push a violation canary, and the docs-only one of step 4. Assert the text in the verdict |
| Fork PR gives the same outcomes | E4 | A real fork PR, run ID cited, or recorded as **unproven**. Fixtures do not discharge this |
| Each `main` SHA has its own completed result | E5 | (R) Steps 5 and 6 on the stand-in, with three overlapping pushes (R-24, scenario 3) |
| Dispatch runs the full graph | E6 | (R) `gh workflow run t1.yml` on the feature branch. (L) Dispatch on `main` with a docs-only tip |
| Pass only for a full green run; macOS does not hold it | E7 | (R) `just t1-evidence` on HEAD while the macOS canary job is queued |
| CI machinery change is called out before merge (AC-23, added by D-033) | E7 | (R) `just t1-evidence` on the feature branch, `unchanged` in step 3a, then this feature's merge recommendation, checked by the existing merge checklist |
| Distinct marker and exit code | E8 | (R) Step 3a: `SCOPE-SKIP`, exit 3 |
| Answer comes from the newest full run | E9 | (R) `just t1-main-status` on today's red `main`; steps 1, 5 and 6 on the stand-in |
| macOS stated as passed, failed, missing or pending | E10 | (R) Read the summary and run `just t1-macos-status` for the unassigned canary |
| Missing or wrong mode fails and names the file | E11 | (L) Run the audit recipe that the gating `node-audit` job calls, with a bad file added |
| Local mode refused as today; remote unchanged | E12 | (R) Windows cells run the CLI's refusal and remote cases unmodified; macOS if assigned |
| Same classification as CI, or code | E13 | (R) `just t1-scope` at the feature HEAD and at the step 3 commit: same base and result as the CI log. (L) `just ci-pr` prints the row and still runs every gate |

### Follow-up validation (not ACs)

These need the code on the real `main`. They gate neither the merge nor the closing of #1080, and have no assigned owner (D-040, D-041). The list is in the specification and ARCHITECTURE section 14: the first full run on `main` with `t1-main-status` at exit 0, the first docs-only push, the first merged docs-only PR, two close pushes, the first fork PR, and a manual dispatch of `t1-macos.yml`. No risk above counts them as coverage.

## Integration Risks

- **Shared base logic (R-05):** `t1-scope` and `negative-proof-scope` disagree on purpose about an empty diff and a dispatch on `main`. A tidy-up that merges the policies breaks one of them.
- **Classifier in two workflows:** `t1-jobs.yml` and `t1-macos.yml` each run it. Both need `fetch-depth: 0` and the same three variables. If they differ, T1 runs while macOS skips.
- **Allowlist with three readers:** `t1-scope.sh`, `t1-range.sh` and `noncode-prune.sh` share the parser `read_noncode_patterns`. All three must call it, not copy it (R-03, scenario 6). The prune also runs on macOS bash 3.2 and on Windows.
- **Moved functions:** `select` and `classifyJobs` move to `t1-runs.js`; existing evidence tests must pass through the re-export.
- **Job output chain:** `rust-cache-hit`, then `build` output, `needs`, and `t1-gates.json`. A broken link reads unknown, never warm.

## Edge Cases

- Diff that only deletes allowlisted files, or changes only a symlink or submodule entry.
- File names that are not valid UTF-8, or that begin with `:` or `-`.
- Branch already merged into `main` (empty diff), and two unrelated histories.
- Re-running only failed jobs: scope outputs persist and artifacts are overwritten.
- Force-push to `main`: `before` is not an ancestor, so code.
- A HEAD with more than 30 jobs, or outside the newest 100 listed runs.
- Two macOS jobs competing on `main`: one unassigned must not affect the other's record.

## Security Risks

| Input | Possible damage | Blast radius | Required check |
|---|---|---|---|
| Changed file names (fork-controlled) | Forged output or marker, log injection | False green on one PR; token is read-only, no secrets | R-20 |
| `noncode-paths.txt` edited in a PR | Cannot exempt its own PR; after merge, a bad line affects every later PR | All of T1 | R-03, R-04 |
| CI scripts edited in a PR | The PR runs its own classifier and verdict | One PR, and `main` once merged | Cannot be prevented in the repository; accepted (D-033). `CI machinery` line and merge call-out, R-04 |
| Allowlist patterns used for deletion | Deletes work-tree files, including tests | CI checkout only | Guard on `CI=true` and `GITHUB_ACTIONS=true` (D-057), `CODE_ROOTS` check, R-04, R-10 |
| Artifacts read by local readers | Misleading JSON in agent output | The reader's decision | Validate fields, escape output, cross-check with the job list (R-07) |

No path traversal is expected in the prune, because it acts only on `git ls-files` results. Confirm it does not follow symlinks.

## Failure Modes

| Failure | Required behaviour |
|---|---|
| Allowlist invalid or matching a code root, at prune time | Exit 2, nothing deleted, every pruning job red |
| Classification error | `code=true`, reason logged, scope job succeeds |
| Scope job crashes | Verdict red, cause named, no gate runs |
| Guard tool error | Verdict red |
| `gh` missing, unauthenticated or rate-limited | Readers exit 2, never 0 or 3 |
| `t1-gates.json` missing or malformed | Skip not proven, so not exit 3 |
| macOS job never assigned | T1 unaffected; reported as missing |
| macOS reporter did not run | Reads as missing |
| macOS leg reaches its 270 s deadline | Running files named, unstarted files listed, next Node version still runs |
| `t1-main-status` cannot fetch `origin/main` | Exit 2 |
| Test file hangs | Killed at 180 s, named, job red |
| Seed unreachable after 5 builds in total, initial + 4 rebuilds (3 or 4 points) | Test fails, naming the seed and #1099 |
| Seed lost in a 2-point fixture | Test fails on the first build |
| Seed loss rate at 2.0% or more | `rust-test` fails |
| CI machinery state cannot be determined | `unknown, treat as changed`; exit code unaffected |

## Scope Risk Traceability

| Scope Risk | Architecture Risk | Resolution |
|-----------|------------------|------------|
| SR-01 | R-02 | Closed verdict table |
| SR-02 | R-03 | One git `glob` semantic and one strict file format (ADR-002 #6101) |
| SR-03 | R-08 | Separate workflow; proven with an unassigned job |
| SR-04 | R-18 | Each version stops itself; limits fit the job limit (ADR-001 #6094, ADR-007 #6086) |
| SR-05 | R-19 | Machine-recorded cache class; scope time measured |
| SR-06 | R-10 | Allowlisted files pruned before every gate |
| SR-07 | — | Accepted: harnesses are outside the workspace and T1 |
| SR-08 | — | Accepted: residual list in the specification |
| SR-09 | R-17 | One owner and order for shared files |
| SR-10 | R-01, R-23, R-24 | Stand-in main; no override in the product |
| SR-11 | R-17, R-01 | Capture step after the first push; synthetic fixtures labelled |
| SR-12 | R-07 | Six files to edit; wording approved as written (D-032, D-033, D-042) |
| SR-13 | R-07 | Base comparison |
| SR-14 | R-11 | Before and after case table |
| SR-15 | R-12 | Refusal tests unmodified |
| SR-16 | R-05 | Fails safe; unproven until a real fork PR (E4) |
| SR-17 | R-09 | Guard runs with `if: always()`; verdict prints hits |
| SR-18 | R-06 | `t1-main-status` with a comparison up to the tip (ADR-006 #6088) |
| SR-19 | R-08 | Independent always-run reporter |
| SR-20 | R-05 | Per-caller policy, both tested |
| SR-21 | R-06 | Ships together with the gate |

## Coverage Summary

| Priority | Risk Count | Required Scenarios |
|----------|-----------|-------------------|
| Critical | 0 | 0 |
| High | 13 | 85 |
| Medium | 9 | 45 |
| Low | 3 | 12 |

The entry-point scenarios (E1-E13, plus AC-23) are additional. Some share a run with the risks above.

## Design Defects

| ID | Defect | Status | Tested by |
|---|---|---|---|
| DD-1 | `t1-main-status` could read green over a code commit with no run | Resolved: ADR-006 #6088, FR-22 | R-06 |
| DD-2 | An allowlist edit could exempt its own PR | Resolved for the allowlist: ADR-002 #6101, FR-01. **Residual accepted (D-033):** a rewritten classifier, prune or workflow; reported by the `CI machinery` line | R-04 |
| DD-3 | The specification counted `latency` as a gate job | Resolved: FR-14 and domain model; nan-025 ADR-010 #6078 unchanged | R-17 |
| DD-4 | macOS step limits exceeded the job limit | Resolved: ADR-001 #6094, ADR-007 #6086, FR-29 | R-18 |
| DD-5 | The allowlist file format was undefined | Resolved: ADR-002 #6101, FR-05 | R-03 |
| DD-6 | An allowlist line covering discovered tests could prune them while the gates stayed green | Resolved: ADR-002 #6101, ADR-003 #6099. The prune checks `CODE_ROOTS` first and exits 2 without deleting | R-04, scenarios 4-6 |
| DD-7 | The specification called the DD-2 residual accepted | Resolved: the human has since accepted the residual (D-033), and the specification cites that decision | R-04 |
| DD-8 | Step 6 pushed two commits, which would both finish under the old shared group too. The real loss needed a third push: 47463927702 was running, 47464149289 was waiting, and 47464759830 replaced it | Resolved: ADR-010 #6105, ARCHITECTURE section 14. Three overlapping pushes, with the later two finishing first | R-24, scenario 3 |
| DD-9 | The rule for repeating stale runs did not clearly cover the allowlist, registry, prune, guard or `justfile` | Resolved: ADR-010 #6105. The trigger is the `ALWAYS_CODE` list | R-24, scenario 1 |

W-2 (`ALIGNMENT-REPORT.md`) is resolved by D-036 and ADR-009 #6098, and tested by R-15.

## Knowledge Stewardship

- Queried: `context_briefing` and `context_search` for gate failures and CI risk patterns. #6031, #6039 and #4876 informed R-01, R-21 and R-13.
- Stored: nothing. The blank-pathspec trap has been seen in this feature only.
