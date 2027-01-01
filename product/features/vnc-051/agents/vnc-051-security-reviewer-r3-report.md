# Security Review: vnc-051-security-reviewer-r3

PR #1247, commit a86b2d61. Scope: the fix for finding 7 of the r2 review, and whether other commands or the server have the same defect.

## Risk Level: low

## Summary
Finding 7 is fixed, and nothing in this commit blocks the merge. The same defect exists in `export`, `import`, `eval scenarios` and server startup. It is on main already, this PR does not change those paths, and it needs write access to the database file.

## Earlier findings

| # | Verdict | Evidence |
|---|---|---|
| 7. `escape` on text that is not UTF-8 | **Fixed** | `escape` takes bytes and goes through `utf8_chunks()`; invalid bytes become octal. All four callers pass `e.to_string().as_bytes()`, which only copies |
| 8. Invisible characters missing from FR-40 | **Unchanged**, with the human | `is_deceptive` is the same as before. Not blocking |

## Finding 7: what I ran
Release and debug binaries in their own `HOME`, with `--slug` and `--out`. The release binary was built by the gate run after this commit.

- Names: ending in `\xC3` or `\xF0`; containing a surrogate; `\xFF` mixed with ESC, a newline and U+202E. For the generated column also a truncated 4-byte sequence, an out-of-range sequence, and 3000 characters ending in `\xF0`.
- Unknown function in a generated column: exit 1, error in octal, no files left.
- `vector_map` view with a saved index: exit 0 with the warning (AC-51).
- No byte outside printable ASCII and newline reached stderr, and nothing crashed.
- I did not run the collation case; `test_hostile_names_in_sqlite_errors` covers it.

sqlx also reads declared column types without a check (`handle.rs:134`), for every query. The agent-16 report says the snapshot queries do not read them; that is wrong. It causes no failure: sqlx only lowercases and searches the type, and snapshots with invalid bytes in the type of `hnsw_data_id` succeeded.

## Finding

### 9. Other commands and the server have the same defect (already on main)
- **Severity**: low
- **Location**: sqlx-sqlite 0.8.6 `src/error.rs:42`. It shows wherever such an error is printed in `Debug` form (`main` does this for every command that returns an error) or logged: tracing-subscriber 0.3.22 reads the text with `chars()`.
- **Reproduced** with a name ending in `\xF0`, in release 0.13.2 and in the binary of this commit:

| Path | Result |
|---|---|
| `export`, `import` (hostile `counters` view) | panic, exit 101 |
| `eval scenarios --db` (hostile `query_log` view) | panic, exit 101 |
| `serve --foreground` (hostile `counters` or `vector_map` view) | panic at startup, exit 101 |

- **Memory read**: in several runs the output had up to 3 bytes from behind the string, for example `abc\u{32a65}`. So it is a small out-of-bounds read, not only a crash. I saw no write out of bounds.
- **Who can reach it**: only someone who can write to the database file, or who supplies the file for `eval --db`. I found no way in for MCP or HTTP clients: in the queries I read, SQL text is built from constants and placeholders, and SQLite errors do not contain bound values.
- **Introduced by this PR**: no. Main locks the same sqlx version, 0.13.2 fails the same way, and the PR does not touch these paths. I did not build main itself.
- **Extra harm**: small. These commands and the startup fail on such a database anyway.
- **Not run**: a server that is already running. From the code, its log lines have the same problem. Some graph tools put the SQLite error into the MCP response (`graph_read_*.rs`), where I would expect invalid bytes in the JSON.
- **Recommendation**: a separate issue to update sqlx. Version 0.9.1 builds this text with `from_utf8_lossy`, which fixes all of these places at once. `escape` is still needed then, for control characters. I did not check what else the update changes.
- **Blocking**: no

## OWASP Checks for a86b2d61

| Area | Result |
|---|---|
| Input validation | Fixed: text from SQLite is handled as bytes |
| Injection | Terminal escaping unchanged for valid text |
| Error handling | Snapshot errors end with exit 1 and cleanup again |
| Path traversal, access control, deserialization | No change |
| Dependencies, secrets | None added |

## Blast Radius Assessment
`escape` has four callers, all in the snapshot code. Worst case of a mistake in it: a misleading or unreadable error text. `quote` changed only in form; its output is the same.

## Regression Risk
Low. The commit contains only the fix, its tests and documents. I ran no test suite, because another agent runs the gates; most T1 jobs for this commit were still pending when I looked.

## Human decisions
- Finding 9: open an issue for the sqlx update, or accept the gap (H4).
- Finding 8 is still open with the human.

Note: `DECISIONS.md` has no row for findings 7 and 8; D-134 covers only the untested "failed to open" texts.

## PR Comments
- Posted 1 comment review on PR #1247
- Blocking findings: no

Unimatrix entries consulted: #6541, #6555, #6556

## Knowledge Stewardship
- Stored: nothing stored -- the retrospective should extend #6541: SQLite error texts from sqlx-sqlite 0.8.6 are not guaranteed to be UTF-8, so handle them as bytes and never print them in `Debug` form
