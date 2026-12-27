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
| ADR-001 bugfix-1146 | 6304 | `context_edge` audit row shape | One row per successful call, including no-ops; seven metadata keys always present, additive-only; rows decoded before commit, audit emitted after | active |
| ADR-002 bugfix-1146 | 6312 | `context_cycle_review` capability | Requires `Write`, checked once at entry; no per-branch gates and no read-only path | active (corrects 6305) |
| ADR-009 vnc-015 | 6306 | `context_edge` tool design | Adds the audit step; SQL errors are returned in all modes; one sqlx transaction per call | active (corrects 4430) |
| ADR-008 vnc-015 | 6307 | `EDGE_SOURCE_AGENT` constant | Constant unchanged; the caller is recorded in `audit_log`, not inferred from the source entry | active (corrects 4425) |
| ADR-001 vnc-002 | 6289 | `insert_with_audit` placement | Audit row is written after commit, not in the same transaction | active (corrects 84) |
| ADR-003 vnc-006 | 6290 | StoreService write and audit | StoreService emits its audit row after commit; not atomic | active (corrects 267) |
