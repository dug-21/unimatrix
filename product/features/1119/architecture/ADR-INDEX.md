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
| ADR-001 | 6376 | Vector index files are checked completely before hnsw_rs reads them, and before a save publishes them | Structure check on every load, `graph_sha256` and `data_sha256` in the metadata, content check for older files; any problem is an `Err`; gaps D-006 and D-007 accepted | active (replaces 6329, which replaced 6268: lower norm limit for older files, as implemented; 6376 adds the ID counter exception to point 6, bugfix-1182) |
| ADR-002 | 6375 | Vector data IDs are never reused; the index is saved after each compaction, and old or rejected indexes are embedded again once | IDs only go up; shared IDs dropped at load; save after compaction; "re-embedding needed" mark saved on disk, cleared only by a completed compaction | active (replaces 6301, which replaced 6270: compaction in its own task, one per process, as implemented; measured cost; 6375 adds the 2^62 ID limit and reads entries after the slot is taken, bugfix-1182) |

## Cross-feature corrections made in this pass

| Entry | Action | Reason |
|-------|--------|--------|
| #6161 → #6271 (crt-005 ADR-004) | corrected, decision changed | Compaction no longer renumbers IDs or resets `next_data_id`; index saved after compaction; open defect #1118 closed (D-008, D-012) |
| #6159 → #6274 (bugfix-1099 ADR-001) | corrected, decision unchanged | Outdated #1118 references; rebuild failure visible in `context_status` (#1134); the rebuild must not clear the re-embedding mark |
| #6160 → #6275 (nxs-002 ADR-001) | corrected, decision unchanged | Open defect removed; each `hnsw_rs` upgrade must check the validator |
| #66 → #6272 (nxs-002 ADR-004) | corrected | `load` drops mappings that are missing from the graph or share a data ID |
| #5695 → #6273 (vnc-048 ADR-003) | corrected, decision unchanged | The daemon also saves after a compaction; `import` without `--slug` is at risk while a daemon runs |

## Corrections made in bugfix-1182 (#1182, #1183)

| Entry | Action | Reason |
|-------|--------|--------|
| #6329 → #6376 (ADR-001) | corrected, decision unchanged | Point 6: the check does not cover the ID counter |
| #6301 → #6375 (ADR-002) | corrected, decision unchanged | Points 1 and 5 and one consequence: ID limit of 2^62, entries read after the slot is taken; remaining gap is #1191 |
| #2602 → #6377 (nan-007 ADR-001) | corrected, decision unchanged | `snapshot` also refuses project data directories |
| #6377 → #6388 (nan-007 ADR-001) | corrected in bugfix-1182 retro, decision unchanged | Known gap: guard misses a project whose `vector/` is a link elsewhere (security finding 1, D-006); closed by #1190 |

## Corrections made in bugfix-1190 (#1190)

| Entry | Action | Reason |
|-------|--------|--------|
| #6388 → #6410 (nan-007 ADR-001) | corrected, rule added | `snapshot` refuses if anything exists at `vector` next to `--out`, creates it before the database, and checks the links of projects under the same base; known gaps rewritten (bugfix-1190 D-004 to D-006) |
| #6410 → #6415 (nan-007 ADR-001) | corrected, decision unchanged | The link check covers only a `vector` that is itself a link; a new directory directly under the data base is allowed; one known gap added |
| #6415 → #6416 (nan-007 ADR-001) | corrected, decision unchanged | Known gap added: a real `vector/` whose files are dangling links to where `snapshot` writes (PR #1202 security finding 2, D-009); D-011 gap marked as accepted |
