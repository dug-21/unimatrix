# Security review: bugfix-1182-security-reviewer

**Risk level: low. No blocking findings.** Reviewed `origin/main...57ec3435`.

The change narrows accepted input and closes the `basename` path escape. I ran the release binary in an isolated home: planted symlinks at the temporary and final names were replaced and their target left intact, a FIFO as metadata was refused, and `--out` in the active data directory, in its `vector/` or on `unimatrix.db-wal` was refused with the live index unchanged.

## Findings (all low, non-blocking)

**1. The `--out` guard misses a project whose `vector` is a symlink.** Reproduced.
- `snapshot.rs`, `refuse_project_directory`. It recognises other projects by a `unimatrix.db` in the target directory or in the parent of its resolved `vector`.
- With `B/vector -> /ext/vector` and `--out /ext/s.db`, neither place has a `unimatrix.db`. The command exits 0 and replaces B's index, which is the silent wrong-results case of #6374. The active project is covered.
- It needs a relocated `vector/` and an `--out` right beside its target.
- Recommendation: follow-up issue. Recording a project or database identity in the index metadata would let `load` reject any foreign index, and would also help with #1190.

**2. The temporary copy is not opened exclusively.** From reading, not reproduced.
- `snapshot.rs`, `copy_vector_files`: `remove_if_exists(&temp)`, then `fs::copy`. The name is predictable and `fs::copy` follows links.
- If another local user can write to `{out}/vector` (for example a `/tmp/vector` they created first), they can plant a link between the two calls and have a file of the snapshot user overwritten. Before this PR, a planted link worked without a race, so this is an improvement.
- Recommendation: open the temporary file with `create_new(true)` and use `io::copy`.

**3. A failed copy leaves a database without a usable index.** Reproduced.
- The source checks run before `VACUUM INTO`, but a copy error comes after it. With a directory at `out/vector/unimatrix-vector.meta`, the command exits 1 and leaves `s.db` plus the graph and data files. A retry with the same `--out` then fails, because `VACUUM INTO` needs a new file.
- Recommendation: remove the new database if the copy fails.

**4. An old `vector/` stays when the source has no index.** Reproduced; existed before this PR.
- `names.is_empty()` returns early, so the new database sits beside the index files of an earlier snapshot. #1190 describes only the older snapshot getting the wrong index; this is the reverse case and should be added there.

**5. Snapshot files are created 0644.** Existed before this PR.
- The source is in a 0700 directory, and the snapshot holds all content including query history. In a shared directory other local users can read it. Consider 0600 in a follow-up.

## OWASP checks
| Check | Result |
|---|---|
| Path traversal | `basename` limited to `unimatrix` or `unimatrix-<digits>`; every line must be valid |
| Injection | none; `VACUUM INTO ?` stays bound, no shell calls |
| Deserialization | ID counter limited in every production path that reads it; `dump_check` still runs before `hnsw_rs` |
| Access control | no change to MCP tools or capabilities; quarantined entries are no longer embedded again after a wait |
| Error handling | the `hnsw_rs` panic becomes `Err`; no new `unwrap` in production code |
| Dependencies | no manifest or lock file change |
| Secrets | none; the matches are test strings |

## Blast radius
- **Worst case:** a wrong match in `Staged::remove` or a wrong ID limit costs a project its saved index. Vector search is then empty until the first tick has embedded everything again. SQLite entries are not touched. The matching is by exact name and tested against near misses.
- **Silent case:** only a foreign index that loads cleanly (finding 1).
- **Two processes saving to one directory:** one can remove the other's temporary files. The result is an `Err`, or a mixed set that `load` rejects.

## Regression risk
Low.
- `snapshot` into a directory holding `unimatrix.db` is now refused, as documented.
- Compaction does one more database read while it holds the process-wide slot. A read error fails the compaction and keeps the re-embedding mark.
- The diff beyond the fix is test, documentation and ADR index changes.

I did not rerun the test suites; T1 is green on this commit.

