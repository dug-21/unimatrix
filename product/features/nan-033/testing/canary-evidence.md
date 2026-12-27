# Canary Evidence: nan-033

Script: `test-plan/c12-proof.md`. Expected markers are committed before each push; observed values are added afterwards. Branches approved: 6 (D-041). `main` is never a target of a stand-in or canary PR.

Common to all rows: a run is pinned by workflow file (`t1.yml`) and SHA. "Executed" and "skipped" count the entries of `gh api --paginate repos/{owner}/{repo}/actions/runs/<id>/jobs?filter=latest`. A skipped matrix job is one entry, so a shortened run lists 2 executed and 31 skipped.

## Part 1: this feature's PR (expected)

| Step | Push or action | Expected |
|---|---|---|
| P-1 | first push of the branch, draft PR open | `T1-GATE t1-carry PASS carried=false reason=...` (a reason about the earlier runs, no error); every gate runs; `T1-GATE t1-verdict PASS` |
| P-2 | docs-only commit | only `scope` and `t1-verdict` executed, 31 skipped; `T1-GATE t1-carry PASS carried=true {...}`; `T1-GATE t1-verdict CARRIED source=<P-1> attempt=<n> source_sha=<P-1 sha> sha=<HEAD>`; log, run summary and `t1-gates.json` (`outcome=carried`) name the same run; `one-method-guard PASS` |
| P-3 | second docs-only commit | `CARRIED source=<P-1>`, not P-2 |
| P-4 | `just t1-evidence` on P-3's HEAD | exit 0; `T1-GATE t1-evidence PASS run=<P-1> attempt=<n> sha=<P-1 sha> head=<HEAD> confirmed_by=<P-3> ci_machinery=changed`; every source cell; `CI machinery changed` |
| P-5a | re-run the job `t1-verdict` alone on P-3's run | `T1-GATE t1-verdict FAIL` with `scope result is from attempt 1; use "Re-run all jobs" or dispatch T1`; no gate ran; `just t1-evidence` non-zero |
| P-5b | "Re-run failed jobs" on the same run | the same red, same text |
| P-5c | "Re-run all jobs" | new lookup, `CARRIED`, `decided_attempt` = live attempt; `just t1-evidence` exit 0 |
| P-6 | dispatch T1 at the same HEAD | step `carry` skipped; every gate runs; `t1-verdict PASS`; `just t1-evidence` cites the dispatch with `run= attempt= sha= ci_machinery=` and no `confirmed_by` |
| P-7 | code commit: the captured shortened run as a fixture | `carried=false`; every gate runs; `t1-verdict PASS` |
| P-8 | one push of two commits, code below documents | `carried=false`; every gate runs; `t1-verdict PASS` |
| P-9 | Gate 3c on the final docs-only HEAD, by the validator | `just t1-evidence` exit 0, accepted by the D-032 wording |

## Part 2: stand-in main (expected)

S = `canary/nan-033-main`: feature tip plus one commit that replaces the branch name.

| Step | Push or action | Expected |
|---|---|---|
| S-0 | none | `git diff --name-only <tip> <S>` lists `change-base.sh`, `t1-runs.js`, `main-pin.test.js`, `t1.yml`, `t1-macos.yml` only; each byte-identical after the name is replaced back; `just ci-selftest` green on S |
| S-1 | push S | full, no lookup, `t1-verdict PASS`; `just t1-main-status` exit 0 naming it |
| S-2 | `canary/nan-033-pr1`: C1, a comment in a `crates/` source file; PR to S | full, `t1-verdict PASS` |
| S-3 G1 | retired command form in a `.claude/rules/` document | no gate runs; `t1-verdict FAIL` naming `one-method-guard: <file>:<line>` |
| S-3 F1 | the form removed | `CARRIED source=<S-2> source_sha=<C1>` although G1 is a newer red run |
| S-4 | `gh pr merge --rebase --delete-branch`, branch gone before the checkout step | on S's new tip only `scope` and `t1-verdict` executed; `fetching 1 commit(s) not in the clone: <C1>` or a list holding C1; `CARRIED source=<S-2> source_sha=<C1>` |
| S-5 | on a checkout of S's tip | `just t1-main-status` exit 0 and `just t1-evidence` exit 0, both naming S-2 as run and S-4 as `confirmed_by` |
| S-6 | docs-only push to S | `T1-GATE t1-verdict SCOPE-SKIP`; `just t1-main-status` exit 0 from S-4 with `newer_skipped=1` |
| S-7 | `canary/nan-033-pr2`: one code commit, full run, merge as in S-4 | merge run `CARRIED`, naming the PR's full run; head and merge trees equal |
| S-8 | `canary/nan-033-key`: a comment in a `Cargo.toml` and a whitespace change in `scripts/ci/model.lock`; full run K; merge | merge run full, `T1-GATE t1-carry PASS carried=false reason=2 cache-key input(s) changed`; K's tree equals the tree of S's tip |
| S-9 | clean up | `git ls-remote --heads origin 'canary/*'` empty; no canary PR open |

## Part 3: canaries (expected)

| Step | Branch | Break | Expected |
|---|---|---|---|
| CAN-1 | `canary/nan-033-01-lookup-fails` | `exit 1` at the top of `t1-carry.sh`, only if `GITHUB_JOB` is `scope` (D-043) | step `carry` red, job `scope` green, guard ran, `code=true` in the verdict's log, every gate runs, `t1-verdict PASS` |
| CAN-2 | `canary/nan-033-02-lookup-hangs` | `t1-carry.js` starts a child that ignores TERM, then waits forever, only if `GITHUB_JOB` is `scope` (D-043) | step ends in 120 to 125 s with `T1-GATE t1-carry PASS carried=false reason=lookup reached its time limit of 120 s`, also in the summary; every gate runs; `t1-verdict PASS`; scope job under 5 min |

## Part 1: observed

| Step | Commit | Run | Observed | Executed / skipped | Result |
|---|---|---|---|---|---|
| P-1 | `a2656923` | [52059439826](https://github.com/dug-21/unimatrix/actions/runs/52059439826) attempt 1 | `T1-GATE t1-carry PASS carried=false reason=no source among 143 run(s); newest: code differs`; `T1-GATE t1-verdict PASS 30 gates success`; `full negative-proof true`; `one-method-guard PASS`. The lookup fetched 74 commits by SHA that were not in the clone | 45 / 0 | as expected |
| P-2 | `c589d165` (docs only) | [52060855873](https://github.com/dug-21/unimatrix/actions/runs/52060855873) attempt 1 | `T1-GATE t1-carry PASS carried=true {"run_id":52059439826,"attempt":1,"sha":"a2656923...","decided_attempt":1}`; `T1-GATE one-method-guard PASS`; `no gate ran here: run 52059439826 attempt 1 (sha a2656923...) is the evidence for c589d165...`; `T1-GATE t1-verdict CARRIED source=52059439826 attempt=1 source_sha=a2656923e4105fecbcf3e0f15f22a239d0cc41a1 sha=c589d1650b5eee5e2b5efffd7e65f049b3d0b32f`; `t1-gates.json`: `outcome=carried`, `scope.code=carried`, the same source, `run_attempt=1`. `gh pr checks --required`: `t1 / t1-verdict` pass. 62 s from start to finish; P-1 took 13.7 min | 2 / 31 | as expected |
| P-3 | `6b97e4cf` (docs only) | [52061039631](https://github.com/dug-21/unimatrix/actions/runs/52061039631) attempt 1 | `run 52060855873 attempt 1 sha=c589d165...: not a full run` (P-2 refused); `T1-GATE t1-verdict CARRIED source=52059439826 attempt=1 source_sha=a2656923... sha=6b97e4cf1f8c23e7c202a3dfa04014c3f0b9dc00` | 2 / 31 | as expected |
| P-4 | `6b97e4cf` | local reader | exit 0; `CI machinery changed (38 files)`; 45 cells of the source listed, all success; `T1-GATE t1-evidence PASS run=52059439826 attempt=1 sha=a2656923e4105fecbcf3e0f15f22a239d0cc41a1 head=6b97e4cf1f8c23e7c202a3dfa04014c3f0b9dc00 confirmed_by=52061039631 ci_machinery=changed` | | as expected |
| P-5a | `6b97e4cf` | 52061039631 attempt 2 (`t1-verdict` alone) | `T1-GATE t1-verdict FAIL results scope result is from attempt 1; use "Re-run all jobs" or dispatch T1`; `just t1-evidence` exit 1, 33 blockers | 1 re-run, no gate / 31 | as expected |
| P-5b | `6b97e4cf` | 52061039631 attempt 3 ("Re-run failed jobs") | the same marker; `just t1-evidence` exit 1 | 1 re-run, no gate / 31 | as expected |
| P-5c | `6b97e4cf` | 52061039631 attempt 4 ("Re-run all jobs") | new lookup: `carried=true {...,"decided_attempt":4}`; `CARRIED source=52059439826`; record `run_attempt=4`, `decided_attempt=4`; `just t1-evidence` exit 0, same marker as P-4 | 2 / 31 | as expected |
| P-6 | `6b97e4cf` | [52061543264](https://github.com/dug-21/unimatrix/actions/runs/52061543264) attempt 1, `workflow_dispatch` | `T1-GATE t1-scope PASS code=true base=none reason=workflow_dispatch`; step `carry` skipped; `T1-GATE t1-verdict PASS 30 gates success`; `T1-GATE t1-evidence PASS run=52061543264 attempt=1 sha=6b97e4cf1f8c23e7c202a3dfa04014c3f0b9dc00 ci_machinery=changed`, no `confirmed_by` | 45 / 0 | as expected |
| P-7 | `806d1c63`: `fixtures/carried-run.json` only, the capture of P-2 | [52063086319](https://github.com/dug-21/unimatrix/actions/runs/52063086319) attempt 1 | `T1-GATE t1-carry PASS carried=false reason=no source among 148 run(s); newest: code differs`; `T1-GATE t1-verdict PASS 30 gates success`; `full negative-proof true` | 45 / 0 | as expected |
| P-8 | `d735eaa1`: one push of four commits, code (`f79fc6a4`, `b1bc4c42`, tests only) below documents | [52064553299](https://github.com/dug-21/unimatrix/actions/runs/52064553299) attempt 1 | `T1-GATE t1-carry PASS carried=false reason=no source among 149 run(s); newest: code differs`; `T1-GATE t1-verdict PASS 30 gates success` | 45 / 0 | as expected |

R-12 s8, old reader: in a scratch clone at `c589d165` with `scripts/ci` of `origin/main` (`84e2c81f`), `node scripts/ci/t1-evidence.js` prints `T1-GATE t1-evidence FAIL manifest job list and t1-gates.json disagree run=52060855873`, exit 1.

## Part 2: observed

| Step | Commit | Observed | Result |
|---|---|---|---|
| S-0, first build | S `2ef6e4d1` on tip `f79fc6a4` (local, never pushed) | the five expected files; each byte-identical after the name is replaced back; `just ci-selftest`: 784 pass, **2 fail** | **not as expected**: EK-08 "origin/main is stale" and PQ-06 "errors stay run=true" name the literal `main` instead of `T1_MAIN`. Test defect against c11, no script is wrong. Fixed in `b1bc4c42` (tests only) with the leader's approval; S is rebuilt from the P-8 tip |
| S-0, second build | S `01f0f9bf` on tip `d735eaa1` (own run green, P-8) | the same five files, each byte-identical after the name is replaced back; `just ci-selftest`: 786 pass, 0 fail | as expected |
