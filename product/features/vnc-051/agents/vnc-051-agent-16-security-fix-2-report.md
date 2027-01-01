# vnc-051-agent-16-security-fix-2

D-131, D-132 and D-133 (in 9da3a723), then the fix for finding 7 of the r2 security review (not committed).

## Changes

| Decision | Change |
|---|---|
| D-131 | New `escape` in `unimatrix-engine/src/state_dirs.rs`. It turns the characters listed under D-132 and D-133 into octal escapes and is applied to the SQLite error only, before it joins our text: three places in `snapshot/database.rs`, one in `snapshot/index_copy.rs` |
| D-132 | `quote` uses the `$'...'` form for the same set: control characters, U+200B-200F, U+2028-202E (so also U+2029), U+2060, U+2066-2069, U+FEFF. In that form every non-ASCII byte of the path is octal. Other paths and runs of spaces are unchanged |
| D-133 | The same set, for `quote` and `escape`, also has U+00AD, U+061C, U+2061-2064 and U+E0000-E007F |
| Finding 7 | sqlx-sqlite 0.8.6 does not check that an SQLite error is UTF-8 (`error.rs:42`), so reading it as characters was undefined behaviour and crashed the command. `escape` now takes bytes, goes through `utf8_chunks()` and prints invalid bytes as octal. All four callers pass `e.to_string().as_bytes()` |
| Size limit | `state_dirs.rs` reached 506 lines, so its test module moved to `state_dirs_tests.rs`. The existing tests are unchanged |

## Tests (AC-51)

| Test | Covers |
|---|---|
| `test_hostile_names_in_sqlite_errors` (new, `tests/snapshot_slug_index.rs`, built binary) | Hostile collation, hostile function in a generated column, hostile `vector_map` view (exit 0 with the warning); each with `--slug` and `--out`. The name has terminal sequences, a fake repair, U+202E and one character of each D-133 group. Also names ending in `\xC3` and `\xF0`, and one with `\xED\xA0\x80`; after a failure neither mode leaves files |
| `test_escape_shows_invalid_utf8_as_octal` (new, engine) | Incomplete sequences, a surrogate and a stray byte |
| `test_quote_hides_nothing_and_stays_correct` (new, engine) | Every character of FR-40 and D-133 in `quote` and `escape`; bash reads the original path back; ordinary non-ASCII names and runs of spaces unchanged |
| `test_escape_changes_only_deceptive_characters` (new, engine) | Exact output of `escape` |
| `test_printed_commands_survive_hostile_names` (extended, `snapshot/refusals_tests.rs`) | Printed repair commands for a name with bidi, zero-width, U+2028 and D-133 characters |

Negative controls for `test_hostile_names_in_sqlite_errors`: it fails with `escape` disabled, and with the production code of 9da3a723, where the command aborts at the first invalid name (`\xC3`, collation, `--slug`). The test stops there, so the other invalid names were not run against the old code. The tests use a debug binary; the release binary was not run.

Not tested with a hostile name: the two "failed to open" texts. In the cases tried, SQLite reports schema names only at the first statement, not when it connects (#6544). Both are escaped in the code.

## Results

- `rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS
- `unimatrix-engine`: 530 passed, 0 failed, 1 ignored. Rewritten fixtures restored
- `unimatrix-server`: 5401 passed, 0 failed.

## Other readers of text that may not be UTF-8

- `quote` is sound: it checks the bytes of the path with `from_utf8` and otherwise works on bytes.
- In the snapshot code the four callers of `escape` are the only readers of SQLite errors. `to_string` only copies the bytes.
- sqlx also takes column names and declared types without a check. The snapshot queries do not read declared types, and their column names are our own.
- Not checked: other commands and the server, which also print sqlx errors. The cause is in sqlx, so they can have the same defect.

## Other store-controlled text in the slug paths

Read: `snapshot/*.rs`, `slug_store.rs`, `state_owner.rs`, and the metadata and dump checks of `unimatrix-vector`. No further unescaped place found.

- The only SQLite errors printed are the four of D-131.
- Errors of the index metadata and dump checks contain fixed texts, numbers and paths, no text from the files.
- Printed with plain `display()`: paths made from `HOME` and a validated slug ("no store found", index damage). The store cannot choose them.
- `--out`: `refuse_linked_project` prints a directory name from the store base with `display()`. The error is printed in `Debug` form, which escapes all characters of FR-40 and D-133 (checked).

Unimatrix entries consulted: #6541, #6555, #6556, #6020 (#6544 from the briefing summary)

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6556, #6544, #6506, #6545
- Stored: nothing novel to store -- the security report leaves the extension of #6541 (SQLite errors contain names from the database) to the retrospective
