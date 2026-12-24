# Stalls — bugfix-1105

| Timestamp | Phase | Child | Step | Note |
|-----------|-------|-------|------|------|
| 2026-12-24 | test execution | uni-tester | awaiting T1 51647666219 / `just ci-pr` | SM returned to primary while CI was queued instead of waiting; primary watched the run and resumed the SM on success |
| 2026-12-24 | test execution | uni-tester (a79bcf15) | after tester completion | SM reported 'waiting on tester' though tester had completed; resumed with 'Child uni-tester returned; continue from Gate 3c'. Second firing.
| 2026-12-24 | test execution | uni-tester (a79bcf15) | after tester final report | Tester completion notified primary, not SM; resumed SM to continue to Gate 3c. Third firing.
