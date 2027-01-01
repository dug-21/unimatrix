# vnc-051-agent-17-spec-escaping

D-130: one FR and one AC for the escaping of untrusted text. Not committed.

## Changes

| ID | Where | Content |
|---|---|---|
| FR-40 | SPECIFICATION.md, "Hardening and compatibility", after FR-38 | What is untrusted, which characters are escaped, accepted space runs |
| AC-51 | SPECIFICATION.md, "Added by this specification"; ACCEPTANCE-MAP.md | Same criterion and verification text in both |

AC-51 names six tests. All six exist in the working tree; they were not run here.

Follow-up, on request: the AC intro, a new FR-36 row and AC-22 in SPECIFICATION.md (AC-22 also in the map), the ranges in IMPLEMENTATION-BRIEF.md and test-plan/OVERVIEW.md, and an AC-51 row in the latter. U+2029 added to FR-40 and AC-51.

## Interpretations

1. D-132 names classes, not code points. FR-40 lists the code points as a minimum, extended by D-133 with U+061C, U+00AD, U+2061 to U+2064 and U+E0000 to U+E007F, and by D-136 with every Cf character, the variation selectors and the Hangul fillers, and by D-138 with U+034F, U+180B to U+180D, U+180F, U+17B4 and U+17B5.
2. The same set applies to SQLite error texts. The code does this too. By D-139, FR-40 and AC-51 also state how error text that is not valid UTF-8 is handled.

## Still open

- test-plan/OVERVIEW.md line 3 cites "DECISIONS.md up to D-128" and ADRs #6554 and #6552, which D-129 replaced with #6555 and #6556.
- The plan files named in its AC-51 row have no AC-51 scenario yet.

Unimatrix entries consulted: #6555, #6109, #3904

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR-002 #6555 (printed paths and commands), pattern #6109 and lesson #3904 (escape every untrusted field) bear on this task
