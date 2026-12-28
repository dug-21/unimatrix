# Decision Register — bugfix-1211

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Run the real posture smoke against a built image? | Yes, in this session at test phase if Docker is available. If it can't run, escalate as H4. Tag timing is not a session concern. | uni-zero-bugfix | memory: release-scoping-not-session-concern; authority H4 | missing real-run evidence would be an accepted gap |
| D-002 | diagnosis | Other `docker logs \| grep -q` sites, restart-wait log match, tokens issued after gate 1 | File a follow-up issue; keep them out of this fix | uni-zero-bugfix | issue #1211 Expected; authority H2 | they fail red, not green; including them would widen scope |
| D-003 | diagnosis | Approve diagnosis + fix (lib lines 46-50 + logic test, arch notes 1-3)? | Approved | human | — | H1: security gate change |
| D-004 | pr-review | Merge PR #1215? | Approved, on condition the follow-up items are filed first | human | — | H6 |
| D-005 | pr-review | Accept that the logic test runs only by hand until #1063 | Accepted, as part of the conditional merge approval | human | — | H4 |
| D-006 | pr-review | Split #1213 item 3 (tokens issued after gate 1 are never scanned) into its own issue | Yes, file it before merging | human | — | H2 |
