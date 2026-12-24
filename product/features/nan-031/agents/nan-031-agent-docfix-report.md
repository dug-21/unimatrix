# nan-031-agent-docfix Report

Task: align design documents with D-046 and D-044, and the brief's Build Order with ARCHITECTURE section 3.

| File | Lines | Change |
|---|---|---|
| `specification/SPECIFICATION.md` | 169 | AC-18: job timeouts and macOS step limits proven by one-time Stage 3c commands, output in `testing/RISK-COVERAGE-REPORT.md`; accepted cost added to the "does not show" column |
| `ACCEPTANCE-MAP.md` | 24 | Same, with the cost as a `Limit:` |
| `RISK-TEST-STRATEGY.md` | 322 | R-18 scenario 1: same proof change |
| `IMPLEMENTATION-BRIEF.md` | 79-82, 85 | Build Order steps 1-4 and the no-push rule match ARCHITECTURE section 3. Component Map untouched |

The 270 s deadline fixtures and the hung-file canary are unchanged. No ADR changed.

## No edit needed

- D-044: none of the four documents names `c14-opencode`. `c14-verifier` (RISK-TEST-STRATEGY line 269, brief line 177) concerns the UDS clock, not a suite mode.
- The brief has no fixture wording for AC-18 (lines 45, 137, 347 checked).

## Open points

- `pseudocode/suite-modes-runner.md` line 32 still calls `c14-opencode` an open point against ARCHITECTURE section 7. Outside this task's files.
- RISK-TEST-STRATEGY R-18 scenario 5 is still marked (L), but part of it relies on the workflow step limit ending a step, which a local fixture cannot run. D-046 does not cover it; not changed.

Unimatrix entries consulted: #6078, #6086, #6072

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 14 entries; #6078 relevant (no workflow-lint selftest). #6086 and #6072 read from ADR-INDEX.
