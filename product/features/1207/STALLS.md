# Stalls — bugfix-1207

| Timestamp | Phase | Child | Step |
|-----------|-------|-------|------|
| 2026-12-28 | test execution | uni-tester (awaiting `just ci-pr`) | SM went idle with no live children while saying the tester was waiting; resumed to verify. False positive: tester alive, `just ci-pr` + T1 running; SM idle by design. Retro: completion-notice wording misled the backstop |
