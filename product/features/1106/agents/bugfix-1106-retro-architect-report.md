# Retro Report: bugfix-1106-retro-architect

Mode: retrospective. Issue #1106, PR #1111 (merged).

## Knowledge changes
| Entry | Change |
|---|---|
| #6142 (was #6131, #6139) lesson: wait for detached writes with ReleaseWatch | Names the shipped guard and its location, final injection results, comment wording, visibility limit |
| #6140 (was #6135) lesson: repro and injection loops can report results without testing anything | Adds hook log, no-delay control, failure-reason check, zero-failure rows |
| #6141 (was #6030) procedure: integration test harness | Adds step 0: pytest check and virtualenv before `just ci-pr` (#6067) |

No new entries. No typed edges asserted.

## ADRs
None created in this cycle. D-005 (audit loss at shutdown accepted) has no ADR; human decision needed.

## Process findings (for the human, not stored)
1. The Phase 3 tester prompt in `uni-bugfix-protocol.md` has no slot for conditions from the approved diagnosis, so D-002's injection gate was missed on the first pass.
2. `uni-validator.md` makes a missing `Unimatrix entries consulted` line a REWORKABLE FAIL, but agents put it in their return, which the validator cannot see. The bugfix gate checks issue comments only.
3. The shipped guard is `cfg(test)` and `pub(crate)`, so `main_tests.rs` (in #1110) cannot use it as is.

Unimatrix entries consulted: #6131, #6135, #6132, #6129, #6136, #6137, #4881, #4884, #4379, #6030, #6067, #2262, #6125, #6127

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- existing entries cover the async-wait, notification-routing and virtualenv findings
- Stored: nothing new; corrected #6131 -> #6142, #6135 -> #6140, #6030 -> #6141 via context_correct
