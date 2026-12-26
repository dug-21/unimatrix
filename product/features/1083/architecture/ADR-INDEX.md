# ADR Index — bugfix-1083

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

This bugfix created no new ADRs. It corrected existing ones, which keep their original topics.

**List the ADRs corrected here (vnc-014):**
`context_lookup({"category": "decision", "topic": "vnc-014", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| vnc-014 ADR-001 | 6196 | Session client_type is read from rmcp peer_info() | Read `peer_info()` at tool-call time, cap at 256 chars on read, no server-side map; carried to service audit events in `AuditSource::Mcp`; `context_tag` uses the `agent_attribution` column only (D-002, D-003, D-006). Corrected from 4355 | active |
| vnc-014 ADR-002 | 6240 | `initialize` override for clientInfo.name diagnostics | Override only WARNs when the name is empty, has control characters stripped, or is over-long, and sets `peer_info` when unset (D-003, D-010). Corrected 4356→6197→6240 | active |
| vnc-014 ADR-007 | 6239 | Two-field attribution model | Model unchanged; `agent_attribution` is client-declared and fixed per session, not authenticated; control characters are stripped before the 256-char cap (D-004, D-010). Corrected 4361→6198→6239 | active |
| ass-107 ADR-001 | 6201 | Defer stateless serving; rmcp 3.x as its own feature | Decision unchanged; stale `client_type_map` mention removed from Context. Corrected from 5822 | active |

Binding, unchanged: vnc-014 ADR-003 (4357, Seam 2 signature); vnc-045 ADR-009 (5610, `context_tag` audit metadata is retrofit-locked).

Corrected patterns: 4708→6199 (read `peer_info()`, not a session-id map); 4388→6200 (audit `session_id` source).
