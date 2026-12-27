# ADR Index — bugfix-1119

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "bugfix-1119", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6329 | Vector index files are checked completely before hnsw_rs reads them, and before a save publishes them | Structure check on every load, `graph_sha256` and `data_sha256` in the metadata, content check for older files; any problem is an `Err`; gaps D-006 and D-007 accepted | active (replaces 6268: lower norm limit for older files, as implemented) |
| ADR-002 | 6301 | Vector data IDs are never reused; the index is saved after each compaction, and old or rejected indexes are embedded again once | IDs only go up; shared IDs dropped at load; save after compaction; "re-embedding needed" mark saved on disk, cleared only by a completed compaction | active (replaces 6270: compaction in its own task, one per process, as implemented; measured cost) |

## Cross-feature corrections made in this pass

| Entry | Action | Reason |
|-------|--------|--------|
| #6161 → #6271 (crt-005 ADR-004) | corrected, decision changed | Compaction no longer renumbers IDs or resets `next_data_id`; index saved after compaction; open defect #1118 closed (D-008, D-012) |
| #6159 → #6274 (bugfix-1099 ADR-001) | corrected, decision unchanged | Outdated #1118 references; rebuild failure visible in `context_status` (#1134); the rebuild must not clear the re-embedding mark |
| #6160 → #6275 (nxs-002 ADR-001) | corrected, decision unchanged | Open defect removed; each `hnsw_rs` upgrade must check the validator |
| #66 → #6272 (nxs-002 ADR-004) | corrected | `load` drops mappings that are missing from the graph or share a data ID |
| #5695 → #6273 (vnc-048 ADR-003) | corrected, decision unchanged | The daemon also saves after a compaction; `import` without `--slug` is at risk while a daemon runs |
