# Retro report: bugfix-1083-retro-architect

Mode: retrospective. PR #1141, squash b4bcd9f2. No source changed.

## Unimatrix changes
| Entry | Change |
|---|---|
| #6199 → #6251 (pattern) | Client name must be stripped, then capped; names the `client_type_from` helper |
| #1369 → #6252 (convention) | Handler pipeline brought up to date; explicit audit step added |
| #6185 → #6253 (lesson) | Waiters must be bounded and checked first; `gh run list` 2.23 has no `--commit` |
| #6254 (pattern, new) | Service audit rows use `..audit_ctx.event_base()` |
| #6255 (lesson, new) | A fix that makes a dead field live adds untrusted input |
| Edge | #6196 → Prerequisite → #6239: #6196 states only the length cap; the stripping rule is in #6239 |

## ADR status
Validated: #6196, #6239, #6240, #6201. None flagged for supersession.

## Corrections to the session record
- Stall 1 was not a stall: the developer was still running the workspace tests when the backstop fired.
- Stall 2: the T1 waiter used `gh run list --commit`, which gh 2.23.0 does not have, in a loop with no timeout. It could never end. T1 finished at 15:26; the backstop fired at 17:40.
- The gate rerun on cc9b779c had a clean local `just ci-pr` (exit 0). The first three runs were not clean.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- vnc-014 ADRs, #6189, prior bugfix lessons
- Unimatrix entries consulted: #6189, #6196, #6199, #6200, #6201, #6239, #6240, #6241, #1369, #4321, #4357, #4372, #4389, #4393, #6134, #6147, #6183, #6185
- Stored: #6254 "Build service-layer audit rows with ..audit_ctx.event_base(), never ..AuditEvent::default()", #6255 "When a fix makes a dead field live, review it as new untrusted input"; corrected #6251, #6252, #6253
