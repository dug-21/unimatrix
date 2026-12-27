# nan-033 C8 main status reader: agent report (nan-033-agent-11-c8)

## Files (not committed)
- `scripts/ci/t1-main-status.js` (118 lines)
- `scripts/ci/test/main-status.test.js` (421 lines): 13 new tests, MK-01 to MK-10; existing cases unchanged

No shared file was changed.

## Results
- `just ci-selftest`: 698 pass, 0 fail (282 s, machine under load). The tree held the unfinished work of C2, C6 and C7 at that time.
- `just size-ratchet-gate`: PASS

## Notes
- An API or fetch failure while the source is checked is exit 2 (`; retry, or dispatch T1 on main`). It has its own test without an ID, as has a record from another attempt.
- MK-06 is in two tests: the source SHA on no branch is covered with MK-01.
- MK-03 is one test that loops over all `brokenSources()` rows and stops at the first wrong one. It is the slowest test (72 s under a load of about 90).
- MK-01 to MK-10 use synthetic `carried` records (`carriedRun()`).

## Deviations
None from the pseudocode.

## Red proof (NFR-04)
Each rule was removed alone in a copy of `scripts/`, and the 13 new tests were run. All 24 were red; the control was green. For the Q rows, MK-03 shows that at least one row of that rule is red, not each row. Test names are cut.

| Rule removed | Red tests |
|---|---|
| carried passed over | MK-01, MK-06 a shortened push is answered by its source, a c; MK-02 one and three scope-skips on top: the shortened run st; MK-03 a source that breaks one rule: unproven-source, never ; MK-04 a later failure on the same code: red until that run i; MK-04 a later failure on the same code: red until a dispatch; MK-05 a code commit without a run after the shortened run ->; MK-06 the shortened SHA must be on the main branch and the t; a check of the source that cannot be made -> 2, never the ol; MK-07 the recorded base: its own SHA fails; a change that ne; a shortened run whose record is from another attempt is unpr; MK-10 a source whose latency alone was re-run is cited with ; MK-09 exit codes for a shortened run pass through just |
| carried read as full, source not checked | MK-01, MK-06 a shortened push is answered by its source, a c; MK-02 one and three scope-skips on top: the shortened run st; MK-03 a source that breaks one rule: unproven-source, never ; MK-04 a later failure on the same code: red until that run i; MK-04 a later failure on the same code: red until a dispatch; a check of the source that cannot be made -> 2, never the ol; MK-07 the recorded base: its own SHA fails; a change that ne; a shortened run whose record is from another attempt is unpr; MK-10 a source whose latency alone was re-run is cited with ; MK-09 exit codes for a shortened run pass through just |
| carried read as scope-skip | MK-01, MK-06 a shortened push is answered by its source, a c; MK-02 one and three scope-skips on top: the shortened run st; MK-03 a source that breaks one rule: unproven-source, never ; MK-04 a later failure on the same code: red until that run i; MK-04 a later failure on the same code: red until a dispatch; MK-05 a code commit without a run after the shortened run ->; MK-06 the shortened SHA must be on the main branch and the t; a check of the source that cannot be made -> 2, never the ol; MK-07 the recorded base: its own SHA fails; a change that ne; a shortened run whose record is from another attempt is unpr; MK-10 a source whose latency alone was re-run is cited with ; MK-09 exit codes for a shortened run pass through just |
| unproven source passed over / verdict of checkShortened ignored | MK-03 a source that breaks one rule: unproven-source, never ; MK-04 a later failure on the same code: red until that run i; MK-04 a later failure on the same code: red until a dispatch; MK-07 the recorded base: its own SHA fails; a change that ne; a shortened run whose record is from another attempt is unpr; MK-09 exit codes for a shortened run pass through just |
| none (control) | GREEN # pass 13 |
| record of neither kind accepted as carried | MK-08 the job list of a skip and a record of neither kind -> |
| live attempt not read | a check of the source that cannot be made -> 2, never the ol; a shortened run whose record is from another attempt is unpr |
| record of neither kind passed over | MK-08 the job list of a skip and a record of neither kind -> |
| ancestor check on the source / dropped for carried | MK-06 the shortened SHA must be on the main branch and the t |
| tip check dropped for carried | MK-06 the shortened SHA must be on the main branch and the t |
| untested-code dropped for carried | MK-05 a code commit without a run after the shortened run -> |
| record error passed over | a check of the source that cannot be made -> 2, never the ol |
| Q1 origin | MK-03 a source that breaks one rule: unproven-source, never  |
| Q2 status | MK-03 a source that breaks one rule: unproven-source, never  |
| Q2 result | MK-03 a source that breaks one rule: unproven-source, never  |
| Q3 record | MK-03 a source that breaks one rule: unproven-source, never  |
| Q4 missing commit | MK-03 a source that breaks one rule: unproven-source, never  |
| Q4 content | MK-03 a source that breaks one rule: unproven-source, never  |
| Q5 age | MK-03 a source that breaks one rule: unproven-source, never  |
| Q5 unusable start | MK-03 a source that breaks one rule: unproven-source, never  |
| Q6 later failure | MK-03 a source that breaks one rule: unproven-source, never ; MK-04 a later failure on the same code: red until that run i; MK-04 a later failure on the same code: red until a dispatch; MK-09 exit codes for a shortened run pass through just |
| Q6 only the last attempt | MK-04 a later failure on the same code: red until that run i |
| Q7 full_proof | MK-03 a source that breaks one rule: unproven-source, never ; MK-07 the recorded base: its own SHA fails; a change that ne |
| ADR-004 base equal to the commit | MK-07 the recorded base: its own SHA fails; a change that ne |
| ADR-003 recorded attempt | a shortened run whose record is from another attempt is unpr |

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; #6313 (maintenance.auto in git fixtures) applied. ADRs read: #6310, #6308, #6278, #6277
- Stored: entry #6319 "Make only the fetch of one commit id fail in a git fixture: protocol.version 0" via context_store
