# vnc-051-agent-16-security-fix-2

D-131, D-132 and D-133. Not committed.

## Changes

| Decision | Change |
|---|---|
| D-131 | New `escape` in `unimatrix-engine/src/state_dirs.rs`. It turns the characters listed under D-132 and D-133 into octal escapes and is applied to the SQLite error only, before it joins our text: three places in `snapshot/database.rs`, one in `snapshot/index_copy.rs` |
| D-132 | `quote` uses the `$'...'` form for the same set: control characters, U+200B-200F, U+2028-202E (so also U+2029), U+2060, U+2066-2069, U+FEFF. In that form every non-ASCII byte of the path is octal. Other paths and runs of spaces are unchanged |
| D-133 | The same set, for `quote` and `escape`, also has U+00AD, U+061C, U+2061-2064 and U+E0000-E007F |
| Size limit | `state_dirs.rs` reached 506 lines, so its test module moved to `state_dirs_tests.rs`. The existing tests are unchanged |

## Tests (AC-51)

| Test | Covers |
|---|---|
| `test_hostile_names_in_sqlite_errors` (new, `tests/snapshot_slug_index.rs`, built binary) | Hostile collation, hostile function in a generated column, hostile `vector_map` view (exit 0 with the warning); each with `--slug` and `--out`. The name has terminal sequences, a fake repair, U+202E and one character of each D-133 group |
| `test_quote_hides_nothing_and_stays_correct` (new, engine) | Every character of FR-40 and D-133 in `quote` and `escape`; bash reads the original path back; ordinary non-ASCII names and runs of spaces unchanged |
| `test_escape_changes_only_deceptive_characters` (new, engine) | Exact output of `escape` |
| `test_printed_commands_survive_hostile_names` (extended, `snapshot/refusals_tests.rs`) | Printed repair commands for a name with bidi, zero-width, U+2028 and D-133 characters |

Negative control: with `escape` disabled, `test_hostile_names_in_sqlite_errors` fails.

Not tested with a hostile name: the two "failed to open" texts. In the cases tried, SQLite reports schema names only at the first statement, not when it connects (#6544). Both are escaped in the code.

## Results

- `rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS
- `unimatrix-engine`: 529 passed, 0 failed, 1 ignored. Rewritten fixtures restored
- `unimatrix-server`: 5401 passed, 0 failed.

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
