# Decision Register — bugfix-1105

Flaky test: `test_usage_context_current_phase_propagates_to_feature_entry` (#1105).

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve root cause (test-only race: fixed 100 ms sleep vs detached spawned writes) and `flush()` fix with N1–N3? | Approved | uni-zero-bugfix | ADR #101; issue comments 8042800918, 8042843905, 8042867326 | Panic reproduced on original code (1/600) and forced-delay (19/27 fail → 0/27 with flush); architect concurs; test-only, no contract change |
| D-002 | diagnosis | File follow-up for same race in audit-log tests + other fixed sleeps (uds/listener.rs) + CI guard? | File separate issue; out of this fix's scope | uni-zero-bugfix | D-001; reviewer stance 8042867326 | Not covered by `flush()`; keeps bugfix scope narrow |
| D-003 | diagnosis | File low-priority issue for production vote-ordering hazard (unreproduced)? | File separate issue, low priority | uni-zero-bugfix | architect review 8042843905 | Code-read finding; not part of #1105 expected behavior |
| D-004 | pre-merge | Independence check flagged D-002: possible audit-write loss at shutdown was dropped from #1106 | Escalated to human as H4/H1; pending | — | D-002; independence check | Unverified possible audit-log gap is a security-posture / accepted-gap question |
| D-005 | pre-merge | D-004 audit-write-at-shutdown follow-up; merge PR #1108? | Covered by #1106; merge after branch update and green T1 | human | D-004 | Human: "1106 has the audit issue already"; complete the merge |
