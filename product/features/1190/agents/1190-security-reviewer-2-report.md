# Security Review: 1190-security-reviewer-2

PR #1202, reviewed at `a01d07fe` (code identical to `0d7ada26`).

## Risk Level: low

## Summary
No blocking findings. The reported bug is closed: `snapshot` no longer writes into an existing `vector`, whoever owns it. The first review's findings are fixed or have a recorded decision. Two new low findings, neither a security hole.

## Findings

### 1. Two runbooks use a fixed output directory that now works only once
- **Severity**: low (fails safely)
- **Location**: `docs/testing/eval-odometer.md:100`, `product/test/ass-098/README.md:65`
- **Description**: Both use `--out /var/tmp/rqa/snap.db`. Until now, deleting `snap.db` was enough to run again. Now the leftover `vector/` causes a refusal (reproduced with a fixed path in a temp directory). The product review raised this and suggested adding it to #1194; it is not there yet.
- **Recommendation**: Use a new directory per run, as in `eval-harness.md`. Fix here or add to #1194.
- **Blocking**: no

### 2. `--out s.db` without a directory always fails
- **Severity**: low, not introduced here (`canonicalize_or_parent` is unchanged)
- **Location**: `crates/unimatrix-server/src/snapshot.rs:406-414`
- **Description**: The parent of a bare file name is an empty path, which cannot be resolved: `parent directory not found for --out 's.db'`. Nothing is written, and `./s.db` works. The handling of an empty parent at line 118 is never reached for a new file.
- **Recommendation**: Treat an empty parent as `.` in `canonicalize_or_parent` too. Separate issue.
- **Blocking**: no

## Earlier Findings

| First review | Status |
|---|---|
| 1: copy error suggests deleting the output directory | Fixed (D-008). With `--out` directly in the data base, the message names only the new `s.db` and `vector` |
| 2: index files that are dangling links | Accepted (D-009); listed in ADR #6416, the PR and #1190 |
| 3: `--out` that is itself a link | Deferred (D-010); recorded on #1194 |

## OWASP Checks

| Check | Result |
|---|---|
| Input validation | Stricter. `create_dir` refuses any existing entry, also a dangling link |
| Path traversal | The index file name from the metadata is still validated; source files must be regular files |
| Injection | The path is bound in `VACUUM INTO ?`. SQLite accepts `file:` URIs, but an encoded URI to another project's database was refused before any write, because it has no parent directory |
| Races | Of six parallel snapshots into one directory, one succeeded and five were refused. A link created after the check is a documented gap |
| Cleanup | `remove_dir` only, never recursive |
| Access control | No privilege change. Snapshot files are still 0644 (existing, #1194) |
| Deserialization | Index format and `load` unchanged |
| Error handling | No panic or `unwrap` in the added production code |
| Dependencies | None added or changed |
| Secrets | None in the diff |

## Blast Radius Assessment
`run_snapshot` has one production caller, the CLI (`main.rs:664`). Server, `load` and `eval run` code is unchanged.

Worst case with a subtle bug: a project loads a foreign index without an error and returns wrong search results. The remaining ways to get there are the known gaps in ADR #6416. The new guard itself fails safely: it refuses.

## Regression Risk
- A second snapshot into the same directory is refused. Intended (D-004) and in the changelog. Of the callers found in the repository, only the two runbooks in finding 1 reuse a directory.
- A snapshot without an index now leaves an empty `vector/`, as documented.
- If writing the database fails, `vector/` is removed. With a file size limit, an empty `s.db` stayed behind and a retry to the same path succeeded.

## Verification
- `cargo test -p unimatrix-server --lib snapshot`: 77 passed, 0 failed.
- Debug binary, two projects, temporary `HOME`: linked index beside `--out` and missing link target both refused, with the other project's index unchanged and no database written. Also run: the cases above, and an `--out` named `vector`, which fails and leaves nothing behind.
- The index files in the binary runs were placeholders, so loading an index was not tested there.
- Not run: the full workspace suite, Windows, macOS and a real full disk.
- CI at `a01d07fe`: `t1-verdict` passed with the code jobs skipped (records-only commits); `macos-remote` was still pending. The gate report cites a full T1 pass for `0d7ada26`.

## PR Comments
- Posted 1 comment on PR #1202
- Blocking findings: no

## Knowledge Stewardship
- Stored: nothing novel to store -- #6381 and #6417 already hold the general lessons

Unimatrix entries consulted: #6416, #6381, #6417
