# C3 Rule set: `t1-source.js`, `t1-source-io.js`

Tests: `source.test.js`, pure functions with a fixed `asOfMs`. The same rules run end to end in CY-04, EK-03 and MK-03. Risks R-01, R-02, R-14, R-15. AC-04, 07, 08, 22, 28.

`T0` below is the source's earliest gate start. Gate jobs are the registry's `gating` and `warn` jobs without `t1-verdict`.

## Shared table `brokenSources()`

One row breaks one rule and leaves the others valid. The unbroken record is the control for all rows.

| ID | Rule | Rows |
|---|---|---|
| SQ-01 | Q1 origin | fork head repository; other workflow path; event `pull_request`; `schedule`; `pull_request_target` |
| SQ-02 | Q2 result | run `failure`; `cancelled`; `in_progress`; green except running `latency` (reason "still running"); one gating cell failed; one warn cell failed; cell missing; cell duplicated; unmapped job; matrix not expanded; `t1-verdict` missing |
| SQ-03 | Q2 kind | all gates skipped with a `scope-skip` record; with a `carried` record |
| SQ-04 | Q4 content | a code path differs; source commit missing on the remote with another tree; **missing with an equal tree id (D-025)** |
| SQ-05 | Q3 record | not downloadable; not JSON; version 1; wrong `run_id`; wrong `sha`; outcome `fail`; outcome `carried`; `scope.code` `false`; `carry` not null in a `full` record |
| SQ-06 | Q5 age | older than 7 days; a gate job without `started_at` |
| SQ-07 | Q7 proof | HEAD needs it, `full_proof` `false`, `null`, missing |
| SQ-08 | Q6 | a newer run on the same code with a failed gate |

Also SQ-09: a run is never its own source (`selfId`), also when it would qualify.

## Disqualifying runs

| ID | Newer run R on the same code | Disqualifies |
|---|---|---|
| SQ-10 | `cancelled`, gates `success`, `skipped`, `cancelled`, `t1-verdict` `failure` (from real run 51985862965); `failure` in `scope` only, gates all `skipped`; unfinished, gates without a conclusion; unfinished with statuses `queued`, `waiting`, `pending`, `requested` | no |
| SQ-11 | `cancelled` or unfinished with a gate at `failure`, `timed_out`, `abandoned`, `startup_failure`, or an invented value | yes |
| SQ-12 | Conclusion `failure`, `timed_out`, `action_required`, `stale`, `neutral`, `null` on a completed run, an invented value. Each with one gate not `skipped`, and each with all gates `skipped` | yes / no |
| SQ-12 | `failure` because `scope` timed out and gates are listed as `cancelled` (#6249) | yes; the same run on other code: no |
| SQ-13 | `startup_failure`, no jobs. `updated_at` before `T0`; after; missing; unparsable (synthetic) | no / yes / yes / yes |
| SQ-14 | Created before the source, 6 days ago, re-run now and failed | yes. Created 8 days ago: outside the list, accepted residual D-030 |
| SQ-15 | Same failure on other code; R is the source itself; R is the shortened run itself | no |

`null` on a run with status `completed` is an unknown conclusion, not "none yet": ADR-002 limits "none yet" to unfinished statuses. It counts unless every gate job is `skipped`.

## Attempts (R-02)

| ID | Attempts of R | Disqualifies |
|---|---|---|
| SQ-20 | 1 failed gate, 2 cancelled before any gate ended | yes |
| SQ-21 | 1 failed gate, 2 running; and 2 queued | yes |
| SQ-22 | 1 failed gate, 2 passed (real run 52004967031) | no (D-029) |
| SQ-23 | failed, cancelled, cancelled / three times cancelled, no failed gate | yes / no |
| SQ-24 | 1 failed and ended before `T0`, 2 harmless and later | no: time and result come from the same attempt |
| SQ-25 | An earlier attempt cannot be read | error: lookup `full`, reader exit 2 |

`earlierAttemptRanGates`, SQ-26: gate `success`, `failure`, `cancelled` in attempt 1 gives true; all `skipped` false; attempt 1 missing from the list true; attempt number 1 false.

## Times (R-14), boundary on both sides

| ID | Case | Expect |
|---|---|---|
| SQ-30 | Partial re-run on day 6; run record shows the new start | age counts from the oldest gate; refused after day 7 |
| SQ-31 | Oldest gate exactly 7 d; 7 d + 1 s; oldest is a warn job; oldest is a gating job; only `latency` or `scope` older | ok, refused, refused at the limit in both cases, ignored |
| SQ-32 | One gate without a usable `started_at` | `earliestGateStart` null; refused |
| SQ-33 | Lookup, gate start in the future | refused |
| SQ-34 | Failed attempt ends 1 s before `T0`; exactly at `T0`; 1 s after | no / yes / yes |
| SQ-35 | Two gates of the failed attempt, one ended before `T0`, one after | yes |
| SQ-36 | A gate missing from the list, or without an end: `updated_at` before `T0`; after; unusable | no / yes / yes |
| SQ-37 | Unfinished attempt whose failed gate ended before `T0` | yes |
| SQ-38 | S passes, R fails later, S re-run completely and passes / re-run in part | S qualifies / refused |

SQ-40, order and errors: `findSource` takes the newest candidate first and evaluates origin before any job or download call (checked by the call log). A thrown error in any fact step reaches `onError` and is never turned into "rule met" or "rule not met".

## Fixtures

Keep the job lists of runs 51985862965 (cancelled) and 52004967031 (both attempts) as captured files with only ids, names, statuses, conclusions and times. Mixes made by hand are named synthetic in the test title.
