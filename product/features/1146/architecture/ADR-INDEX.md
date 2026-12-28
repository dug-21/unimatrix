# ADR Index — bugfix-1146

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List the ADRs created for this fix:**
`context_lookup({"category": "decision", "topic": "bugfix-1146", "agent_id": "<your agent type>"})`

The corrected ADRs keep their original topics (`vnc-015`, `vnc-002`, `vnc-006`).

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 bugfix-1146 | 6402 | `context_edge` audit row shape, one row per call that changes the graph | One row per call that removes or inserts at least one edge row, none for a no-op, rejected call or SQL error; seven metadata keys always present, additive-only; rows decoded before commit, audit emitted after | active (corrects 6372, 6304; #1185, #1196) |
| ADR-002 bugfix-1146 | 6368 | `context_cycle_review` capability | Requires `Write`, checked once at entry; no per-branch gates and no read-only path | active (corrects 6312, 6305) |
| ADR-009 vnc-015 | 6419 | `context_edge` tool design, with write rate limit | Write rate limit after validation and before the transaction, in one per-caller write window shared with store, correct and tag, separate from searches and briefings; a limit of 0 refuses every call to the four rate-checked write tools; audit step only when an edge row changed; SQL errors are returned in all modes; one sqlx transaction per call | active (corrects 6404, 6389, 6373, 6306, 4430; #1185, #1196) |
| ADR-008 vnc-015 | 6307 | `EDGE_SOURCE_AGENT` constant | Constant unchanged; the caller is recorded in `audit_log`, not inferred from the source entry | active (corrects 4425) |
| ADR-001 vnc-002 | 6289 | `insert_with_audit` placement | Audit row is written after commit, not in the same transaction | active (corrects 84) |
| ADR-003 vnc-006 | 6290 | StoreService write and audit | StoreService emits its audit row after commit; not atomic | active (corrects 267) |
