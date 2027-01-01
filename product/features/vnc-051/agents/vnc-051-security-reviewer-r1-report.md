# Security Review: vnc-051-security-reviewer-r1

PR #1247, commit a2db8e6c. Scope: the fix for findings 1 and 2 of the earlier security review, and every text that the changed code can print.

## Risk Level: low

## Summary
Finding 2 is fixed. Finding 1 is fixed for link targets, but the same attack still works through SQLite error texts (new finding 5). By severity nothing blocks. D-122 had this class of defect fixed before merge, so whether finding 5 may wait is a human decision (H1).

## Earlier findings

| # | Verdict | Evidence |
|---|---|---|
| 1. Link target printed unescaped (D-122) | **Fixed for link targets; the class is still open, see 5** | Targets with ESC, newline or invalid UTF-8 come out as `$'...'` on one line, in the dry run and the real run. All callers of `missing_link_target` get the escaped text |
| 2. Owner hint for a linked database (D-123) | **Fixed** | With `unimatrix.db` -> `/etc/shadow` the text says the link may be wrong and to change the target's owner only if that file really is this project's database. No command names the target |
| 3, 4 | Accepted (D-124, D-125) | Not raised again |

## Findings

### 5. SQLite error texts are printed unescaped
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/snapshot/database.rs:43`, `:46`, `:61`; `crates/unimatrix-server/src/snapshot/index_copy.rs:178`, printed at `:94`
- **Description**: the paths in these messages are quoted, but the SQLite error `{e}` is not, and SQLite puts names from the database file into it. Whoever can write to the store can choose them, the same attacker as in finding 1. Reproduced with a debug build:
  - A table or index with an unknown collation, or a generated column with an unknown function, makes `VACUUM INTO` fail with `no such collation sequence: <name>` or `no such function: <name>`. ESC, BEL and newlines in the name reach stderr as they are, including a fake "to repair it, run / on this host: sudo x" block.
  - A view named `vector_map` that calls an unknown function, with index metadata that lists 0 points, does the same in the "cannot read vector_map" warning. The run exits 0. This also works with `--out`, because that warning is not printed in `Debug` form.
  - The dry run is not affected, because it does not open the database.
- **Note**: the fix report says hostile schema entries gave only "database disk image is malformed". That holds for malformed entries (three variants rechecked), but not for the valid schemas above.
- **Recommendation**: escape control characters in the SQLite error at these four places, before it is joined to our own text. Do not escape the finished message: its line breaks are ours. Add a test with a hostile collation name and one with the `vector_map` view.
- **Blocking**: no by severity; human decision, see Summary

### 6. `quote` lets invisible and reordering characters through
- **Severity**: low
- **Location**: `crates/unimatrix-engine/src/state_dirs.rs:34`
- **Description**: `char::is_control` covers only the category Cc. U+202E (right-to-left override), U+2066, U+200B and U+2028 are printed as they are (reproduced), so a terminal that supports bidirectional text can show a path in another order. A run of spaces in a name also passes, and can push "to repair it, run: sudo x" to the start of a wrapped line. Both stay inside the quotes, and a copied command still contains the real bytes, so only the display is misleading.
- **Recommendation**: use the `$'...'` form for everything outside printable ASCII, or at least for format characters, U+2028 and U+2029. The first option makes ordinary non-ASCII paths harder to read.
- **Blocking**: no

## OWASP Checks for a2db8e6c

| Area | Result |
|---|---|
| Injection | `quote` moved without a change in behaviour; its result is one shell word. Terminal injection remains through finding 5 |
| Path traversal, access control | No change in this commit |
| Error handling | No new panic or `unwrap` in production code |
| Deserialization | No change. Errors from the index metadata contain no text from the file |
| Dependencies, secrets | None added |

## Blast Radius Assessment
- The commit changes only texts in production code. Worst case: an operator, possibly root, runs a command that an attacker put into an error message. That needs write access to the store and an operator who trusts the text.
- `missing_link_target` is also used when the server and other commands create directories. Error kind and control flow are unchanged there.

## Regression Risk
- Low. For ordinary paths the dangling-link text is the same as before. Paths that contain `'` or control characters now look different; only scripts that parse that text would notice.
- I ran no test suite, because another agent runs the gates. Several T1 jobs for a2db8e6c, among them `build`, were still pending when I looked.

Not covered: the rest of the PR got a read of the snapshot, slug-store and owner code and a skim of part of the CI and smoke script changes, not a full second review.

## PR Comments
- Posted 1 comment on PR #1247
- Blocking findings: no

Unimatrix entries consulted: #6554 (now #6555), #6543, #6541

## Knowledge Stewardship
- Stored: nothing novel to store -- #6541 covers printing hostile names; the retrospective should extend it with "error texts of SQLite contain names from the database"
