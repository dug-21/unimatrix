# bugfix-1119-retro-architect report

Mode: retrospective. Feature: bugfix-1119 (PR #1181, issues #1119, #1118, #1134).

## 1. Patterns
- New #6359 "Check a dependency's files yourself before its loader reads them, and run the same check on a save before publishing" (generic form of ADR #6329).
- Skipped: monotonic never-reused ID; already generic in lesson #6361 takeaway 1.
- #6326 (infra-001 shutdown SIGKILL): kept, good quality.

## 2. Procedures
- Updated #6141 -> #6362: how a test enters the T1/ci-pr gate (smoke marker, D-014) and the T1 time budget (16.7 of 20 min).
- Child-process damage testing stays in lesson #6360; rebase re-gate already covered by #6350.

## 3. ADR status
- #6329 ADR-001: validated (entry-point rule added during testing, already in the ADR).
- #6301 ADR-002: validated. Flag: point 6 cites superseded #6268 (resolves to #6329). Flag: point 1 does not bound a metadata `next_data_id` near `i64::MAX` (security finding 1, #1182); correct the ADR when #1182 lands.
- #6271 (crt-005 ADR-004): cites superseded #6270 (resolves to #6301). No action.
- None flagged for supersession.

## 4. Lessons
- Corrected #6297 -> #6360: damage families the corpus needs (zeroed tail at original size; each file of a set missing); a valid input that fails downstream is a validator gap, test the error path in process. Both testing rework rounds (4b, entry point) map here.
- Corrected #6267 -> #6361: status line said "diagnosis only"; now fixed by PR #1181.

## 5. Retrospective findings
- sleep_workarounds 26, coordinator_respawns 20, stall false positive: recurrence of #6253; cause is protocol text (process findings 1-2), not missing knowledge.
- session_timeout 7.9h: human wait; no action.
- context_load 244 KB in testing: no lesson stored.

## 6. Relationship edges
None; bar not met.

## 7. Process findings
See final return to the retro coordinator.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6329, #6301, #6267, #6297, #6326, #6191, #6271, #6274; searches found #6253, #6141, #6350
- Stored: #6359 pattern; corrections #6297->#6360, #6267->#6361, #6141->#6362
