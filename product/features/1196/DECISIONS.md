# Decision Register — bugfix-1196

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve diagnosis and fix (split read/write windows by RateClass; combined ceiling 300→360/h per vnc-009 FR-03.2/03.3) (H1) | Approved | human | — | Root cause reproduced; architect concurs |
| D-002 | diagnosis | Include F2 (warn on rate-limited call)? | Include | human | — | In issue body |
| D-003 | diagnosis | Include #1188 (write limit 0 panics → RateLimited)? Revises bugfix-1185 D-005 (H2) | Include | human | — | Same file; architect + reviewer concur |
| D-004 | diagnosis | Include #291 correction: limiter map unbounded (no 1000-caller cap exists); rotation grows memory until restart (H2/H3) | Include: bound the map (evict empty/idle windows, hard cap; architect picks eviction vs reject-at-cap) and correct ADR #291 | human | ADR #291 | Defect in the structure this fix changes |
| D-005 | diagnosis | Include #1187 (agent_id rotation bypass)? (H2) | Exclude — separate design session, sequenced after #1145 | human | — | Needs authenticated identity binding; trust-model change |
| D-006 | diagnosis | Wording of an investigator comment on #1196 | Reposted redacted | human | — | Public repo |
| D-007 | diagnosis | File follow-up issue | Tracked in #1197 | human | — | Separate scope |
| D-008 | merge | Limit-0 wording in README/CHANGELOG (H4) | Fix in this PR: name the four rate-checked write tools; state limit 0 is not a read-only switch | human | — | Docs-only; no gap shipped |
| D-009 | merge | Disclosure wording of register entries | Reword D-007 rationale to neutral ("tracked in #1197") | human | — | PR is public |
| D-010 | merge | Merge PR #1203 (H6) | Approved, after D-008/D-009 edits and re-check of head | human | — | Gates, T1, security review pass |
| D-011 | merge | agent_registry enrollment growth (pre-existing) | Fold into #1187 design scope | human | — | Same root cause: self-declared agent_id |
