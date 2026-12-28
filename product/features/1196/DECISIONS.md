# Decision Register — bugfix-1196

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve diagnosis and fix (split read/write windows by RateClass; combined ceiling 300→360/h per vnc-009 FR-03.2/03.3) (H1) | Approved | human | — | Root cause reproduced; architect concurs |
| D-002 | diagnosis | Include F2 (warn on rate-limited call)? | Include | human | — | In issue body |
| D-003 | diagnosis | Include #1188 (write limit 0 panics → RateLimited)? Revises bugfix-1185 D-005 (H2) | Include | human | — | Same file; architect + reviewer concur |
| D-004 | diagnosis | Include #291 correction: limiter map unbounded (no 1000-caller cap exists); rotation grows memory until restart (H2/H3) | Include: bound the map (evict empty/idle windows, hard cap; architect picks eviction vs reject-at-cap) and correct ADR #291 | human | ADR #291 | Defect in the structure this fix changes |
| D-005 | diagnosis | Include #1187 (agent_id rotation bypass)? (H2) | Exclude — separate design session, sequenced after #1145 | human | — | Needs authenticated identity binding; trust-model change |
| D-006 | diagnosis | Investigator comment discloses unfixed gaps on public repo | Delete and repost redacted | human | — | Edit history would retain original |
| D-007 | diagnosis | File HTTP hook-route rate-limit coverage issue (neutral wording) | Filed separately | human | — | Needs own limit decision |
