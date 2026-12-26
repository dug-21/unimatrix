# ADR Index — bugfix-1081

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "bugfix-1081", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6172 | mcp-bridge failure contract | Reply id always from the request; status before content type; error body read only for 404, every other >= 400 replies at once unread; fixed disclosure-safe texts, `err.code` on stderr only; 15 s `initialize` deadline; one stderr line per failure class; exit 1 at EOF after a failed `initialize` (D-002, D-003, D-004). Corrected from 6152 after PR #1124 security finding 1 | active |

Corrected prior ADR (topic `vnc-027`, not listed by the lookup above): vnc-027 ADR-005 hook-client size gate 5372→6153→6177. Limits are now 115,500 stripped / 203,700 raw (D-006).
