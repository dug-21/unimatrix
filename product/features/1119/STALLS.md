# STALLS — bugfix-1119

| Timestamp | Phase | Child | Step |
|---|---|---|---|
| 2026-12-27T01:19:31Z | 3 (test) | tester | SM stopped saying it was waiting for the tester, with no live children; resumed |
| 2026-12-27T01:27:51Z | 3 (test) | tester | CORRECTION to previous row: false positive. The tester was alive (its just ci-pr and T1 runs were active), but the SM's completion notification read as if no children were live. Retro: the backstop can't tell an SM waiting on a live child from a stalled one |
