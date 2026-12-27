# nan-033 C7 evidence reader: agent report (nan-033-agent-10-c7)

## Files (not committed)
- `scripts/ci/t1-evidence.js` (180 lines): `noGatePath`, `carriedPath`
- `scripts/ci/test/evidence-carry.test.js` (new, 431 lines): EK-01 to EK-19, 74 tests through `just t1-evidence`

No shared file was changed.

## Results
- `just ci-selftest`: 777 pass, 0 fail (79 s, all wave 3 files present)
- An earlier `ci-selftest` had 77 failures, all `CY-` (C2), with "getcwd() failed: No such file or directory": the fixture directories vanished while it ran. Cause not identified. None in the repeat.
- `just size-ratchet-gate`: PASS. `just one-method-guard`: PASS
- `evidence.test.js`, `evidence-skip.test.js`, `machinery.test.js`: not edited, pass (AC-14)

## Notes
- A scope-skipped or shortened push to `main` without a downloadable record: exit 1 `main-skip`, with the D-039 addition. With a readable `scope-skip` record the text is as before.
- Off `main`, the exit 2 message of a scope-skip without a record now ends with `; dispatch T1` (FR-19, pseudocode).
- The run url and event are now printed escaped (EK-17). Before, a newline in the url could forge a marker line. Normal output is unchanged.
- Every tool error while the source is checked ends with `; retry, or dispatch T1`.
- EK-19 follows D-042: the list ends at the local clock.

## Open
- CHK R-12 s8 (the old reader on the commit of P-2) and P-4, P-9, S-5 need real runs (C12). Shortened-run records are synthetic until the P-2 capture.

## Red proof (NFR-04)
Each rule was removed alone in a copy of `scripts/`, then `evidence-carry.test.js` was run. The first run used file names in the shared scratchpad that other agents also used, so all 45 were repeated in a private directory; this table is that repeat.

One row is green: `manifestAgrees` in `checkShortened`. `t1-evidence` makes the same check before it, so removing one copy changes nothing here; removing both is red (row "record/job list agreement"). The copy in `checkShortened` is covered by `source-lookup.test.js`.

At most five tests are listed per rule, long names are cut.

| Rule removed | Red tests |
|---|---|
| source check ignored | 44: EK-03 SQ-01 Q1 fork head repository: never PASS; EK-03 SQ-01 Q1 other workflow: never PASS; EK-03 SQ-01 Q1 event pull_request: never PASS; EK-03 SQ-01 Q1 event schedule: never PASS; EK-03 SQ-01 Q1 event pull_request_target: never PASS |
| record/job list agreement (carried) | 2: EK-08 a malformed recorded base: exit 1; EK-17 hostile values never forge a line |
| agreement in checkShortened alone kept | 0:  |
| fork | 1: EK-12 T1_EVIDENCE_FORK=1: exit 1 |
| main-skip w/o record | 1: EK-11 the same on the main branch: exit 1 main-skip, names the dispatch (D- |
| dispatch named on tool errors | 7: EK-03 SQ-05 Q3 record not downloadable: never PASS; EK-08 t1-paths.sh fails: exit 2; EK-09 the commit is not in the clone: fetched; remote unreachable: exit 2; EK-11 the record of the source is gone: exit 2, on a branch and on the main; EK-18 an incomplete run list, or one without the shortened run: exit 2 |
| dispatch named, record gone | 1: EK-11 the record of the run on HEAD is gone, on a branch: exit 2 |
| recorded attempt printed | 1: EK-14 the source was re-run completely after the shortened run |
| escape url | 1: EK-17 hostile values never forge a line |
| source rows | 1: EK-01 a valid shortened run: exit 0, cites the source, its cells and its du |
| blockers on HEAD run | 3: EK-12 the record says carried but a gate ran: exit 1; EK-12 every gate ran and the record says carried: exit 1; EK-16 records from before nan-033 read as before; a full record with carry  |
| full record agreement | 2: EK-12 every gate ran and the record says carried: exit 1; EK-16 records from before nan-033 read as before; a full record with carry  |
| full record with carry | 2: EK-03 SQ-05 Q3 a carry in a full record: never PASS; EK-16 records from before nan-033 read as before; a full record with carry  |
| attempt equality | 2: EK-12 run_attempt differs from the live attempt: exit 1; EK-12 decided_attempt differs from the live attempt: exit 1 |
| run_attempt only | 1: EK-12 run_attempt differs from the live attempt: exit 1 |
| decided_attempt only | 1: EK-12 decided_attempt differs from the live attempt: exit 1 |
| earlier attempt | 1: EK-12 an earlier attempt of the shortened run ran a gate: exit 1; none ran: |
| base equal | 2: EK-08 recorded base is equal to HEAD: exit 1; EK-08 recorded base is equal to HEAD, which is on the main branch: exit 1 |
| base missing | 1: EK-08 recorded base is unknown to the remote: exit 1 |
| base ancestor | 1: EK-08 recorded base is not an ancestor: exit 1 |
| base merge-base | 2: EK-08 recorded base is not the merge-base: exit 1; EK-08 recorded base is not the local merge-base, because origin/main is sta |
| base main branch exempt | 1: EK-02 HEAD on the main branch, base recorded from event.before |
| needsProof | 5: EK-03 SQ-07 Q7 HEAD needs the proof, full_proof false: never PASS; EK-03 SQ-07 Q7 HEAD needs the proof, full_proof null: never PASS; EK-03 SQ-07 Q7 HEAD needs the proof, full_proof undefined: never PAS; EK-08 HEAD on the main branch, event.before before a machinery change, sour; EK-08 t1-paths.sh fails: exit 2 |
| paths error reads as not needed | 1: EK-08 t1-paths.sh fails: exit 2 |
| age as of now | 1: EK-10 shortened when the source was one minute short of 7 days old, read 30 |
| Q1 path | 1: EK-03 SQ-01 Q1 other workflow: never PASS |
| Q1 repo | 1: EK-03 SQ-01 Q1 fork head repository: never PASS |
| Q1 event | 3: EK-03 SQ-01 Q1 event pull_request: never PASS; EK-03 SQ-01 Q1 event schedule: never PASS; EK-03 SQ-01 Q1 event pull_request_target: never PASS |
| Q2 completed | 3: EK-03 SQ-02 Q2 run in progress: never PASS; EK-03 SQ-02 Q2 only latency still running: never PASS; EK-14 the source was re-run completely after the shortened run |
| Q2 conclusion | 3: EK-03 SQ-02 Q2 run failed: never PASS; EK-03 SQ-02 Q2 run cancelled: never PASS; EK-14 the source was re-run completely after the shortened run |
| Q2 runKind | 8: EK-03 SQ-02 Q2 a gating cell failed: never PASS; EK-03 SQ-02 Q2 a warn cell failed: never PASS; EK-03 SQ-02 Q2 a cell is missing: never PASS; EK-03 SQ-02 Q2 a cell is listed twice: never PASS; EK-03 SQ-02 Q2 a matrix is not expanded: never PASS |
| Q2 blockers | 2: EK-03 SQ-02 Q2 an unmapped job: never PASS; EK-17 hostile values never forge a line |
| Q3 record | 8: EK-03 SQ-05 Q3 record is not JSON: never PASS; EK-03 SQ-05 Q3 version 1: never PASS; EK-03 SQ-05 Q3 another run_id: never PASS; EK-03 SQ-05 Q3 another sha: never PASS; EK-03 SQ-05 Q3 outcome fail: never PASS |
| Q4 content | 1: EK-03 SQ-04 Q4 a code path differs: never PASS |
| Q4 missing | 2: EK-03 SQ-04 Q4 the commit is gone: never PASS; EK-03 SQ-04 Q4 the commit is gone, with an equal tree id (D-025): ne |
| Q5 limit | 2: EK-03 SQ-06 Q5 a gate older than 7 days: never PASS; EK-10 shortened when the source was one minute short of 7 days old, read 30 |
| Q5 no start | 1: EK-03 SQ-06 Q5 a gate without started_at: never PASS |
| Q6 disqualify | 6: EK-03 SQ-08 Q6 a newer run on the same code with a failed gate: neve; EK-04 a disqualifying run that ended after the shortened run, on another br; EK-05 SQ-20 failed, then cancelled: exit 1; EK-05 SQ-21 failed, then in_progress: exit 1; EK-05 SQ-21 failed, then queued: exit 1 |
| Q6 latest attempt only | 4: EK-05 SQ-20 failed, then cancelled: exit 1; EK-05 SQ-21 failed, then in_progress: exit 1; EK-05 SQ-21 failed, then queued: exit 1; EK-06 the answer follows a later run on the same code |
| Q6 passed re-run counts | 2: EK-05 SQ-22 failed, then passed (real run 52004967031): exit 0; EK-06 the answer follows a later run on the same code |
| Q7 proof | 4: EK-03 SQ-07 Q7 HEAD needs the proof, full_proof false: never PASS; EK-03 SQ-07 Q7 HEAD needs the proof, full_proof null: never PASS; EK-03 SQ-07 Q7 HEAD needs the proof, full_proof undefined: never PAS; EK-08 HEAD on the main branch, event.before before a machinery change, sour |
| source record unreadable | 2: EK-03 SQ-05 Q3 record not downloadable: never PASS; EK-11 the record of the source is gone: exit 2, on a branch and on the main |
| fetch failure = missing | 1: EK-09 the commit is not in the clone: fetched; remote unreachable: exit 2 |
| self in list | 2: EK-18 an incomplete run list, or one without the shortened run: exit 2; EK-19 the run list ends at local now; a shortened run created later is an e |
| list complete | 1: EK-18 an incomplete run list, or one without the shortened run: exit 2 |

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; #6303 and #6278 relevant. ADRs read: #6308, #6277, #6278, #6288. Pattern #6318 applied
- Stored: entry #6325 "Prove each CI rule red by mutating a copy of scripts/, many rules in parallel" via context_correct (replaces #6318)
