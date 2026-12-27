# C8 Main status reader: `t1-main-status.js`

Tests: new `MK-` cases in `main-status.test.js`, using its `using()` fixture (bare remote and clone). Existing cases unmodified. Risks R-02, R-09, R-13. AC-13, 14, 19.

| ID | Case | Expect |
|---|---|---|
| MK-01 | Shortened push on top of a full run made on another branch | exit 0, marker `run=<source> attempt=<n> sha=<source sha> head=<shortened sha> confirmed_by=<shortened run>`; both runs printed |
| MK-02 | The same, then one and three scope-skips | exit 0, `newer_skipped` 1 and 3; the shortened run stays the answer |
| MK-03 | Each row of `brokenSources()`, with an **older green full run behind it** on the main branch | `FAIL unproven-source`, rule named, exit 1; exit 2 if the check cannot be made. The older run is never the answer |
| MK-04 | One fixture, in sequence: green; same-code failure on another branch: 1; that run re-running: 1; re-run passed: 0 | as listed |
| MK-04 | Second sequence: failure: 1; dispatch on the main branch still running: `running`, 1; passed: 0 | as listed |
| MK-05 | Code commit without a run after the shortened run, then a document push | `untested-code`, commit and path named |
| MK-06 | Source SHA on no branch (rebase merge) and absent from the clone; shortened SHA not an ancestor of the tip | 0; `not-ancestor` |
| MK-07 | Recorded base equal to the shortened SHA; base that touched machinery with a source without the proof | exit 1 for both. A base of its own SHA is never read as "proof not needed" (SR-13) |
| MK-08 | Same job list as a skip, record agrees with neither kind | `incomplete`, not passed over |
| MK-10 | Source with a latency-only re-run, record as in CY-28 | exit 0, attempt 2 cited |
| MK-09 | Exit codes 0, 1 and 2 through `just t1-main-status` | passed on |

Real: S-5 (green after a shortened merge), S-6 (scope-skip on top). The real `main` is AC-25, POST.
