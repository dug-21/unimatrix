# vnc-051-agent-16-security-fix-2

D-131, D-132 and D-133 (in 9da3a723), then the fix for finding 7 of the r2 security review (in a86b2d61), then D-136 (in 788ab854), then D-138 (not committed).

## Changes

| Decision | Change |
|---|---|
| D-131 | New `escape` in `unimatrix-engine/src/state_dirs.rs`. It turns the characters listed under D-132 and D-133 into octal escapes and is applied to the SQLite error only, before it joins our text: three places in `snapshot/database.rs`, one in `snapshot/index_copy.rs` |
| D-132 | `quote` uses the `$'...'` form for the same set: control characters, U+200B-200F, U+2028-202E (so also U+2029), U+2060, U+2066-2069, U+FEFF. In that form every non-ASCII byte of the path is octal. Other paths and runs of spaces are unchanged |
| D-133 | The same set, for `quote` and `escape`, also has U+00AD, U+061C, U+2061-2064 and U+E0000-E007F |
| D-136 | The set for `quote` and `escape` now has every format character (Cf), U+FE00-FE0F, U+E0100-E01EF, U+115F, U+1160, U+3164 and U+FFA0; all of U+E0000-E007F stays (D-133) |
| D-138 | The same set also has U+034F, U+17B4-17B5, U+180B-180D and U+180F |
| Finding 7 | sqlx-sqlite 0.8.6 does not check that an SQLite error is UTF-8 (`error.rs:42`), so reading it as characters was undefined behaviour and crashed the command. `escape` now takes bytes, goes through `utf8_chunks()` and prints invalid bytes as octal. All four callers pass `e.to_string().as_bytes()` |
| Size limit | `state_dirs.rs` reached 506 lines, so its test module moved to `state_dirs_tests.rs`. The existing tests are unchanged |

## How the Cf list was derived (D-136)

From the lines `; Cf` of `https://www.unicode.org/Public/UCD/latest/ucd/extracted/DerivedGeneralCategory.txt`, version 18.0.0 (2026-06-29), 21 lines. A script read them and wrote the ranges into `is_deceptive` and into the test. They add up to 170 code points, the total the file states. The list is identical to the one the Delivery Leader sent for a cross-check. A later Unicode version can add format characters; nothing detects that.

Effects and limits:
- Some Cf characters are visible signs, for example U+0600-0605 and U+06DD. Paths with them now appear in the `$'...'` form too, as do paths with an emoji that has a variation selector (U+FE0F).
- The set is a fixed list, not the property Default_Ignorable_Code_Point (D-138).

## Tests (AC-51)

| Test | Covers |
|---|---|
| `test_hostile_names_in_sqlite_errors` (new, `tests/snapshot_slug_index.rs`, built binary) | Hostile collation, hostile function in a generated column, hostile `vector_map` view (exit 0 with the warning); each with `--slug` and `--out`. The name has terminal sequences, a fake repair, U+202E and one character of each D-133 group. Also names ending in `\xC3` and `\xF0`, and one with `\xED\xA0\x80`; after a failure neither mode leaves files. One more name has a character of each range that D-136 and D-138 added |
| `test_escape_shows_invalid_utf8_as_octal` (new, engine) | Incomplete sequences, a surrogate and a stray byte |
| `test_quote_hides_nothing_and_stays_correct` (new, engine) | Every character of Cf, D-133, D-136 and D-138 in `quote` and `escape`; bash reads the original path back; ordinary non-ASCII names and runs of spaces unchanged |
| `test_escape_changes_only_deceptive_characters` (new, engine) | Exact output of `escape` |
| `test_printed_commands_survive_hostile_names` (extended, `snapshot/refusals_tests.rs`) | Printed repair commands for a name with bidi, zero-width, U+2028 and D-133 characters, and one with a character of each range that D-136 and D-138 added |

Negative controls for `test_hostile_names_in_sqlite_errors`: it fails with `escape` disabled, and with the production code of 9da3a723, where the command aborts at the first invalid name (`\xC3`, collation, `--slug`). The test stops there, so the other invalid names were not run against the old code. The tests use a debug binary; the release binary was not run.

Not tested with a hostile name: the two "failed to open" texts. In the cases tried, SQLite reports schema names only at the first statement, not when it connects (#6544). Both are escaped in the code.

## Results

- `rust-fmt`, `rust-clippy`, `size-ratchet-gate`: PASS
- `unimatrix-engine`: 530 passed, 0 failed, 1 ignored. Rewritten fixtures restored
- `unimatrix-server`, after D-138, one full run: 5400 passed, 1 failed, which is the intermittent test below. It was not repeated in full
- `unimatrix-server`, after D-136: 5401 passed, 0 failed in the last full run. An earlier full run had 1 failure, the intermittent test below. Another was stopped because it hung: `test_do_bridge_returns_ok_when_peer_closes` reads the real stdin, which that run had left open. Run the suite with `</dev/null`

Intermittent test, older than this PR: `eval::runner::sweep_tests::test_ac14_correlated_sweep_non_vacuous` ("must reproduce behavior bit-for-bit"). Failures in full runs of the server's lib tests with `cargo test`:

| Code | Failed |
|---|---|
| Merge base with main | 4 of 14 |
| a86b2d61 | 4 of 12 |
| With D-136 | 5 of 12 |

Alone it failed 1 of 5 times in one series, and 0 of 60 in another with each of the last two. The cause is not known, and it is not fixed here. It can fail later gate runs; nextest was not tried.

## Other readers of text that may not be UTF-8

- `quote` is sound: it checks the bytes of the path with `from_utf8` and otherwise works on bytes.
- In the snapshot code the four callers of `escape` are the only readers of SQLite errors. `to_string` only copies the bytes.
- sqlx also takes column names and declared types without a check. The snapshot queries do not read declared types, and their column names are our own.
- Other commands and the server also print sqlx errors: finding 9 of the r3 review, not part of this PR (D-137).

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
