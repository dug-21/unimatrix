# Decision Register — bugfix-1185

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve diagnosis + fix (rate limit in `mutate_edge` before txn; early return on empty change; shared write budget; F1/F2 included) | Approved | human | — | Root cause evidenced; architect + reviewer concur |
| D-002 | diagnosis | H1: add abuse control to context_edge and stop auditing no-ops | Approved | human | — | Real inserts/removals remain audited |
| D-003 | diagnosis | H3/H11: reverse ADR #6304/#6306 no-op audit rule (bugfix-1146 D-003/D-004) | Reverse; architect applies drafted amendment | human | ADR #6304, #6306 | Audit log bounded by real mutations (KI-AUDIT) |
| D-004 | diagnosis | H7: invert no-op assertions in #1146 HTTP audit test | Accepted | human | D-003 | Follows from reversal |
| D-005 | diagnosis | H4: ship with gaps — read-tool audit rows unbounded, agent_id rotation bypass, WRITE_RATE_LIMIT=0 panic | Accepted; tracked #1186, #1187, #1188 | human | — | Out of #1185 scope; describe fix as bounding context_edge only |
