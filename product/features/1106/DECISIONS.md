# Decision Register — bugfix-1106

Fixed sleeps race detached writes in audit-log and other server tests (#1106). Follow-up to #1105 D-002.

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Pre-authorize diagnosis approval? | uni-zero-bugfix may approve and proceed if diagnosis yields a fix consistent with #1105 (test-only; deadline polling / completion helper; no contract change) | human | — | Stated by human at kickoff |
| D-002 | diagnosis | Approve root cause (fixed sleeps vs detached audit writes) and architect-revised fix (Weak strong-count guard in test_support.rs, baseline right after construction; 4 audit files + 13 listener waits; helper self-tests; both injections re-run as gate item)? | Approved | uni-zero-bugfix | D-001; issue comments 8044514820, 8044704424, 8044730512 | Race reproduced (forced delay + 111/1000 under load); architect concurs with revision; reviewer approves; test-only, no contract change |
| D-003 | diagnosis | CI check against new fixed sleeps? | Add one, via a separate issue: just-recipe allowlist ratchet (`// sleep-ok:`), warn mode first, starts after the remaining-sites follow-up merges; ci.yml change goes through that issue | uni-zero-bugfix | memory: ci.yml changes via issue; design review 8044704424 | Plain lint ~47% false positives; baseline must not accept known racy sleeps |
| D-004 | diagnosis | Remaining racy sites (10 vacuous absence tests in main_tests.rs / tests/, incl. read-token denial)? | File follow-up issue; list the 10 vacuous absence tests first, read_token_observe_403_pre_dispatch_no_table_change at top | human | — | Keeps #1106 scope to named files |
| D-005 | diagnosis | Audit loss at shutdown / discarded emit errors? | Accepted: audit is fire-and-forget in this version; no issue filed | human | #579 | Loss accepted by design |
| D-006 | pre-merge | PR converts 14 listener sites, not 13 (adds `col018_context_search_creates_observation` for absence pairing) — within approval? | Yes, covered | uni-zero-bugfix | D-001, D-002 | Same test-only guard; pairing requested by design review 8044704424 |
| D-007 | pre-merge | D-003 source correction | D-003 source is ADR-012 (#6020) + design review 8044704424 (replaces memory citation); #1109 = CI ratchet, #1110 = remaining sites | uni-zero-bugfix | ADR #6020; D-003 | Grounds D-003 in an allowed source type |
| D-008 | pre-merge | Run converted set under concurrent load on final code (product review 8044730512 merge condition)? | Dropped | uni-zero-bugfix | D-002 gate; PR #1111 injection results | Post-fix injections (35→0 delayed, 12/12 late writes caught) are stronger evidence than load; load only reproduced the pre-fix race |
| D-009 | pre-merge | Security finding (absence comments overstate guard on queued observation path) deferred to #1110? | Accepted | human | — | No production caller today |
| D-010 | pre-merge | Delay-test coverage limits (insert/correct not exercised; feature-cycle no pre-fix failure)? | Accepted as known limits | human | — | Same guard; #1110 continues |
| D-011 | pre-merge | Update branch from main, re-run T1, merge? | Yes | human | — | H6 instruction |
