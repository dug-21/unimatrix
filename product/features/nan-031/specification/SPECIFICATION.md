# Specification: nan-031 — T1 scope gate

Sources: `SCOPE.md` (approved), `DECISIONS.md` (binding), `SCOPE-RISK-ASSESSMENT.md`. "Bn" is SCOPE Background section n. GH #1080.
This document states required behaviour. Mechanisms belong to `architecture/ARCHITECTURE.md` and the ADRs in `architecture/ADR-INDEX.md`, with which it is aligned.

## Objective

Make T1, the only required check on `main`, run only what the change set and the supported platforms require. A non-code change goes green with a recorded reason and no gate jobs; any other change, or one that cannot be classified, runs the full graph. The #1092 causes of red are resolved or explicitly accepted, and neither a scope-skip nor missing macOS coverage can read as a pass.

## Domain Models

| Term | Meaning |
|---|---|
| **Change set** | All paths changed between the diff base and HEAD. For a branch, the cumulative branch diff, never the last push |
| **Diff base** | The commit the change set is computed against, chosen by event (FR-03) |
| **Allowlist** | The single checked-in list of non-code path patterns, in the format of FR-05. Anything unmatched is code |
| **Always-code paths** | `scripts/ci/**`, `.github/**` and `justfile`. Code whatever the allowlist says |
| **Non-code change** | A **non-empty** change set in which every path matches the allowlist |
| **Code change** | Every other change set, including empty and unclassifiable ones |
| **Classifier** | The logic that turns a change set into code or non-code, with base, reason and deciding paths. CI and local use share it |
| **Scope job** | The T1 job that runs the classifier and `one-method-guard`. It is not a gate job (D-010) |
| **Gate job** | A T1 job with registry mode `gating` or `warn`. Excludes the scope job, `t1-verdict`, the report-only job and the macOS job |
| **Report-only job** | `latency` on Linux and Windows. It follows the scope result but is not in the verdict's `needs`, so its result never affects the verdict (nan-025 ADR-010 #6078) |
| **Full run** | Any T1 run that is not a proven scope-skip. Runs that predate the gate, and runs whose scope job failed, count as full. A full run in which not every gate job ran is **incomplete** and never green |
| **Scope-skip** | A run in which the scope job succeeded, positively reported non-code, and every gate and report-only job was skipped for that reason. Not a pass |
| **Verdict** | The result of `t1 / t1-verdict` |
| **Evidence** | The output of `just t1-evidence` for HEAD |
| **Mode** | `local` (UDS or real local server binary) or `remote` (remote client). Declared per Node test file |
| **Mixed file** | A test file with both remote and local cases. Declared `remote`; its local cases keep per-case guards |
| **Platform declaration** | The one mapping of platform to supported modes, shared by client, tests and CI |
| **macOS job** | The one non-blocking macOS arm64 job (AC-15). It has its own workflow and its own classification, and is not part of the T1 run (ADR-001 #6094) |
| **Missing** | macOS coverage that was not obtained: unassigned, cancelled, no result for a leg, no run or no record. Under D-016 as written, also a job skipped for a non-code change, reported as `missing (not required: non-code change)` (D-028) |
| **Warm run** | A T1 run whose `build` job reports an exact build-cache key hit. A partial or absent restore is cold. No value is unknown and never counts as warm (ADR-008 #6077) |

Relationships: event → diff base → change set → classifier → scope result → gate and report-only jobs → verdict (gate jobs only) → evidence. The platform declaration constrains which modes each platform's jobs may run. The macOS job uses the same classifier but feeds neither verdict nor evidence.

## Functional Requirements

### A. Classification

- **FR-01** The classifier reports non-code only for a non-empty change set whose every path matches the allowlist. New or unknown paths are code. A change to an always-code path is code, decided before the allowlist is read, so a PR cannot exempt itself by editing the allowlist (ADR-002 #6101).
- **FR-02** The allowlist is exactly the B1 recommended list. Every path marked **code** in the B1 table classifies as code.
- **FR-03** The diff base is chosen per event:

| Event | Base | Result if the base is unusable |
|---|---|---|
| Push to a non-`main` branch (new, updated, force-pushed) | Merge-base of `origin/main` and HEAD | code |
| Fork PR | Same, on the PR merge commit | code |
| Push to `main` | `event.before`, which must exist and be an ancestor of HEAD | code |
| `workflow_dispatch`, any ref | None | always code |

- **FR-04** These all yield code: zero, missing or non-ancestor `before`; no `origin/main`; no merge-base; any git error; empty diff; an unreadable or empty allowlist; an allowlist with any invalid line.
- **FR-05** Pattern matching has one defined semantic in which a single-segment wildcard does not cross `/`. `product/*.md` must not match `product/test/infra-001/USAGE-PROTOCOL.md`. (SR-02) The allowlist file has one format, read the same way by every consumer:
  - A trailing CR and surrounding whitespace are stripped. Blank lines and lines starting with `#` are skipped. Trailing comments are not supported.
  - Valid lines are only `<dir>/**`, `<dir>/*.md` and an exact path ending in `.md`. `<dir>` is one or more literal segments of `A-Z a-z 0-9 . _ -`, never `.` or `..`.
  - Any other line, such as `**`, `.`, `**/*.md`, a bare directory or a line containing `:`, makes the whole file invalid. The result is code, and the line number is logged.
- **FR-06** A rename or move counts as both a deletion and an addition, so moving a file out of a code path is code. Filenames with spaces, quotes, newlines or non-ASCII characters classify correctly.
- **FR-07** Each classification logs the base, the reason and the deciding paths.
- **FR-08** `just t1-scope` run locally gives the same result as CI for the same commits, or fails safe to code.
- **FR-09** Base-selection logic shared with `negative-proof-scope.sh` exists once. The two callers' different policies for an empty diff and for dispatch on `main` are explicit. `negative-proof` scoping is otherwise unchanged, with one fail-safe exception: a `before` that is not an ancestor of HEAD now runs the proof (D-030, confirmed in D-043; nan-025 ADR-011 #6081). (SR-20)
- **FR-10** No input, label, variable or commit text can override the diff base or force a non-code result. The commit-range comparison behind FR-22 takes explicit SHAs, but no recipe or workflow exposes it and it never feeds the scope gate. A PR that rewrites the classifier or a workflow can still make itself green, and no in-repo check can stop it. The human accepted that residual (D-033); the merge decision is the control, informed by FR-37. (SR-10)
- **FR-11** The allowlist is protected against decay. A gate job that needs an allowlisted file by name fails in the PR that introduces the read. Files found by discovery, such as test suites, can vanish without a failure; the control for them is R-04 scenario 4 in `RISK-TEST-STRATEGY.md`: the real allowlist matches no tracked file under the code roots. `noncode-prune.sh` makes the same check before it deletes anything: if the allowlist matches a tracked file under `CODE_ROOTS`, it deletes nothing, names the files and exits 2 (ADR-003 #6099; ARCHITECTURE sections 4, 11, 14). (SR-06)

### B. Gate execution, guard and verdict

- **FR-12** On non-code, no gate job and no report-only job runs. On code, every gate job and the report-only job run, as re-scoped by sections D and E, provided the scope job succeeded (FR-13).
- **FR-13** `one-method-guard` runs on every T1 run, including when classification itself errors. A violation fails the scope job, so the verdict is red and no gate job runs, on code changes too (D-031, ADR-002 #6101). The verdict output names the file and line. (SR-17)
- **FR-14** `t1-verdict` always reports. Its outcome follows this closed table; any combination not listed fails. (SR-01)

| Scope job result | Scope output | Gate jobs (`gating` and `warn`) | Verdict |
|---|---|---|---|
| success | code | all success | pass, full run |
| success | non-code | all skipped | pass, scope-skip with recorded reason |
| success | code | any not success | **fail** |
| success | non-code | any not skipped | **fail** |
| success | absent or unknown value | any | **fail** |
| failure, cancelled or skipped | any | any | **fail** |

  The other nan-025 ADR-010 (#6078) rules still apply, including exit 2 when the jobs seen differ from the registry. The report-only and macOS jobs are outside this table: `latency` failing does not change the verdict. If `latency` runs on a non-code change, the verdict cannot see it, but the run is not a proven scope-skip: `t1-evidence` exits 1 and `t1-main-status` reports `incomplete`.
- **FR-15** An unclassifiable diff (FR-04) is a successful scope job reporting code, so the graph runs. A scope job that crashes or fails is red. The two must not be conflated.
- **FR-16** The machine-readable verdict record (`t1-gates.json`) and the human-readable run summary state whether the run was full or a scope-skip and, for a scope-skip, the base and reason. On a scope-skipped `main` push, the summary says the result is not the state of `main` and points to FR-22.
- **FR-17** Every pushed `main` SHA gets its own completed T1 result. A later push neither cancels nor displaces an earlier running or pending one.

### C. Evidence and the state of `main`

- **FR-18** `just t1-evidence` reports a scope-skipped run with the marker `SCOPE-SKIP` and exit code 3, distinct from 0 (pass/warn), 1 (fail) and 2 (error) (D-024, nan-025 ADR-010 #6078). `t1-verdict` prints the same marker but exits 0, because it is the required check.
- **FR-19** For a scope-skipped run, `t1-evidence` re-classifies HEAD locally. If the local result is code, or the local base differs from the one CI recorded, it exits 1 with a reason naming the deciding paths or both bases. A scope-skipped `main` push also exits 1 and points to FR-22, because its base cannot be reproduced locally. (SR-13)
- **FR-20** For a code HEAD, `t1-evidence` passes only for a full green run at that SHA.
- **FR-21** ARCHITECTURE lists every consumer of the T1 exit contract and how each handles the new code. No consumer may treat it as a pass for a code change. The process text edits (C-06) land in the same change as the code. (SR-12)
- **FR-22** `just t1-main-status` answers "is `main` green?" from the newest **full** run on `main`. It identifies the run and SHA and never falls back to an older run to report green. (SR-18, SR-21, ADR-006 #6088) It reports green only if all of these hold:
  - that run completed successfully and every gate job ran and succeeded;
  - the tip of `main` has a run;
  - the run's SHA is an ancestor of the tip, and no code changed between them, judged by the classifier's rules and the tip's allowlist. An empty comparison is accepted here, unlike in FR-04, because the tip then has the tested content.

  Otherwise it is not green and names the state: `running` (including queued), `cancelled`, `failed`, `incomplete`, `none`, `no-run-on-tip`, `untested-code` (naming commits and paths) or `not-ancestor`. A tool error, including a failed fetch, exits 2 and is never green. Dispatching T1 on `main` is the way to clear untested code.
- **FR-23** FR-22 ships in the same change as FR-12.
- **FR-37** `just t1-evidence` always prints exactly one CI machinery line, on pass, fail and scope-skip alike, and also when HEAD has no run. (D-033, nan-025 ADR-014 #6103)
  - `CI machinery changed (<n> files): <names>` when the diff from the merge-base with `origin/main` to HEAD touches an always-code path. Additions, deletions and both sides of a rename count. Names are escaped and capped at 20; the total is always shown.
  - `CI machinery unchanged` when it touches none.
  - `CI machinery unknown, treat as changed: <reason>` on a git error, a missing `origin/main`, or a HEAD already on `main`.
  - The line never changes the exit code. The path list is the classifier's own always-code list, defined once.
- **FR-38** The merge recommendation calls out any CI machinery change. The PR can edit `t1-evidence` itself, so the recommendation repeats the check with a plain `git diff` that runs no code from the PR. A missing or `unknown` line counts as changed. (D-033)

### D. Platform modes

- **FR-24** One platform declaration drives the client's local-mode refusal, the test helpers and CI's check of its platform matrix. A test fails if any of them diverges. `lib/shim-entry.js` keeps a literal check, because it may load only Node builtins; a test holds it equal to the declaration on every platform (ADR-004 #6071).
- **FR-25** Client-visible refusal behaviour and text on macOS and Windows are unchanged, as is remote mode. (SR-15)
- **FR-26** Every Node test file declares `local` or `remote`. A missing, invalid or contradicted declaration fails a required check that names the file. No `local` file runs on macOS or Windows. Mixed files are `remote`, with per-case guards driven by the declaration. Loading `transport-uds` alone does not make a file local (B7); a `remote` file that uses a local-only primitive needs a reasoned exception entry, and a stale entry fails (ADR-005 #6072).

  Classification follows the behaviour a test proves, not its entry point. Delivery records before/after case counts per platform and justifies every case no longer run there. (SR-14, #5971)

### E. macOS arm64

- **FR-27** All macOS T1 work, including `latency`, runs in one arm64 `macos-latest` job: remote set only, on every Node version the macOS cells use today. It runs only for code changes. It starts on the same pushes and fork PRs as T1; a manual dispatch of T1 does not start it, so it has its own dispatch.
- **FR-28** In every state of that job (queued, never assigned, cancelled, failed, running), verdict and evidence reach the same result at the same point as if it did not exist.
- **FR-29** Each Node version is bounded separately and has its own result. Every version is attempted even if several, or all, of them hang: the step limits add up to no more than the job limit. A hang may cost the remaining suites of its own version, which are reported as not run, but never another version (ADR-001 #6094). (SR-04)
- **FR-30** macOS coverage is reported in a run summary as passed, failed or missing, per Node version where known, and is readable with `just t1-macos-status`. Reporting does not depend on the macOS job having started. A run still going reads as pending. A reporter that did not run, or left no record, reads as missing. A cancelled, unassigned or skipped job is missing even if a leg had already failed; the failed legs are still listed. In a job that finished, any failed leg means failed; otherwise any leg that did not run means missing. None of these reads as passed. On a non-code change the report says `missing (not required: non-code change)` (D-028). (SR-19)
- **FR-31** Each reported outcome is recorded with at least the SHA, event, macOS run ID and attempt, timestamp, scope result, outcome, and result per Node version and suite, so that nan-029 can compute a completion rate and detect lapses without reading logs. The T1 run ID is not available to the macOS workflow; the record joins to the T1 run by SHA and event (ADR-001 #6094). The scope field lets nan-029 leave non-code runs out of its rate. (D-019)
- **FR-32** ARCHITECTURE evaluates paid arm64 runners: availability evidence, cost per run, expected monthly cost. The design works without them. Done in ARCHITECTURE section 10. Not adopted now; revisit with nan-027 #1066 (D-034). (D-020)

### F. Reliability

- **FR-33** Both carry-ins are applied as-is: the `taiki-e/install-action` v2.90.19 pin and the `state.test.js` clock pin (the test change only from commit `0f96ff57`). (D-002)
- **FR-34** No UDS success-path test depends on the real 40 ms deadline, including tests that spawn the client as a child process. Timeout tests keep the real constant, and `TIMEOUT_MS` does not change.
- **FR-35** Each `pipeline_e2e` test that depends on a specific vector-search hit, including those in #1097, asserts in setup that every expected seed is reachable, or passes ≥1,000 stress repetitions. The design does both (ADR-009 #6098). Setup may rebuild the fixture, with at most 5 builds in total (the first plus 4 rebuilds, D-038), so a separate check keeps rebuilds from hiding a regression (D-036):
  - For each fixture that setup may rebuild, a `rust-test` test makes 10,000 fresh index builds and counts those that lose an allowed entry. It fails at 200 or more (2.0%); the known baseline is about 0.7%. The design covers the three rebuilt fixtures: `retains_terminal_active_head` (3 points), `superseded_but_active_is_retained` (3 points) and the shared A, B, X, Y fixture (4 points). 2-point fixtures get one build and no rebuild, so a lost seed fails at once.
  - In CI, a missing model fails the test instead of skipping it.
  - The limit is never raised to turn a red run green.
  - It uses existing public functions only; there is no production hook.
- **FR-36** Every T1 and macOS job has an explicit execution timeout. A Node test file that runs longer than 180 s is killed and named in the log. On macOS, each Node version's test leg also stops itself after 270 s, naming the files still running and those never started (ADR-007 #6086).

## Non-Functional Requirements

- **NFR-01 Duration** ≤15 min from run start to `t1-verdict` completion on a warm code run that includes `negative-proof`. Cold runs are recorded separately and not judged against the budget (D-026).
- **NFR-02 Scope overhead** Scope-job duration is measured on the first real run and reported with AC-12. Warm runs already take 11.7-12.8 min (B6), so about 2 min of slack covers it; ARCHITECTURE estimates 0.3-0.6 min.
- **NFR-03 Timeouts** Each job's limit is justified from observed durations and is ≤30 min (values in ARCHITECTURE section 8). Where one job holds several bounded steps, their limits add up to no more than the job limit. This bounds execution, not queue time.
- **NFR-04 Fail-safe** Any doubt in classification costs a full run, never a skip. Any doubt in the verdict, evidence, `main` state or macOS report reads as not passed.
- **NFR-05 Security** Fork runs keep a read-only token, no secrets and no `pull_request_target` (nan-025 ADR-003 #6080). Changed filenames are untrusted input: they are never evaluated, and cannot forge a marker or a job output.
- **NFR-06 Client** The client stays zero-dependency and within its existing size gate.
- **NFR-07 Compatibility** `t1 / t1-verdict` keeps its name and stays the only required check, with strict up-to-date on.

## Acceptance Criteria

IDs and meaning are SCOPE's. Every AC is proven before merge (D-040, D-041). Evidence stages:

- **L — local/selftest:** fixtures through `just` recipes.
- **R — real run before merge:** the feature branch or an ordinary canary, which always classify as code, or the stand-in main.
- **Stand-in main:** a never-merged branch, `canary/nan-031-main`: the feature tip plus one commit that changes only the name `main` to the branch's own name. Test branches cut from it differ by their own change alone, so skips and `main`-push behaviour run for real (ADR-010 #6105). "Step n" is a step in ARCHITECTURE section 14.

| AC | Criterion | Proof before merge | What the proof does not show |
|---|---|---|---|
| AC-01 | A docs/protocol/skill-only PR runs no gate jobs; the verdict succeeds with a recorded scope-skip reason; the PR is mergeable | L: classifier and verdict fixtures. R, stand-in main: a commit editing a doc, a protocol and a skill file runs only the scope and verdict jobs, and the verdict is green with its reason (step 3). On a draft PR from it to the real `main`, `gh pr checks --required` passes (step 3c) | An actual merge of such a PR. The draft PR also contains the feature, so it proves the required check, not the diff |
| AC-02 | Any change touching a codebase path runs the full graph (as re-scoped by AC-09). Exception: with a `one-method-guard` violation the scope job fails, no gates run and the verdict is red until it is fixed (D-031) | L; R: feature-branch run; the exception by the AC-19 canary | — |
| AC-03 | A mixed change runs the full graph, including a docs-only tip on a branch with code | L; R: docs-only tip commit on the feature branch | — |
| AC-04 | An unclassifiable diff runs the full graph; covers every FR-04 row | L: one fixture per FR-03 and FR-04 case. R: `workflow_dispatch` on the feature branch; on the stand-in main, a new branch with a zero `before` (step 1) and a branch with an empty diff (step 2) each run the full graph | Git errors, missing `origin/main`, no merge-base, a non-ancestor `before` and a bad allowlist on a real run: fixtures only |
| AC-05 | `t1-evidence` reports a scope-skip with a distinct marker and exit code (`SCOPE-SKIP`, 3); Gate 3c cannot cite one for a code change | L: scope-skip, code-HEAD, base-mismatch, `main`-push and `latency`-ran fixtures. R, stand-in main: exit 3 and the marker on a really skipped run (step 3a), which also becomes the skip fixture; exit 1 on a skipped push to the main branch (step 5) | A code HEAD citing a skip on a real run: a correct run cannot produce it, so fixtures only |
| AC-06 | The verdict fails on any gate skipped for another reason, including a failed scope job | L: every FR-14 row plus unlisted combinations, and `latency` failing on a code change leaves the verdict unchanged; R: canary with a failing scope job is red | — |
| AC-07 | `ci-selftest` covers the classifier by extending existing fixtures; every B1 code path is asserted as code | L: also one positive and one nested-path negative case per allowlist line where applicable; each always-code path, even when the allowlist covers it; each invalid allowlist form in FR-05 | — |
| AC-08 | A push to `main` follows the same scoping; a later push cannot displace a pending `main` run | L: `main`-push fixtures using `refs/heads/main`. R, stand-in main: a docs-only push is skipped through the real `event.before` (step 5); three separate overlapping pushes, a gate-breaking code commit and then two docs-only commits: both docs-only runs finish as green skips while the first still runs, none of the three is cancelled, and the first ends red (step 6). Start and finish times of all three runs are cited. If the first ends before the other two, the step proves nothing and is repeated; two pushes are not enough, because both would finish under the old shared group too | The literal name `main` in a live push run |
| AC-09 | No `local` suite runs on macOS or Windows; a mis-declared UDS suite fails the audit set | L: mis-declared fixture; R: executed-file lists from Windows cells, and from macOS if assigned | — |
| AC-10 | Every Node test file declares a mode; an undeclared file fails `ci-selftest` or the audit set | L: undeclared-file fixture, output names the file | — |
| AC-11 | Client refusal and CI matrix derive from the same declaration; a test fails if they diverge | L: divergence introduced on each side fails; existing refusal tests pass unmodified; `shim-entry.js` parity test | — |
| AC-12 | Warm code PR: T1 ≤15 min from run start to verdict, measured and cited in Gate 3c; cold runs recorded separately | R: run ID, timestamps, recorded cache state (exact key hit), scope-job time | — |
| AC-13 | #1051 closed as not applicable | Done 2026-12-23; confirm issue state | — |
| AC-14 | Both carry-ins applied; all gating Windows cells green on image `20261213.340.1` or later | R: run ID and image version from the job log | — |
| AC-15 | All macOS work in one arm64 job: remote set, every current Node version, after the scope gate. Queued, unassigned, cancelled or failed, it neither delays nor fails verdict or evidence | L: evidence fixtures per state; R: a real run whose macOS job was **never assigned** while verdict and evidence completed (a canary with an unsatisfiable runner label is acceptable). A failed macOS job: fixture, plus a real run if a runner is assigned | — |
| AC-16 | No UDS success-path test depends on the real 40 ms deadline; timeout tests keep the real constant | L: the exposed tests (10 per B5, plus the spawned-client suites in ARCHITECTURE section 8) pass with an injected stall ≥60 ms; timeout tests unchanged | — |
| AC-17 | `pipeline_e2e` tests that depend on a specific hit assert seed reachability in setup, or pass ≥1,000 repetitions each. If setup rebuilds the fixture, a check fails when the loss rate is well above the ~0.7% baseline (D-036) | L: list of affected tests with fixture, reachability check, repetition count and result, and rebuild count. Loss-rate check per rebuilt fixture: 10,000 builds, fewer than 200 losses; 199 passes and 200 fails; a build function that loses the seed in 5% of builds fails. R: the check runs in `rust-test` on the feature branch, not skipped, with its duration recorded | — |
| AC-18 | Every T1 job has an explicit timeout; a hung test fails in minutes and its log names the file | One-time Stage 3c commands, output pasted into `testing/RISK-COVERAGE-REPORT.md`: every job has a timeout; macOS step limits add up to no more than the job limit (D-046). L: the 270 s deadline names files. R: canary with a deliberately hung test file | A later removal of a timeout or step limit is not caught (accepted, D-046) |
| AC-19 | `one-method-guard` runs on docs-only changes; a violation turns the verdict red | L: guard and scope-error fixtures. R: ordinary canary with a violation is red; on the stand-in main, a docs-only commit with a retired form runs no gate, and the verdict is red and prints file and line (step 4) | — |
| AC-20 | Canaries with a broken MCP response and a broken install layout each turn the verdict red through the scope gate | R: one canary each; the expected gate is named before the push | — |
| AC-21 | `main` state comes from its newest full run; a red code push then a docs-only push reads red | L: fixtures for that sequence, for an untested code push followed by a docs-only push, and for each FR-22 state. R, stand-in main: `t1-main-status` exits 0 on a green full run (step 1), passes over a later skipped run and still names the full one (step 5), and exits 1 naming the red run after a red code push and a docs-only push (step 6) | That the real `main` is green. Untested code then docs on real runs: fixture only |
| AC-22 | A skipped, unassigned or cancelled macOS job is reported as missing, never passed; each outcome is recorded for nan-029 | L: fixtures per state, including reporter-did-not-run and cancelled-after-a-failed-leg; R: summary and record from the AC-15 runs. The non-code case is tested as `missing (not required: non-code change)` (D-028), and is seen in the real summary and record of a skipped run on the stand-in main (step 3b) | — |
| AC-23 | When a change touches `.github/**`, `scripts/ci/**` or `justfile`, `t1-evidence` prints a "CI machinery changed" line, and the merge recommendation calls it out (D-033) | L: git fixture repositories with one change under each path, a deletion, a rename out of `scripts/ci/`, near misses (`scripts/other.sh`, `docs/justfile`), no `origin/main`, and HEAD on `main`; 21 files; a file name with a newline and `T1-GATE` forges no marker; with a stub `gh`, the line appears when HEAD has no run and the exit code is the same with and without a machinery change. R: `t1-evidence` on the feature branch prints `changed`; on the stand-in main it prints `unchanged` (step 3a). The existing merge checklist verifies the call-out when this feature's recommendation is written (D-041) | — |

Notes:

1. **AC-21 is never proven by breaking the real `main`.** The red-then-docs sequence runs on the stand-in main. The untested-code sequence is proven by fixture only, and evidence must say so.
2. The macOS workflow and its reporter use no default-branch-only trigger, so AC-15 can be proven on a branch push before merge. Its manual dispatch is available only once the file is on `main` (follow-up validation).
3. **Fork PRs (E4, SR-16)** have never been observed. Delivery records the path as unproven unless a real fork PR run exists; the first one is follow-up validation. It fails safe to a full run either way.

### Evidence rules

- **ER-01** Gate 3c verifies each AC from its stated proof: fixture results and cited run IDs, never inference from configuration (#6031). It reports the limits in the last column as limits, not as passed. AC-23's call-out is not a Gate 3c item; the merge checklist verifies it.
- **ER-02** Run IDs with expected and observed markers are recorded in `testing/canary-evidence.md` before merge. If any always-code path (`scripts/ci/**`, `.github/**`, `justfile`) differs between the feature tip used for the stand-in and the merge candidate, the stand-in is rebuilt, the byte check is redone, and every step that file can affect is repeated. The only exception is the captured skip fixture. The evidence records which steps were repeated and why the others were not. (ADR-010 #6105)
- **ER-03** No diff-base override, test flag or alternate allowlist may be added to the product to produce this evidence. The stand-in main is allowed only under these conditions (ADR-010 #6105):
  - The main branch's name is a constant in four places, pinned to `main` by a `ci-selftest` case. No input, variable or file overrides it.
  - The substitution commit touches only those four places and the expected name in the pinning test. Evidence cites the check that nothing else differs from the feature tip, byte for byte.
  - It is never merged. Its one PR is a draft and is closed, and all stand-in branches are deleted.
- **ER-04** The full-run evidence fixture is captured from a real run after the graph changes, and the scope-skip fixture from the real skipped run in step 3a, both before merge (nan-025 ADR-014 #6103). Any hand-written fixture is labelled synthetic. (SR-11)
- **ER-05** Canaries follow #6039: one break per branch, expected marker written first, branch deleted afterwards.

### Follow-up validation (non-gating)

These need the code on the real `main`. They are not ACs, gate neither the merge nor the closing of the issue, and have no assigned owner (D-040, D-041).

- First full T1 run on `main`, and `just t1-main-status` exiting 0 there (D-006, SCOPE Goal 7).
- First docs-only push to `main`: skipped, and passed over by `t1-main-status`.
- First real docs-only PR merged on a skipped run.
- Overlapping pushes to `main` all finishing.
- First fork PR through `t1-pr.yml` (E4, SR-16).
- Manual dispatch of `t1-macos.yml`.

## User Workflows

| Entry | Actor and action | Observable outcome |
|---|---|---|
| E1 | Author pushes a non-code PR | No gate or report-only jobs; green verdict with scope-skip reason; mergeable |
| E2 | Author pushes any code, or a docs-only tip on a code branch | Full graph; verdict reflects it. With a guard violation: red, no gates (FR-13) |
| E3 | Author pushes docs with a retired command form | Red verdict naming file and line |
| E4 | Fork contributor opens a PR | As E1-E3 |
| E5 | Push or merge to `main` | Same scoping; own completed result per SHA |
| E6 | Maintainer dispatches T1 | Full T1 graph, whatever the diff; macOS is dispatched separately |
| E7 | Agent runs `just t1-evidence` on a code HEAD | Pass only for a full green run; not held by macOS |
| E8 | Agent runs `just t1-evidence` on a non-code HEAD | Scope-skip marker and exit code |
| E9 | Anyone runs `just t1-main-status` | FR-22 answer from the newest full run |
| E10 | Reader checks the run summary or `just t1-macos-status` | Passed, failed, missing or pending |
| E11 | Developer adds a test file with no mode or a wrong one | Required check fails and names the file |
| E12 | Client user runs local mode on macOS/Windows | Refused as today; remote unchanged |
| E13 | Developer runs `just t1-scope` | Same result as CI, or code |

## Constraints

- **C-01** No workflow-level `paths-ignore`; the required check must always report.
- **C-02** Job steps are `run: just <recipe>`, with no `${{` inside `run:`.
- **C-03** Workflow `needs`, `t1-registry.json`, the verdict and the evidence fixture change together. The delivery plan gives these shared files one owner and one order. (SR-09)
- **C-04** `check-test-count.js` baselines change only with a justification per file.
- **C-05** ADRs in `architecture/ADR-INDEX.md` are binding. The affected nan-025 ADRs are amended: #6064 → #6082, #6015 → #6078, #6048 → #6103, #6022 → #6080, #6047 → #6081.
- **C-06** Process text changes in six files, listed in ARCHITECTURE section 5: `.claude/skills/uni-zero-delivery/SKILL.md`, `.claude/agents/uni/uni-validator.md`, `.claude/agents/uni/uni-tester.md`, `.claude/protocols/uni/uni-delivery-protocol.md`, `.claude/protocols/uni/uni-bugfix-protocol.md` and `product/test/infra-001/USAGE-PROTOCOL.md`. The human approved the wording in ARCHITECTURE section 5 as written (D-032, D-033, D-042). They land in the same change as the code.
  - The merge-checklist lines `uni-zero-delivery/SKILL.md:42`, `uni-validator.md:149` and `uni-tester.md:158` are not edited. The human rejected those edits (D-040).
- **C-07** This feature's own PR always runs the full graph plus `negative-proof`.
- **C-08** Extend existing fixtures and helpers; no isolated scaffolding.
- **C-09** Same-repo PRs are assumed to target `main`; a PR to another base is still compared with `origin/main`.

### Accepted residual reds and gaps (SR-08)

Gate 3c cites these by ID rather than judging them in prose. A listing here does not waive a red run.

| Residual | Basis |
|---|---|
| C7 hang: cause unknown; bounded by AC-18 | #1098, D-025 |
| C8 runner-image drift between pushes | D-027, #1068 |
| `hnsw_rs` product defect; only test setup is fixed | D-009, #1099 |
| macOS arm64 may rarely get a runner; AC-15 may then deliver reporting, not coverage | D-015, D-019 |
| Executable research harnesses under `product/research/**` are outside T1 | SR-07; workspace members are `crates/*` only |
| Admins can merge past a red verdict | #6049 |
| A PR that rewrites the classifier or a workflow can make itself green; the human merge decision is the control, informed by AC-23 | D-033; ADR-002 #6101 |
| `compat-matrix` and `headless-smoke` skip themselves in every T1 gate today | D-035, nan-026 #1065 |

## Dependencies

- **CI:** `.github/workflows/{t1,t1-pr,t1-jobs,t1-macos}.yml`, `.github/actions/t1-provision`, `justfile`, `scripts/ci/` (registry, verdict, evidence, `negative-proof-scope.sh`, `one-method-guard`, selftests).
- **Client:** `packages/unimatrix` (`bin/`, `lib/`, `test/`) and the OpenCode plugin tests.
- **Rust:** `pipeline_e2e` tests only: setup, and the file split required by the size limit (ARCHITECTURE section 12).
- **External:** GitHub Actions and hosted runners, `gh`, `taiki-e/install-action` v2.90.19.
- **Issues:** #1068 must record coverage tracking (D-019) and image drift (D-027). Related: #1065, #1066, #1067, #1084, #1092, #1097, #1098, #1099.

## NOT in scope

- linux-arm64 pre-tag build/test; moving the macOS/Windows matrix to T2 (#1066).
- Per-gate path scoping for mixed changes.
- Extending Windows to the `package` or `opencode-plugin` sets.
- Changes to `release.yml`, `TIMEOUT_MS` or the production vector index.
- Scheduled image-drift detection, or computing the macOS completion rate and alerting on it (#1068). This feature only records the data.
- Fixing the `hnsw_rs` defect (#1099) or identifying the C7 cause (#1098).
- Fixing drift between `.claude/skills/**` and the packaged copies (D-035, #1067).
- Paid arm64 runners: not now (D-034, #1066).
- Preventing a PR from turning its own check green, changing branch protection, or a scheduled post-merge check (D-033).
- Giving `compat-matrix` and `headless-smoke` a server binary in T1 (D-035, #1065).

## Open Questions

None open. Closed:

| ID | Question | Resolution |
|---|---|---|
| OQ-A | Is a macOS job skipped on a docs-only run "missing" or a distinct state? | Missing, worded `missing (not required: non-code change)`; no separate state (D-028) |
| OQ-B | Adopt paid arm64 runners? | Not now; revisit with nan-027 #1066 (D-034) |
| OQ-C | Who owns the post-merge evidence, and does the issue stay open? | Neither applies: no AC has a post-merge part, and the issue closes on merge as normal. Later observations are follow-up validation (D-041, reversing D-029) |
| OQ-D | On a code change with a guard violation, must the gates still run? | No. The scope job fails, no gate runs, the verdict is red (FR-13, D-031, ADR-002 #6101) |
| OQ-E | How does `t1-evidence` re-classify when HEAD is on `main`? | It does not. A scope-skipped `main` push exits 1 and points to `just t1-main-status` (FR-19, nan-025 ADR-014 #6103) |
| OQ-F | Change three merge-checklist lines to allow pending AC parts? | Rejected; the lines stay as they are (D-040, C-06) |
