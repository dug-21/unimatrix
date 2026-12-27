# nan-033-agent-15-architect report

Task: record the known gap of D-044 (security F-1) in ADR-002.

- ADR-002: #6308 -> #6328. One bullet added under Consequences; Context, Decision and every other bullet unchanged.
- `architecture/ADR-INDEX.md`: new ID, known gap in the one-line decision, new table "Corrected during delivery".
- D-045 (security F-2, `size-ratchet`) does not concern ADR-002 and is not in it; it is tracked in #1177.

The ADR points to #1177 for the run ID: the Unimatrix content scan rejected the first attempt with "phone number detected", and the 11-digit run ID was the only number added. The ID is in `ADR-INDEX.md`.

Not changed: other documents and code comments that cite #6308 (`context_get` resolves it); ARCHITECTURE.md section 14 no. 2, which does not mention the gap.

Unimatrix entries consulted: #6308, #6249; seen in the briefing or lookup only: #6303, #6277, #6278, #6309, #6310, #6288, #6283, #6227, #6195

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 9 entries, none that changes the correction; #6249 read (results in a cancelled run)
- Stored: entry #6328 "ADR-002: One rule set decides whether a T1 run qualifies as a source" via context_correct (supersedes #6308)
- No pattern stored: how GitHub reports a job ending at its own `timeout-minutes` is unproven until the #1177 canary
