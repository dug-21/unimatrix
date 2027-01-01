# vnc-051-retro-architect Report

Mode: retrospective. No code, protocol or ADR text changed. Not committed.

## Unimatrix changes

| Entry | Change |
|---|---|
| #6558 pattern | New: printing text others can choose; `state_dirs::quote` and `escape` |
| #6559 lesson | New: the post-gate window; why the gates missed it |
| #6560 pattern | #6541 corrected: limits for printed repair commands; the escaping part moved to #6558 |
| #6561 pattern | #6498 corrected: confirmed end to end; names `SavedIndex` |
| #6562 lesson | #6353 corrected: third occurrence; permission tables |
| #6563 pattern | #6494 corrected: merged with #6539; `codex`, stdin, `docker-smoke` conditions |
| #6564 procedure | #6429 corrected: `snapshot --slug`, restart before a baseline, warnings with exit 0 |
| #6565 lesson | #4990 corrected: its HNSW explanation is contradicted by #6548 |
| #6566 lesson | #6488 corrected: child completions reached the primary again |
| #6539 pattern | Deprecated, duplicate of #6494 |
| #6543 -> Prerequisite -> #6555 | New edge: the limits for the printed `chown -hR` are only in ADR-002 |

Reviewed and kept as they are: #6506, #6538, #6540, #6544, #6545, #6548, #6549, #6550, #6551, #6553.

## ADRs

Validated by delivery: #6521, #6555, #6543, #6526, #6556, #6536, and #6529 of nan-007. None flagged for supersession. The rows of `ADR-INDEX.md` are current.

## Not checked

- sqlx-sqlite source: the crate is not in this container. #6558 relies on the security reports r2 and r3 for it.
- The stall causes come from `STALLS.md`, not from transcripts.

Unimatrix entries consulted: #3904, #4990, #5667, #6042, #6109, #6255, #6332, #6335, #6353, #6356, #6429, #6430, #6488, #6489, #6494, #6498, #6506, #6521, #6526, #6529, #6536, #6538 to #6541, #6543 to #6545, #6548 to #6551, #6553, #6555, #6556

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nothing that applied; lookups by tag `vnc-051` and searches found the entries above
- Stored: #6558 and #6559 via context_store; #6560 to #6566 via context_correct; #6539 deprecated
