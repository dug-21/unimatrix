# nan-033 C3 rule set: agent report (nan-033-agent-7-c3)

## Files (not committed)
- `scripts/ci/t1-source.js` (new, 125 lines): pure rules
- `scripts/ci/t1-source-io.js` (new, 234 lines): facts, `findSource`, `checkSource`, `checkShortened`
- `scripts/ci/test-support/gh-stub.js` (336 lines): `brokenSources()`, `run.path` override
- `scripts/ci/test/source.test.js` (437 lines): RA-10 to RA-14, PQ-04 Node half
- `scripts/ci/test/source-rules.test.js` (new, 256 lines): SQ cases on the pure rules
- `scripts/ci/test/source-lookup.test.js` (new, 420 lines): SQ cases with the stub `gh` and a real remote; `checkShortened`
- `scripts/ci/test/fixtures/cancelled-run.json`, `rerun-full-run.json` (new): captures of runs 51985862965 and 51987796813

## Results
- `just ci-selftest`: 569 pass, 0 fail (84 s)
- `just size-ratchet-gate`: PASS. `just one-method-guard`: PASS

## Recorded check (RA-13)
2026-12-27, git 2.55.0, `git fetch --no-tags --no-write-fetch-head origin <random sha>` in a scratch clone from github.com, exit 128:
`fatal: remote error: upload-pack: not our ref 2213e497f5a95ccfc07c9edd87f3b81463024f93`

## SQ-22
- The capture of 52004967031 is usable as the *other* run R: a run whose latest attempt passed is dropped before its jobs are read, so the registry is not asked. With attempt 2 removed, the same capture disqualifies.
- Of the re-run T1 runs created since 2026-12-15, only 51987796813 has the job list of today's registry. Both of its attempts passed, so it is no failed-then-passed example. It is used as a real source on attempt 2 (its record is synthetic in the test).
- No failed-then-passed capture with today's registry exists in that period.

## Notes for C2, C7, C8
- `brokenSources()` rows: `{id, rule, name, reason, edit(w)}`, `w = {source, others, code, gone, tree, needsProof}`. `reason` matches the refusal text. The SQ-05 row "not downloadable" is `gh.fail('manifest')` in a reader (exit 2), a refusal in the lookup.
- Records for the lookup need `createdAt` near the job times before `at()`: pass `createdAt: '2026-12-26T15:05:10Z'` to `fullRun`. Its default is 25 days earlier and falls out of the 7 day list.
- `checkShortened` takes the live attempt in `run.attempt`; `gh run list` does not give it, `runInfo` does.
- The first reader check fetches the source's commit into the user's clone if it is missing there. No ref and no FETCH_HEAD is written.

## Deviations and findings
- Added `scopeStart(jobs, registry)` to the pure module (step 4 of `checkShortened`).
- `ageProblem` also refuses an unusable moment of judging (NaN).
- The age rule cannot be the only one to refuse a real source: a gate starts after its run was created, and the list covers 7 days of creation. A source older than 7 days is therefore reported as not in the list. The SQ-06 age row is synthetic and says so.
- Tests are in three files, not one, for the 500 line limit. IDs are kept. SQ-34 to SQ-37 and SQ-10 to SQ-13 are on the pure functions; `checkShortened` cases have no ID in the plan.
- One missing commit makes the prefetch of candidates go one by one. With many commits absent from the clone this can reach the lookup's time limit, which ends in a full run. Not measured.

## Red proof (NFR-04)
Each rule was removed or weakened alone in a copy of `scripts/`, and `source*.test.js` was run. All 83 were red in the end. Two were green at first (`updatedAt filter on unfinished`, `order`); a test was added for each. The `base`, `shortened`, `order` and unfinished rows were run again after that; the other rows are from the run before the last test edits, which only added or split tests.
At most six tests are listed per rule, long names are cut.

| Rule removed or weakened | Red tests |
|---|---|
| Q1 workflow path | SQ-01 Q1 other workflow; SQ-01 origin: the control passes; each broken field is named |
| Q1 same repository | SQ-01 Q1 fork head repository; SQ-40 the newest candidate is taken; origin is judged before any request about a run; SQ-40 at most 20 refusals are printed; SQ-01 origin: the control passes; each broken field is named |
| Q1 unknown repository | SQ-01 origin: the control passes; each broken field is named |
| Q1 event | SQ-01 Q1 event pull_request; SQ-01 Q1 event schedule; SQ-01 Q1 event pull_request_target; SQ-01 origin: the control passes; each broken field is named |
| Q2 completed | SQ-02 Q2 run in progress; SQ-02 Q2 only latency still running; SQ-02 result: only a completed success, whatever the other value |
| Q2 conclusion | SQ-02 Q2 run failed; SQ-02 Q2 run cancelled; SQ-02 result: only a completed success, whatever the other value |
| Q2 runKind full | SQ-02 Q2 a gating cell failed; SQ-02 Q2 a warn cell failed; SQ-02 Q2 a cell is missing; SQ-02 Q2 a cell is listed twice; SQ-02 Q2 a matrix is not expanded; SQ-02 Q2 no t1-verdict (+2) |
| Q2 classifyJobs blockers | SQ-02 Q2 an unmapped job |
| Q5 limit | SQ-06 Q5 a gate older than 7 days; SQ-30 a partial re-run keeps the age of its oldest gate; SQ-31 age: exactly 7 days is accepted; the oldest gating or warn job decides |
| Q5 limit exclusive | SQ-31 age: exactly 7 days is accepted; the oldest gating or warn job decides |
| Q5 unusable now | SQ-31 age: exactly 7 days is accepted; the oldest gating or warn job decides |
| Q5 unusable start | SQ-06 Q5 a gate without started_at; SQ-32 a gate without a usable start: no age, refused |
| Q5 missing gate | SQ-32 a gate without a usable start: no age, refused |
| Q5 earliest->latest | SQ-06 Q5 a gate older than 7 days; SQ-38 source passes, another run fails: a complete re-run of the source qualifies, a parti; SQ-30 a partial re-run keeps the age of its oldest gate; SQ-31 age: exactly 7 days is accepted; the oldest gating or warn job decides |
| Q3 manifestAgrees | SQ-05 Q3 record is not JSON; SQ-05 Q3 version 1; SQ-05 Q3 another run_id; SQ-05 Q3 another sha; SQ-05 Q3 outcome fail; SQ-05 Q3 outcome carried (+3) |
| Q7 full_proof | SQ-07 Q7 HEAD needs the proof, full_proof false; SQ-07 Q7 HEAD needs the proof, full_proof null; SQ-07 Q7 HEAD needs the proof, full_proof undefined; SQ-07 checkShortened: a change that needs the proof needs a source with full_proof; SQ-07 record: needs full_proof true only if HEAD needs the proof |
| Q7 null/missing as ok | SQ-07 Q7 HEAD needs the proof, full_proof null; SQ-07 Q7 HEAD needs the proof, full_proof undefined; SQ-07 record: needs full_proof true only if HEAD needs the proof |
| Q6 failed gate in cancelled/unfinished | SQ-11 a cancelled or unfinished run with a failed gate disqualifies; SQ-37 an unfinished attempt with a failed gate counts, however old the gate is |
| Q6 only failure counts | SQ-11 a cancelled or unfinished run with a failed gate disqualifies |
| Q6 cancelled branch gone | SQ-10 no failed gate: a cancelled or unfinished run does not disqualify; SQ-11 a cancelled or unfinished run with a failed gate disqualifies; SQ-23 failed, cancelled, cancelled: counts; three times cancelled without a failed gate: d; SQ-24 result and time come from the same attempt |
| Q6 unknown conclusion harmless | SQ-12 every other conclusion counts, known or not, unless all gates were skipped; SQ-13 startup_failure lists no jobs: its last update decides (synthetic) |
| Q6 null completed = none yet | SQ-12 every other conclusion counts, known or not, unless all gates were skipped |
| Q6 empty group as skipped | SQ-12 every other conclusion counts, known or not, unless all gates were skipped; SQ-13 startup_failure lists no jobs: its last update decides (synthetic) |
| Q6 every attempt -> last only | SQ-20 a failed attempt counts behind a cancelled or running re-run; SQ-20 failed, then cancelled before any gate ended: counts; SQ-21 failed, then running or queued: counts; SQ-23 failed, cancelled, cancelled: counts; three times cancelled without a failed gate: d |
| Q6 last ends all: time of last attempt | SQ-24 result and time come from the same attempt |
| Q6 boundary | SQ-13 startup_failure lists no jobs: its last update decides (synthetic); SQ-34 a failed attempt that ended before the source started is older; at the same moment i |
| Q6 NaN end | SQ-13 startup_failure lists no jobs: its last update decides (synthetic); SQ-36 a gate without an end, or a cell not listed: the last update decides |
| Q6 unfinished | SQ-37 an unfinished attempt with a failed gate counts, however old the gate is |
| Q6 older rule | SQ-13 startup_failure lists no jobs: its last update decides (synthetic); SQ-24 result and time come from the same attempt; SQ-34 a failed attempt that ended before the source started is older; at the same moment i; SQ-35 the last gate to end decides, not the failed one; SQ-36 a gate without an end, or a cell not listed: the last update decides |
| end max->min | SQ-35 the last gate to end decides, not the failed one |
| end missing cell | SQ-36 a gate without an end, or a cell not listed: the last update decides |
| end unusable | SQ-36 a gate without an end, or a cell not listed: the last update decides |
| ADR-003 not listed | SQ-26 earlierAttemptRanGates: any gate that was not skipped, or an attempt that is not lis |
| ADR-003 gate ran | checkShortened: an earlier attempt that started a gate voids it (ADR-003); SQ-26 earlierAttemptRanGates: any gate that was not skipped, or an attempt that is not lis |
| scopeStart unusable | scopeStart (ADR-003); checkShortened: scope job not listed |
| self | SQ-09 a run is never its own source, also if it would qualify |
| self excluded from failures | SQ-15 the shortened run itself does not void the source it cites; SQ-40 old failures cost no request |
| Q4 missing commit | SQ-04 Q4 the commit is gone; SQ-04 Q4 the commit is gone, with an equal tree id (D-025) |
| D-025 equal tree accepted | SQ-04 Q4 the commit is gone, with an equal tree id (D-025) |
| Q4 content | SQ-04 Q4 a code path differs |
| attempt race | a job list of another attempt than the run list named is refused |
| Q6 whole | SQ-08 Q6 a newer run on the same code with a failed gate; SQ-14 an older run that is re-run now and fails disqualifies; created 8 days ago it is not; SQ-15 a failure on other code does not disqualify; on the same tree or same code it does; SQ-12 scope timed out with the gates cancelled (#6249): counts on the same code only; RA-11 a failed run whose commit is gone counts as the same code and is named; SQ-22 failed, then passed on a re-run (real run 52004967031): does not disqualify (D-029) (+5) |
| Q6 gone = other code | RA-11 a failed run whose commit is gone counts as the same code and is named |
| Q6 content filter | SQ-15 a failure on other code does not disqualify; on the same tree or same code it does; SQ-12 scope timed out with the gates cancelled (#6249): counts on the same code only |
| Q6 equal tree ignored | SQ-15 a failure on other code does not disqualify; on the same tree or same code it does |
| D-029 latest passed | SQ-22 failed, then passed on a re-run (real run 52004967031): does not disqualify (D-029); SQ-40 the newest candidate is taken; origin is judged before any request about a run |
| updatedAt filter | SQ-40 old failures cost no request |
| updatedAt filter on unfinished | SQ-37 an unfinished run with a failed gate counts, also if its last update is old |
| stop | SQ-40 a failure on the same code ends the search |
| future start | SQ-33 a gate that starts in the future: refused by the lookup, no problem for a cited sour |
| self in list | the run list must hold the run that asks |
| order | SQ-40 of two runs created in the same second the higher id is the newer one |
| order reversed | SQ-40 the newest candidate is taken; origin is judged before any request about a run; SQ-40 a failure on the same code ends the search |
| reader unreadable | SQ-05 Q3 record not downloadable |
| reader other commit | a cited source is judged by its live attempt; the recorded attempt and commit must exist |
| reader attempt | a cited source is judged by its live attempt; the recorded attempt and commit must exist |
| base equal | checkShortened: recorded base is the commit itself |
| base missing | checkShortened: recorded base is a commit nobody has |
| base ancestor | checkShortened: recorded base is a commit that is no ancestor |
| base merge-base | checkShortened: recorded base is an ancestor that is not the merge-base |
| base mb===sha | checkShortened: a commit that has reached the main branch; a clone without origin main |
| base no merge-base | checkShortened: a commit that has reached the main branch; a clone without origin main |
| base main branch | checkShortened: a push to the main branch may have any ancestor as base |
| shortened agrees | checkShortened: outcome full |
| shortened run_attempt | checkShortened: run_attempt of another attempt |
| shortened decided_attempt | checkShortened: decided_attempt of another attempt |
| shortened needsProof | SQ-07 checkShortened: a change that needs the proof needs a source with full_proof |
| shortened earlier attempt | checkShortened: an earlier attempt that started a gate voids it (ADR-003) |
| shortened scope time | checkShortened: scope job not listed |
| age as of now | checkShortened: age as of its scope job, failures as of now (D-022) |
| fetch any failure = missing | RA-12 any other fetch failure is an error, never missing; RA-13 GitHub's text for this commit is missing; for another commit, or in part, it is an e |
| fetch other sha | RA-13 GitHub's text for this commit is missing; for another commit, or in part, it is an e |
| fetch sha prefix | RA-13 GitHub's text for this commit is missing; for another commit, or in part, it is an e |
| fetch LC_ALL | RA-13 git answers in English: the child gets LC_ALL=C |
| fetch final check | RA-12 any other fetch failure is an error, never missing |
| fetch malformed | RA-12 any other fetch failure is an error, never missing |
| fetch depth | SQ-04 a source on no branch is fetched by SHA; the clone stays complete and its refs uncha; RA-10 a commit on no branch of the remote is fetched; a commit in the clone needs no fetch; RA-11 an unknown commit is missing; RA-12 any other fetch failure is an error, never missing; RA-13 GitHub's text for this commit is missing; for another commit, or in part, it is an e; RA-13 git answers in English: the child gets LC_ALL=C (+1) |
| fetch singles | RA-14 one unknown commit among three: the others are fetched one by one |
| nul final | PQ-04 internal scripts: cut off, extra or unknown records, or a failed script, are errors |
| nul no with extra | PQ-04 internal scripts: cut off, extra or unknown records, or a failed script, are errors |
| nul yes without paths | PQ-04 internal scripts: cut off, extra or unknown records, or a failed script, are errors |
| nul unknown first | PQ-04 internal scripts: cut off, extra or unknown records, or a failed script, are errors |
| nul exit code | PQ-04 internal scripts: cut off, extra or unknown records, or a failed script, are errors |

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 16 entries, #6244 (explicit test file list) relevant; ADRs read: #6303, #6308, #6277, #6278; search: #6313 (maintenance.auto in git fixtures, applied)
- Stored: entry #6318 "Prove each CI rule red by mutating a copy of scripts/, many rules in parallel" via context_store (replaces #6317, wrong rule count)
