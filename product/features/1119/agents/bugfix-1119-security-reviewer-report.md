# Security Review: bugfix-1119-security-reviewer

PR #1181, HEAD `37c4ec13` (#1119, #1118, #1134). Full diff against `origin/main` read cold, plus the changed production sources and the `hnsw_rs` 0.3.5 loader.

## Risk Level: low

## Summary
The change reduces risk: `hnsw_rs` no longer reads unchecked files. I found no blocking issue. Four low findings, two of them reproduced in a scratch copy of the branch.

## Findings

### 1. A `next_data_id` at the limit makes the boot fallback fail too
- **Severity**: low
- **Location**: `crates/unimatrix-vector/src/data_ids.rs:63` (`next_free`), `metadata.rs:61`, `index.rs:393` (`allocate_data_id`)
- **Description**: `next_data_id=9223372036854775807` in the metadata is accepted. The next stored entry gets that ID in `vector_map`. After that, `load` and `empty_for_store` both return `no free data IDs`, so `open_vector_index` returns `Err`. In multi-project mode `main.rs` passes that error on with `?`, so one project stops the start for all. Deleting the vector directory does not help, because the ID is in the database.
- **Reproduced**: load `Ok`, two inserts `Ok`, dump `Err`, reload `Err`, fallback `Err`.
- **Reach**: needs write access to the project files. A flipped digit in a normal ID cannot produce the value.
- **Recommendation**: reject metadata values far below the limit (for example above 2^62), and let the empty start ignore such IDs instead of failing.
- **Blocking**: no

### 2. Failed saves leave temporary files that are never removed
- **Severity**: low
- **Location**: `crates/unimatrix-vector/src/persistence.rs:36` (`Staged::remove`)
- **Description**: `hnsw_rs` writes `.unimatrix.tmp.hnsw.*` before the rename to the staged names. `Staged::remove` deletes only the staged names. If the write or the first rename fails, or the process is killed, the files stay. For a loaded index `hnsw_rs` then picks a new name (`.unimatrix.tmp-<n>`), so each failure can add another pair, each up to the size of the index. The leftovers existed before; saves now also run after each compaction, so a full disk can be hit repeatedly.
- **Reproduced**: three failed saves left three pairs.
- **Recommendation**: under `save_lock`, delete `.unimatrix.tmp*` files before each save.
- **Blocking**: no

### 3. Waiting compactions hold all entry texts, and an old entry list
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/services/index_compaction.rs:50-67, 85`
- **Description**: the title and content of every active entry are copied before `COMPACTION_SLOT` is taken. Several projects can wait after an upgrade, so memory grows with their number, against the comment at line 14. An entry quarantined while its project waits gets a vector again until the next prune pass. It does not reach search results: `search.rs` filters quarantined entries on every path (lines 720, 991, 1142). From reading, not measured.
- **Recommendation**: take the slot first, then read the active entries.
- **Blocking**: no

### 4. `snapshot` still uses the metadata `basename` unchecked
- **Severity**: low, existing code outside this diff
- **Location**: `crates/unimatrix-server/src/snapshot.rs`, `copy_vector_files`
- **Description**: `load` now accepts only `unimatrix` and `unimatrix-<digits>`. The snapshot command joins the raw value into its source and destination paths, so `../` or an absolute path leaves the directory. The name must end in `.hnsw.graph` or `.hnsw.data`, and the attacker needs write access to the vector directory.
- **Recommendation**: follow-up issue; use the same name check.
- **Blocking**: no

### Notes
- The metadata file has no checksum of its own. Damage there can lose the `reembed_pending` line or set `point_count=0`; the result is slower repair, not a crash or a wrong ID.
- `README.md` says `context_status` is "Admin only"; `tools.rs` requires only Read (existing mismatch). The new `graph_rebuild_error` therefore reaches Read callers. Its text has counts, dimensions or an OS error, and a fixed text for panics: no paths or entry content.

## Checks

| Concern | Result |
|---|---|
| Deserialization | Every count is compared with the file size before use; links, ranks, entry point, norms and end of file are checked. I found no field that `hnsw_rs` trusts and the check skips. The structure check also runs when checksums match |
| Path traversal | `basename` allowlist in `load`; both files must be regular files. See finding 4 |
| Injection | No new SQL, shell or format input |
| Access control | No capability change; no new tool parameter |
| Error handling | No new `unsafe`, `unwrap` or panic in production code; panics on the inference pool are contained |
| Locks | `graph` is always taken before `id_map`; no reverse order found |
| Dependencies | `sha2` 0.10 becomes direct in `unimatrix-vector`; no new package in `Cargo.lock` |
| Secrets | None in the diff |
| Scope | Changes match the three issues; the size baseline is only lowered |

## Blast Radius Assessment
All server starts, `eval`, `import`, every insert, heal, restore and compaction use this code.

- **Worst case:** the check wrongly rejects good files. Every project then starts with an empty vector search until its first tick has embedded everything again. Entries in SQLite are not touched. A later change of `M`, `ef_construction` or the `hnsw_rs` format would cause exactly this (recorded in ADR #6329).
- **Wrong IDs:** a mapping error would return one entry for another's vector without an error. Unique IDs and dropping shared ones make that unlikely, and the tests compare each entry with its own vector.
- **Shutdown during a compaction:** the detached task can write `vector_map` after the shutdown save. The next start then drops those mappings and the first tick repairs them. Safe, but search is empty until then (from reading).

## Regression Risk
- Vectors with a squared length above 1.0005 are now rejected. The ONNX provider and the store, heal and compaction paths normalize, so I expect no effect.
- One full re-embedding per project after the upgrade, with slower searches meanwhile (in the PR release note).
- Accepted gaps D-006 and D-007 remain. I agree they are narrow; both need damage or a change of local files.
- Not tested: restore under a shared ID, and `reconstruct_embeddings` itself (stated in the PR).

I did not rerun the test suites. The T1 evidence is for `1c7d2b2b`; HEAD adds only the gate report.

## PR Comments
- Posted 1 review comment on PR #1181
- Blocking findings: no

## Knowledge Stewardship
- Queried: `context_briefing`, `context_search`; entries #6329, #6301, #6297
- Stored: nothing novel to store -- the findings are specific to this PR
