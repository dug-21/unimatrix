# Security Review: 1190-security-reviewer

PR #1202, reviewed at `2231690e` (code identical to `4c583815`).

## Risk Level: low

## Summary
The reported bug is closed: an existing `vector` next to `--out` is never written to, whoever owns it. No blocking findings. One new error message can advise deleting the directory that holds all projects; fix it before release. Two low findings concern unusual link layouts.

## Findings

### 1. Copy error can suggest deleting the whole data base
- **Severity**: medium (data loss, but only if the user follows the first half of the message)
- **Location**: `crates/unimatrix-server/src/snapshot.rs:146-154` (new in this PR)
- **Description**: If copying the index fails, the error says to delete the output directory, "or only" the two new paths "if it holds other files". The PR explicitly allows `--out` in and under the data base. With `--out {base}/s.db` and an unreadable index file, the message was: `delete the output directory '{base}' before you retry, or only ...`. `{base}` is `~/.unimatrix` in normal use, with the databases of all projects. The same applies to `$HOME` or `/tmp`. A full disk is a plausible trigger. Reproduced with a temporary base.
- **Recommendation**: Name only the two paths this run created: `delete '{out}' and '{out_vector_dir}' before you retry`. Adjust `test_failed_copy_says_what_to_delete`.
- **Blocking**: no

### 2. Links on index files whose target does not exist yet are not detected
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/snapshot.rs:281` (`refuse_linked_project`)
- **Description**: The check covers a `vector` that is itself a link. If project B has a real `vector/` whose files are dangling links into `/ext/vector/`, `snapshot --out /ext/s.db` succeeds, and B then loads the new index without an error. Reproduced. The old code allowed this too. No index is replaced, and by the investigator's analysis B's next save replaces the links. This is the file-level form of the gap D-005 closes. Neither ADR #6415 nor the PR lists it.
- **Recommendation**: Add it to the known gaps of ADR #6415 (uni-architect) and the PR. The identity check open on #1190 closes it.
- **Blocking**: no

### 3. `--out` that is a link can create the database of another project
- **Severity**: low, not introduced here (path handling unchanged; the old code was read, not run)
- **Location**: `crates/unimatrix-server/src/snapshot.rs:104-122`, `403-423`
- **Description**: The directory guard uses the directory of the link, not of its target. If `/ext/s.db` is a link to B's missing `unimatrix.db`, the snapshot succeeds and the active project's database becomes B's. Reproduced on this branch. An existing non-empty target is safe, because `VACUUM INTO` refuses it.
- **Recommendation**: Refuse an `--out` that is a link. Separate issue.
- **Blocking**: no

## OWASP Checks

| Check | Result |
|---|---|
| Input validation | Stricter. The dropped check of what an existing `vector` leads to is covered by `create_dir`, which refuses any existing entry, including dangling links |
| Path traversal | `basename` from the metadata is still validated (`saved_basename`); source files must be regular files |
| Injection | The path is bound in `VACUUM INTO ?`; no shell use |
| Races | `create_dir` checks and reserves in one call, before the database is written. A link created after the link check is a documented gap |
| Cleanup | `remove_dir` only, never recursive; a non-empty directory is reported and kept |
| Access control | No privilege change. Errors can name another project's directory under the same base, which the user can list |
| Deserialization | `load` and the file format are unchanged |
| Error handling | No `unwrap` or panic in the added production code |
| Dependencies | None added or changed |
| Secrets | None found in the diff |

## Blast Radius Assessment
`run_snapshot` is called only from the CLI (`main.rs:664`). Server, `load`, `dump` and `eval run` code is unchanged.

Worst case with a subtle bug: a project loads a foreign index silently and returns wrong search results. The guard's own failures are safe: it refuses, and can leave at most an empty `vector/` if the process is killed.

## Regression Risk
- A second snapshot into the same directory is now refused. Scripts that reuse a directory break with a clear error. Intended (D-004), and in the PR's release note.
- In a shared directory such as `/tmp`, any user can block snapshots by creating `vector` there. It fails safely, and is better than writing into that user's directory as before.
- A snapshot without an index now leaves an empty `vector/`. The docs say so.
- The changes match D-001 as widened by D-004 to D-006; nothing unrelated was found.

## Verification
- `cargo test -p unimatrix-server --lib snapshot`, isolated `HOME` and temp directories: 81 passed, of which 4 were temporary review scenarios, since removed.
- Not run: the full workspace suite, Windows, macOS, and a real disk-full failure.
- The T1 verdict for the head commit was still pending when checked; the cited passing run is for `4c583815`.

## PR Comments
- Posted 1 comment on PR #1202
- Blocking findings: no

## Knowledge Stewardship
- Stored: nothing novel to store -- #6381 already holds the general lesson (path guards fail once links move the files)

Unimatrix entries consulted: #6415, #6381
