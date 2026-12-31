# vnc-051-agent-6b-index-copy Report: C6 index-copy

## Files (uncommitted)
- `crates/unimatrix-server/src/snapshot/index_copy.rs` (460 lines): `RetryPolicy`, `IndexOutcome` with `warn`, `IndexCopy::{new, copy, has_copy, compare}`; `find_files` is re-exported here
- `crates/unimatrix-server/src/snapshot/index_source.rs` (new, 158 lines): `find_files`, the source set, safe open, `copy_stream`, `CopyError`
- `crates/unimatrix-server/src/snapshot/index_copy_tests.rs` (new, 926 lines)
- `crates/unimatrix-server/src/snapshot.rs`: `mod index_source;` only

## Tests
- `snapshot::index`: 29 passed, 0 failed (all new); the same in 25 repeats, and in 12 more under CPU load.
- `cargo test -p unimatrix-server --lib snapshot::`: 132 passed, 0 failed.
- `cargo test -p unimatrix-server --lib`: 4956 passed, 0 failed, 1 ignored.
- `cargo build --workspace` passes, `cargo fmt --check` is clean.
- `just size-ratchet-gate` passes, but it covers commits only; the files above are below their limits.
- Not run: `just rust-test`, `just rust-clippy`, the integration tests of `unimatrix-server`. Plain clippy reports only "never used" for the new files (no caller until C1 and C2). No `#[allow]` was added.

## Departures, for decision
1. New file `index_source.rs`, not in the brief. With everything in `index_copy.rs` that file had 605 lines (limit 500).
2. `find_vector_files` and `copy_vector_files` (with `remove_if_exists`) are still in `index_copy.rs`, because local mode calls them until C1 switches to `copy_store`. C1 must delete them; the file then has about 370 lines.
3. Errors of `SavedIndex::check` name the temporary copies, which are deleted before the operator reads the warning. The paths are replaced by those of the source files.
4. Errors for source and target paths use `guards::quote` in both modes. For ordinary paths the text is as in the pseudocode.
5. `compare(None, ..)` with a copy present is an `Err`. The pseudocode does not define it; `copy_store` never does it.

## Known limit
An index without checksums can be mixed undetected if a save stays between two of its renames for the whole copy, so that the source does not change meanwhile. Only the content checks of `load` guard this, as in ADR-004.

## Tests left for later components
| Test | Needs |
|---|---|
| Outcome table through the binary, both modes, exit code and stderr; warnings with `RUST_LOG` unset | C1, C2 |
| Unreadable `vector`: refusal with repair in slug mode | C2 (damage is tested here) |
| Compaction from `on_stage(IndexCopied)` and `on_stage(DatabaseWritten)`, `test_snapshot_during_compaction_and_save` | C1, C2 (here the same through the two phases) |
| Compaction announced by an earlier file change | C2 |
| Write error at sync; exit code 1 | C2 |
| Disk that fills up, and one retry with space for one copy, on a small tmpfs (R-12.5, R-12.7) | C2 / CLI (here `/dev/full` on `copy_stream`) |
| `vector/` watched during a whole run with retries | C2 (here removal order and the final listing) |
| `eval run` twin of the AC-14 counts | C2, harness test 2 |

Timing: the always-changing test relies on two threads that touch the files faster than one attempt with 300 entries takes. It did not fail under load.

Unimatrix entries consulted: #6526, #6527, #6529, #6020, #6498, #6539

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 19 entries; #6498 (index files older than the database) was relevant, the ADRs came from the index
- Stored: nothing novel to store -- the safe open (no link, non-blocking, check the handle) is already in #6263, and the retry rules are in ADR #6526
