# Stalls — vnc-051

| Timestamp (UTC) | Phase | Child | Step | Note |
|---|---|---|---|---|
| 2027-01-01T01:41:54Z | delivery, pre-Gate 3c | full rerun (release build) | rerun → Gate 3c | SM stopped with "Waiting" and no live children; resumed |
| 2027-01-01T12:57:58Z | delivery, D-131/D-132 fix | security-fix-2 agent | commit → full rerun → Gate 3c | Child's completion reached the primary; SM resumed to continue |
| 2027-01-01T19:51:10Z | delivery, final Stage 3c rerun (D-138) | Stage 3c tester | tester done → Gate 3c | Tester's final completion reached the primary; SM resumed to run Gate 3c |
