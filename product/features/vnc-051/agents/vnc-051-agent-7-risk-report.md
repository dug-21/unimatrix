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

# Second pass: D-110, D-111

| Decision | Place in RISK-TEST-STRATEGY.md |
|---|---|
| D-110 | R-12 scenarios 4 and 6, R-14 scenario 2 ("with little space" dropped), Integration Risks "Slug-only and shared steps", Failure Modes row "Free space cannot be determined", SR-05 |
| D-111 | None needed: R-16 scenario 3 does not say which form is tested |
| ADR ID | #6527 to #6552 (R-07 likelihood, SR-02) |

Outside this request, not changed:
- Stale IDs per D-100: #6537 is now #6542, #6531 is now #6543.
- D-098 (a linked store base or `archive` does not count as a limit for repair commands) is not reflected in R-05 scenario 5, R-13 scenarios 2 and 10, and the Failure Modes row "Any guard refuses".

Unimatrix entries consulted: #6552 (read in full).

# Third pass: D-098, D-100

The two points listed above as "not changed" are now fixed, as requested by the launching agent.

| Decision | Place in RISK-TEST-STRATEGY.md |
|---|---|
| D-098 | R-05 scenario 5, R-13 scenarios 2 and 10, Failure Modes row "Any guard refuses" |
| D-100 | #6537 to #6542 (R-13 likelihood, SR-07); #6531 to #6543 (R-05 scenario 9, SR-10, Q-12) |

Unimatrix entries consulted: #6542, #6543 (read in full).

# Fourth pass: D-116, D-117

| Decision | Place in RISK-TEST-STRATEGY.md |
|---|---|
| D-116 | R-05 scenario 5, R-13 scenarios 2 and 10, Edge Cases (`HOME` through a link), Failure Modes row "Any guard refuses" |
| D-117 | R-06 scenario 3 |

Open: the ADR-002 amendment was not in ADR-INDEX.md yet. #6542 (R-13 likelihood, SR-07) needs the new ID once it is stored.

Unimatrix entries consulted: #6542, #6545 (read in full).
