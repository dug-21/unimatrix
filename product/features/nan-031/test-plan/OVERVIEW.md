# nan-031 Test Plan Overview

Sources: RISK-TEST-STRATEGY.md, ACCEPTANCE-MAP.md, ARCHITECTURE.md, SPECIFICATION.md, DECISIONS.md (D-001..D-047 binding), nan-031 ADRs #6094 #6101 #6099 #6071 #6072 #6088 #6086 #6077 #6098 #6105 and nan-025 ADRs #6078 #6080 #6081 #6082 #6103.

## Evidence classes

| Class | Meaning | Where |
|---|---|---|
| **L** | Fixture: `just ci-selftest` (`scripts/ci/test/`), Node client suites, or `just rust-test` | HEAD, locally and in T1 |
| **CHK** | One-time command at Stage 3c, command and output pasted into RISK-COVERAGE-REPORT.md | devcontainer |
| **R** | Real run on the feature branch, run ID cited | GitHub |
| **CAN** | Ordinary canary, one break per branch | GitHub |
| **STEP n** | Stand-in main step | GitHub |
| **REV** | Text or diff review | Gate 3b/3c |

Rules:
- Reading YAML never discharges R, CAN or STEP (ER-01, #6031). A fixture never discharges them either.
- Limits in ACCEPTANCE-MAP are reported as limits, never as passed.
- Assert exit code **and** marker together, through the `just` recipe for at least one case per exit code.
- Every new check has a case that shows it can fail.

## Test infrastructure (extend, do not duplicate)

| Asset | Change |
|---|---|
| `scripts/ci/test/scope.test.js` | Its `git`, `write`, `fixture`, `commit` helpers move to `scripts/ci/test-support/git-fixture.js`, used by scope, prune, machinery, evidence, main-status and macOS tests. It sits outside `test/` because `node --test <dir>` runs every `.js` file below that directory |
| `verdict.test.js`, `evidence.test.js`, `guard.test.js` | Extended. `stubGh` moves to `test-support/gh-stub.js` and gains artifact download, several workflows and a hang mode |
| New `prune.test.js`, `machinery.test.js`, `main-status.test.js`, `macos.test.js`, `registry.test.js` in `scripts/ci/test/` | One per new script; all use the shared helpers |
| `packages/unimatrix/test/helpers/*` | `suite-modes.js`, `uds-clock.js`; `linux-local.js` extended |
| `crates/unimatrix-server/tests/pipeline_common/mod.rs` | Shared by the three pipeline test files |

Fixture traps, binding on Stage 3b:
1. **Scrub the environment** in every fixture run: `CI`, `GITHUB_ACTIONS`, `GITHUB_OUTPUT`, `GITHUB_STEP_SUMMARY`, `GITHUB_ENV`, `T1_EVENT`, `T1_REF`, `T1_BEFORE`, `NP_*`, `T1_OUT`, `T1_REGISTRY`, `T1_EVIDENCE_FORK`, `T1_DEADLINE_EPOCH_MS`. `ci-selftest` itself runs with `CI=true`.
2. **Prune tests run only in a temp repository.** With `CI=true` and `GITHUB_ACTIONS=true` in the real one they delete 13,000 files. The helper refuses a cwd inside this repository.
3. **`ci-selftest` runs pruned.** No selftest may read `.claude/**`, `product/features/**` or another allowlisted file. The six-file text check is therefore CHK, not a selftest. `git ls-files` still lists pruned files.
4. **The main-branch name comes from the constants**, including the `refs/remotes/origin/<name>` ref in fixtures. A hard-coded `main` makes `ci-selftest` red on the stand-in (R-23 s4).
5. **Nested `node --test`**: `NODE_TEST_CONTEXT` must not reach the child. Newer Node versions can skip nested runs and exit 0. Each runner test file includes a failing-file control.
6. Scripts resolve the repository from their own location. Whole-command tests that need a non-code HEAD copy `scripts/ci` and `justfile` into the fixture repository and run the copy.
7. **Fixture swap is data-only.** Replacing the synthetic skip fixture with the captured one must change one JSON file and no test code. Any other file under `scripts/ci/**` triggers a stand-in rebuild (DD-9). The fixture carries its own `synthetic` flag, and tests read run ID, SHA and base from it.

## Risk-to-test mapping

| Risk | Priority | Component plans | Key evidence |
|---|---|---|---|
| R-01 | High | this file, run-readers | STEP 3, 3a, 3c; `canary-evidence.md` review |
| R-02 | High | verdict-contract | VC-01..08; CAN-4 |
| R-03 | High | scope-classifier, provisioning | SC-20..26, PR-06 |
| R-04 | Medium | scope-classifier, provisioning, run-readers | SC-15..18, PR-03..05, RR-30..37 |
| R-05 | High | scope-classifier | SC-01..14; R docs-only tip; STEP 1, 2, 5 |
| R-06 | High | run-readers | RR-40..55; STEP 1, 5, 6 |
| R-07 | High | run-readers | RR-01..16 with the fork cases RR-07a..c; RR-60..63 (consumers); STEP 3a, 5 |
| R-08 | High | macos-workflow | MW-01..17; CAN-6; STEP 3b |
| R-09 | High | verdict-contract, workflow-graph | VC-10..14, WG-08; CAN-3; STEP 4 |
| R-10 | Medium | provisioning | PR-01..09; first real run |
| R-11 | High | suite-modes-runner | SM-01..12; Windows logs |
| R-12 | Medium | platform-declaration | PD-01..08 |
| R-13 | High | suite-modes-runner | RN-01..14; CAN-5 |
| R-14 | Medium | uds-test-clock | UC-01..09 |
| R-15 | Medium | pipeline-e2e-setup | PE-01..11 |
| R-16 | Low | pipeline-e2e-setup | PE-12, PE-13 |
| R-17 | High | workflow-graph, verdict-contract, run-readers | WG-01..04, VC-07, RR-08, RR-46 |
| R-18 | Low | macos-workflow, suite-modes-runner | MW-20..27, RN-07..09. Scenario 5 is partly a reported limit |
| R-19 | Medium | verdict-contract, workflow-graph | VC-15, WG-12, WG-13 |
| R-20 | Medium | scope-classifier, verdict-contract, run-readers | SC-30..32a, VC-13, RR-35, MW-14 |
| R-21 | Medium | this file | CAN-1, CAN-2 |
| R-22 | Medium | macos-workflow | MW-10..13 |
| R-23, R-24, R-25 | High, High, Low | workflow-graph and this file | WG-05..07; byte check, freshness, cleanup |

Carry-in C11 (AC-14) has its own plan. Accepted residuals (brief) are cited by ID.

Cross-component dependencies: C7 before C8 and `registry.test.js`; C1 before C4 (`t1-range.sh`, local `t1-scope`) and C6 (parser, `CODE_ROOTS`); the C8 deadline before C5; C2, C3, registry and fixtures have one owner. A Node case moved between files needs a justified `check-test-count.js` baseline edit.

## Integration harness plan (infra-001)

The feature changes no server tool, schema, scoring or storage code, so nothing new is visible through MCP.

| Question | Answer |
|---|---|
| Suites to run | `just infra-smoke` (mandatory). No feature suite applies: `tools`, `lifecycle` and the others exercise code this feature does not touch |
| Also mandatory | `bash product/test/infra-002/check-workspace-link-smoke.sh`, because Rust integration-test binaries are added (#878) |
| How infra-001 is affected | It runs in a pruned tree in T1 (R-10). Its collected and passed counts must equal the unpruned baseline |
| New infra-001 tests | None. The boundaries here are GitHub and the installed Node CLI, covered by STEP, CAN and `wiring-e2e` |
| Failures | USAGE-PROTOCOL triage. An unrelated failure needs an issue and the quarantine procedure, never prose |

## Baselines to record before Stage 3b changes anything

- Case names and counts per Node file on Linux, and per Windows cell from a recent real run (AC-09, SR-14).
- `cargo nextest list` names for `pipeline_e2e` (R-16).
- Test counts of `rust-test`, `infra-smoke`, `negative-proof` and the Windows cells, unpruned (R-10).

## Feature-branch runs (R)

| ID | Action | Expected | AC |
|---|---|---|---|
| FB-1 | First push | Full graph; every registry cell maps to one job; likely cold, recorded separately; pruned counts non-zero | 02, 09, 14 |
| FB-2 | Commit the captured full-run fixture, push | Warm (`cache-hit` true), includes `negative-proof`, at most 15 min from run start to verdict completion | 12 |
| FB-3 | Push a docs-only tip | Full graph; log shows the merge-base and code paths | 03 |
| FB-4 | `gh workflow run t1.yml --ref feature/nan-031` | Full graph, reason names the dispatch | 04 |
| FB-5 | `just t1-evidence` on HEAD | Exit 0; `CI machinery changed (n files)`; macOS line informational | 05, 23 |
| FB-6 | `just t1-main-status` from the feature branch, before merge | Not green, exit 1; state named (today's `main` is red) | 21 |
| FB-7 | `just t1-scope` locally at FB-1's SHA | Same base and `code` as the CI log | 04 |

A warm run needs an exact key hit, so FB-2 must not change `Cargo.lock`. FB-3 can be the warm run if FB-2 is not.

## Ordinary canaries (CAN)

One break per branch, cut from a feature SHA whose own T1 is green; cite that run. Write the expected marker in `testing/canary-evidence.md` **before** pushing. Delete the branch afterwards. A branch cut from the feature contains its CI changes, so `negative-proof` runs on every one.

| ID | Branch | Break | Expected | AC |
|---|---|---|---|---|
| CAN-1 | `canary/nan-031-01-mcp-response` | `context_status` returns an internal error (as nan-025 canary 16, but rustfmt-clean) | scope `code=true`; `T1-GATE infra-smoke FAIL`, failed + error at least 1; `negative-proof ERROR` via its control; verdict red naming `infra-smoke` | 20 |
| CAN-2 | `canary/nan-031-02-install-layout` | `install-store.js` writes a second credstore-shaped directory (as nan-025 canary 15) | `T1-GATE init-temp-home FAIL`; `negative-proof ERROR` via its control; verdict red. Other Node cells may be red; list them | 20 |
| CAN-3 | `canary/nan-031-03-retired-form` | A retired command form in a scanned file | scope fails, every gate skipped, verdict red **printing `file:line`** | 02, 19 |
| CAN-4 | `canary/nan-031-04-scope-crash` | `t1-scope.sh` exits non-zero at the top | Guard step still ran; all gates skipped; verdict `FAIL` naming scope, not SCOPE-SKIP | 06 |
| CAN-5 | `canary/nan-031-05-hung-file` | A `remote` file in `test/hook-client/` with a mode line and one `it()` that never ends (without them it fails for the wrong reason) | `TIMEOUT <file> after 180 s` on Linux and Windows; other files still run; cells red in minutes | 18 |
| CAN-6 | `canary/nan-031-06-macos-unassigned` | `runs-on` of `macos-remote` set to a label that cannot be satisfied | T1 completes and `just t1-evidence` exits 0 **while the job is queued** (cite both timestamps); `t1-macos-status` says `pending`. Then cancel: summary and record say `missing`, reader exits 1 | 15, 22 |

Classify an unexpected red before accepting it: defect, expectation change (register entry), or unrelated flake (listed, quarantine procedure). If a real arm64 runner is assigned on any run, also record leg durations against 270 s, provisioning against 1 min, and the executed-file list.

## Stand-in main (STEP)

Procedure and expected results: IMPLEMENTATION-BRIEF, Stand-in Main. This table adds what to capture and what the unfixed behaviour would have shown (R-24).

| Step | Capture | Unfixed behaviour would show |
|---|---|---|
| 0 | Both SHAs; `git diff --name-only <tip> <S>` = exactly five files; each file with the name replaced back is byte-identical (`cmp`). `just ci-selftest` green on S before pushing | A sixth file, or a red selftest from a hard-coded `main` |
| 1 | Run ID, job list, base reason (zero `before`); `t1-main-status` exit 0 with run and SHA | — |
| 2 | Run ID; reason `empty diff`; full job list | Green skip on an empty diff |
| 3 | Job list: only `scope` and `t1-verdict` executed; `t1-gates.json` `outcome=scope-skip` with base and reason; summary text | Full run |
| 3a | Exit code 3, marker, `CI machinery unchanged`; save job list, run row and manifest as the skip fixture | Exit 1 with missing cells |
| 3b | Summary text; downloaded record; `t1-macos-status` exits 3 with `outcome=missing` | No record |
| 3c | `gh pr checks --required` exit 0 and output; PR is a draft, titled as a canary, no closing keyword, closed unmerged | — |
| 4 | No gate ran; verdict log has `file:line`. Use a file both scanned and allowlisted, such as one under `.claude/rules/` | Green skip |
| 5 | Reason names `event.before`; `t1-main-status` exit 0, names step 1's run, `newer_skipped=1`; `t1-evidence` exit 1 pointing to it. HEAD is on the main branch, so its machinery line reads `unknown` | Full run (merge-base with itself is empty) |
| 6 | Start and finish times of A, B and C; none cancelled; B and C end first; A red at the named gate; `t1-main-status` exit 1 naming A; macOS runs of B and C uncancelled | B waits, C cancels B |
| 7 | `git ls-remote --heads origin 'canary/*'` empty | — |

- A breaks `rust-fmt`, which leaves `build` and its consumers running for minutes. If A ends before B and C, repeat the step.
- Run readers from a checkout of the stand-in after fetching it. Record the branch and SHA they print. Match each run by workflow file, branch, event and SHA.
- **Freshness, last thing before Gate 3c:** `git diff --name-only <tip used for S> <merge candidate> -- scripts/ci .github justfile` lists only the captured skip fixture. Otherwise rebuild S and repeat the affected steps, recording which and why.
- **Before the recommendation:** all four places in feature HEAD say `main`, and the substitution commit is not an ancestor of HEAD (R-25).

## Stage 3c order

1. `just ci-pr`; link smoke; `just infra-smoke`; CHK items of every plan.
2. FB-1 to FB-7; commit the full-run fixture.
3. Canaries (parallel). Fix defects **before** building S.
4. Steps 0 to 7; commit the skip fixture; push; wait for T1; final `just t1-evidence`, `just t1-macos-status` and freshness check.
5. RISK-COVERAGE-REPORT.md. Any commit after the citation needs a new citation.

E4 (fork PR), including the fork scope-skip of D-047, is recorded as **unproven** unless a real fork PR run exists. AC-18's timeout and step-limit tables (WG-10, MW-26) are pasted into the report (D-046). AC-13: `gh issue view 1051 --json state` is `CLOSED`. AC-23's call-out belongs to the merge checklist, not Gate 3c.
