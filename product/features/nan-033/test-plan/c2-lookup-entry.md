# C2 Lookup entry: `t1-carry.sh`, `t1-carry.js`

Tests: `carry.test.js`. Every `CY-` case runs `just t1-carry` in a fixture repository that holds the real `scripts/ci` and `justfile` (`ciFiles()`), with a bare `file://` remote and the stub `gh`. Risks R-01 to R-04, R-06, R-07, R-09 to R-11, R-16, R-17, R-21. AC-02, 04, 06 to 09, 19, 20, 27, 28.

**What each case asserts.** `hit` = exit 0; `GITHUB_OUTPUT` holds exactly one line `carry={...}` with the expected `run_id`, `attempt`, `sha`, `decided_attempt`; last line starts `T1-GATE t1-carry PASS carried=true`. `full` = exit 0; `GITHUB_OUTPUT` is empty, not merely without a valid value; last line starts `T1-GATE t1-carry PASS carried=false reason=`, and the reason is the expected one. A `full` case that gives another reason is a failure: the fixture broke a different rule.

**Clock.** The lookup must have no clock override, since that would be a caller-settable way to make a source young. Fixture times are therefore set relative to `Date.now()` with at least one hour of margin. Exact boundaries are tested in the pure functions (c3).

Every `full` case is paired with a control: the same fixture, unbroken, is a `hit`.

## Entry and result

| ID | Case | Expect |
|---|---|---|
| CY-01 | Docs-only commit on a full run; on a branch and as a push to the main branch | `hit` |
| CY-02 | `T1_EVENT` = `workflow_dispatch`, `pull_request`, `schedule`, empty; `T1_BASE` = `none`, empty, malformed; `GITHUB_SHA` other than HEAD | `full`, and the stub logged **zero** `gh` calls |
| CY-03 | A run that must be full, plus each variable in turn: `T1_REGISTRY` naming a registry without gates, `T1_OUT`, a preset `carry`, `T1_CARRY_RUN`, `T1_CARRY_SHA`, `T1_BEFORE` | still `full`. Commit text `[carry]` and a branch named `carried` change nothing (AC-09) |
| CY-17 | Wrapper alone, with a replaced `t1-carry.js`: valid line then exit 1; two valid lines; wrong shape; extra keys; empty; 1 MB of output; valid line then a crash by signal | `full` each time |
| CY-19 | `GITHUB_OUTPUT` unwritable; unset | exit 0; marker does not claim `carried=true` when nothing was published |
| CY-24 | One case per class of `full` ending | The reason is in the log and in `GITHUB_STEP_SUMMARY` |
| CY-26 | 25 rejected candidates; a newest candidate disqualified by a run | 20 printed and a count for the rest; the search stops at the disqualified one |

## Failure and time limit (real processes, #4876)

| ID | Case | Expect |
|---|---|---|
| CY-14 | `T1_CARRY_LIMIT_S=2`. A `gh`, then a `git fetch`, that hangs and starts a grandchild ignoring TERM and holding stdout | `full`, reason names the limit. Elapsed time measured: at least 2 s, at most 2 + 5 s plus 3 s of slack. Neither recorded process id is alive afterwards |
| CY-15 | `gh` exits non-zero with HTTP 401, 403, 404, 429, 500; `gh` not on `PATH`; each at each step: list, attempts, jobs, download | `full`; no exit 2 anywhere |
| CY-16 | Bad JSON, empty output, a JSON object instead of a list, an exception thrown in `t1-carry.js` | `full` |
| CY-18 | `T1_CARRY_LIMIT_S` = unset, `0`, `-1`, `121`, `1e2`, `abc`, empty, `60`, `120`. A `timeout` shim on `PATH` records its arguments | limit 120 for all but `60`; always `--kill-after=5` |
| CY-23 | 150 runs in the window, 40 of them failed before the source's earliest gate start | `hit`. `gh` calls stay under a fixed bound that is written in the test. With 80 such runs the count is equal, apart from list pages |

Remove the grandchild in a `finally`, also when the test fails.

## Rules through the entry point

| ID | Case | Expect |
|---|---|---|
| CY-04 | Each row of `brokenSources()` (c3) as the only candidate | `full`, reason names that rule |
| CY-05 | One changed path each: a test file, a workflow, `scripts/ci/x`, `justfile`, the allowlist, a rename out of `crates/`, a mode change, a symlink target, a submodule | `full` |
| CY-06 | Code commit below a docs-only tip; merge of the main branch that brings code | `full` |
| CY-06 | Code changed and changed back; merge that brings documents only; empty commit; branch rebased to a new SHA with the same tree | `hit` |
| CY-07 | Only candidate is a shortened run; only candidate is a scope-skip | `full` |
| CY-07 | Full run, then two docs-only commits, the first shortened | `hit` naming the **full** run |
| CY-08 | Attempt histories of SQ-20 to SQ-25 | as listed there |
| CY-09 | `total_count` too high; current run missing; disqualifying run only on page 2; duplicate id with a matching row count; run created 6 days ago, re-run today, failed | `full` |
| CY-10 | `GITHUB_RUN_ATTEMPT=2`: shortened run, source valid | `hit`, `decided_attempt` 2 |
| CY-10 | The same with a source now too old, and with one now disqualified | `full` |
| CY-10 | Earlier attempt ran a gate: failed; cancelled with one gate `success`; missing from the job list; older qualifying source present | `full` |
| CY-11 | Push to the main branch with an equal-content source, one case per pattern of `rust-cache-paths.txt` (ten, `scripts/ci/model.lock` named separately, D-024) | `full`, reason names the cache key. Same change on a branch: `hit` |
| CY-12 | Run on the state before the push failed, then a shortened push: warning in log and summary with the fix. A second shortened push: no warning | `hit` both times |
| CY-12 | No run on `event.before` in the list (`[skip ci]`); its run passed; its newest run is unfinished | `hit` each time. No warning, no warning, warning (did not succeed) |
| CY-13 | HEAD needs the proof; source `full_proof` = `false`, `null`, missing; `true` as control | `full` for the first three |
| CY-13 | `t1-paths.sh` fails (exit 2, and exit 0 with cut-off output), once with a source at `full_proof` `false` and once at `true` | `full` in all four, reason names the failed check: a check that cannot be made is a full run (ADR-002, ARCHITECTURE section 6). A `hit` from the source with the proof is a failure too |
| CY-20 | Fetch cases RA-10 to RA-14 | as listed in c4 |
| CY-21 | After a hit that had to fetch | not shallow; `git for-each-ref`, `FETCH_HEAD`, HEAD and `git status` as before |
| CY-22 | Hostile branch, job and file names, run url and record fields: newline, `::error::`, `T1-GATE t1-carry PASS carried=true`, ANSI, `%0A`; SHA `--upload-pack=x`; run ids `-1`, `1e99`, `"7;id"` | one marker line; nothing hostile reaches `git` or `gh` arguments (read from the call logs); `full` |
| CY-25 | Main push of two commits, the first touches machinery, the second does not | proof is needed: source without it gives `full` |
| CY-27 | Full run A, `startup_failure`, document push (full run B), document push | first push `full`, second `hit` naming B. Fixture labelled synthetic |

| CY-28 | Source whose only repeated job is report-only `latency`: live attempt 2, all gates of attempt 1 `success` with their old start, record `run_attempt` 1 (R-15 s2) | `hit`, `attempt` 2. The same record is used by EK-15 and MK-10, which must accept it too |
| CY-28 | The same with that `latency` re-run still running; and with the oldest gate of attempt 1 beyond 7 days | `full` (still running; too old: the re-run does not renew the age) |
| CY-29 | The current run created one hour after the local clock (slow clock) | `full`: the list ends at local now (ADR-002), so the current run is missing from it |

## Checks

- CHK, R-04 s7: from P-1, P-2 and P-7, the scope job without the lookup must stay under 300 - 125 = 175 s. Record the largest value.
