# vnc-051-agent-7-risk report

Task: align RISK-TEST-STRATEGY.md with D-084 to D-092. Risk and scenario numbering and counts unchanged.

## Changes

| Decision | Place in RISK-TEST-STRATEGY.md |
|---|---|
| D-084 | R-20 scenario 3: `chown -hR` is the only repair for a root-owned store; delete/register pair dropped |
| D-089 | R-05 scenario 5, R-13 scenarios 2 and 10, Failure Modes row "Any guard refuses" |
| D-090 | R-08 scenario 3: permission checks "not determined" after a refused caller |
| D-091 | None needed: no macOS text in the file |
| D-085 to D-088, D-092 | None needed: no contradiction |
| ADR IDs | #6533 to #6537 (R-13 likelihood, SR-07); #6534 to #6536 (R-08 scenario 8, Q-12) |

No open questions.

## Knowledge Stewardship
- Queried: context_briefing -- ADRs #6536 and #6537 relevant, both read in full
- Stored: nothing novel to store -- document alignment only
