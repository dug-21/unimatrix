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
