# C7 Evidence reader: `t1-evidence.js`

Tests: `evidence-carry.test.js`, through `just t1-evidence` in a fixture repository with a bare remote. Unless stated, the shortened run on HEAD is green, so a failure can only come from the reader's own check. Risks R-02, R-09, R-10, R-12, R-14, R-15, R-20, R-21. AC-11, 12, 14, 19, 22.

| ID | Case | Expect |
|---|---|---|
| EK-01 | Valid shortened run | exit 0. Last line exactly `T1-GATE t1-evidence PASS run=<source> attempt=<n> sha=<source sha> head=<HEAD> confirmed_by=<run> ci_machinery=<state>`. One row per registry cell of the **source**; its duration line; the `CI machinery` and macOS lines each once |
| EK-02 | HEAD on the main branch, base recorded from `event.before` | exit 0 |
| EK-03 | Each row of `brokenSources()`: record names that run | rule not met: exit 1, rule and run named, fix named. Source record not downloadable: exit 2. Never `PASS` |
| EK-04 | Disqualifying run that ended after the shortened run, on another branch | exit 1 |
| EK-05 | Histories SQ-20, SQ-21, SQ-22 | exit 1, exit 1, exit 0 |
| EK-06 | In sequence on one fixture: green; R fails: 1; R re-running: 1; R re-run cancelled: 1; R passes: 0. Second branch: R failed, then a dispatch on HEAD passes | 0, citing the new full run with today's marker |
| EK-07 | HEAD needs the proof; `full_proof` `false`, `null`, missing, `true` | 1, 1, 1, 0 |
| EK-08 | Recorded base: equal to HEAD; not an ancestor; malformed; unknown commit; differs from the local merge-base because `origin/<main>` is stale; `event.before` that touched machinery, HEAD on main, source without the proof | exit 1 each, never 0. The stale case names `git fetch origin <main>`. `t1-paths.sh` failing: exit 2 |
| EK-09 | Clone without the source commit: fetched; unknown to the remote; also with an equal tree id; remote unreachable | 0; 1; 1; 2 with the fix |
| EK-10 | Shortened when the source was 6 d 23 h 59 min old; all times moved 30 days back | exit 0 |
| EK-11 | The same, record of the **source** gone, record of the run on HEAD readable; HEAD on a branch and on the main branch | exit 2 in both, names the dispatch |
| EK-11 | Record of the **run on HEAD** gone; HEAD on a branch | exit 2, names the dispatch |
| EK-11 | Record of the **run on HEAD** gone; push to the main branch, once a scope-skip and once a shortened run (same job list, so the reader cannot tell them apart) | exit 1 `main-skip` in both, message adds `record not downloadable; dispatch T1` (D-039). Never 0. Control: with a readable `scope-skip` record, exit 1 `main-skip` with today's text, without the addition (AC-14) |
| EK-12 | Record says `carried` but one gate ran; `run_attempt` or `decided_attempt` differs from the live attempt; earlier attempt ran a gate; `T1_EVIDENCE_FORK=1` | exit 1 each |
| EK-13 | Shortened run re-run with all jobs, now full | treated as a full run, today's marker |
| EK-14 | Source re-run completely after the shortened run: passed; failed; still running | 0, live attempt cited and recorded one printed; 1; 1 with "running" |
| EK-15 | Source whose only repeated job is `latency`: live attempt 2, record `run_attempt` 1 | exit 0, attempt 2 cited: the same answer as the lookup in CY-28 (D-038) |
| EK-16 | Records without `carry` and `run_attempt` (before nan-033), full and scope-skip; a `full` record with `carry` set | 0 and 3 as today; 1 |
| EK-17 | Hostile values in the record, job names and run url | one marker line, escaped |
| EK-18 | Incomplete run list, shortened run missing from the list, 1,000 runs since the shortened run | 2, 2, answered after a split |
| EK-19 | Local clock: the last listed range ends at local now (request log); the shortened run was created one hour after local now | as stated; exit 2 |

Existing files `evidence.test.js`, `evidence-skip.test.js`, `machinery.test.js`: assertions unmodified (REV of the diff).

CHK, R-12 s8: check out the commit of P-2 in a scratch clone, put `scripts/ci` of `origin/main` over it, run `node scripts/ci/t1-evidence.js`. Expect a non-zero exit and no `PASS`.

Real: P-4, P-9, S-5.
