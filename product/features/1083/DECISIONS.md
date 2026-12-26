# Decision Register — bugfix-1083

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Base for investigation vs fix | Investigate on current main; before fix implementation, check for newly merged bugfixes on main and rebase if they touch affected code | human | — | parallel bugfixes merging soon |
| D-002 | diagnosis | Approve diagnosis + approach (drop client_type_map; read peer_info at tool-call time) | Approved | human | — | root cause reproduced; architect concurs |
| D-003 | diagnosis | Supersede ADR #4355, amend #4356 (H3) | Yes | human | — | map removed |
| D-004 | diagnosis | Correct ADR #4361 "non-spoofable" wording (H1) | Yes | human | — | client_type is self-declared |
| D-005 | diagnosis | Replace AC "stdio \"\" entry untouched" with "concurrent stdio/UDS session keeps its own attribution" (H7) | Yes | human | — | "" slot no longer exists |
| D-006 | diagnosis | Blank client_type on search/store/correct/tag audit rows (H4) | Fold into this fix, after architect confirms no signature change; escalate if one is needed | human | — | AC covers all HTTP tool calls |
| D-007 | diagnosis | Bridge clientInfo.name = unimatrix-mcp-bridge | Out of scope; file separate issue | human | — | AC met without it |
| D-008 | pre-fix | Rebase check (D-001) | origin/main moved to d4f80545 (#1130); no changes to affected server files; base fix branch on d4f80545 | uni-zero-bugfix | D-001 | only size-baseline file overlap |
| D-009 | testing | Size-ratchet warn main.rs 2420 vs 2405 baseline (H8) | Pre-existing; not addressed in this fix | human | — | file untouched by #1083 |
| D-010 | pr-review | Control chars in client names (security finding, H1) | Fix in this PR: strip control chars (incl. \n, \t) in client_type_from before 256 cap; all-control → None; warn on strip; 2-3 unit tests; note in ADR #6198 | human | — | single choke point; reject would change handshake behavior |
| D-011 | pr-review | Intermittent tests distill 4mib timing, import slug live pid, infra-001 test_base_score_active (H8) | Pre-existing; file one issue each | human | — | untouched by #1083 |
| D-012 | pr-review | MCP session not bound to opening token (H1) | Separate issue | human | — | no privilege gain; out of #1083 scope |
| D-013 | pr-review | context_edge may write no audit row | Verify, then file issue if confirmed | human | — | unverified reviewer claim |
| D-014 | pr-review | README.md:788 credential_type sentence; product/v2/plans/dependencies.md:13 stale client_type_map | Fix in this PR | uni-zero-bugfix | D-010 | doc correctness, no contract change |
| D-015 | pr-review | Branch 4 behind main | Update branch in same push as D-010/D-014 | uni-zero-bugfix | D-001 | single T1 rerun |
| D-016 | pr-review | Validator gate not rerun after D-010 code change (H8) | Rerun validator gate on head cc9b779c before merge | human | — | code changes require validation |
| D-017 | pr-review | Bidi overrides / zero-width / U+2028-2029 pass the client-name filter (H4) | File issue; resolve before any audit viewer ships | human | — | needs ADR change; out of #1083 scope |
| D-018 | pr-review | Gate warning: warn_on_client_name has no direct test (H4) | Add direct test in this PR | human | — | no untested gap shipped |
| D-019 | pr-review | Rerun validator gate after test-only commit 2835fcc0 (H8) | Not needed | human | — | test-only change; T1 green |
| D-020 | merge | Merge PR #1141 (H6) | Approved, squash | human | — | all gates/reviews pass |
