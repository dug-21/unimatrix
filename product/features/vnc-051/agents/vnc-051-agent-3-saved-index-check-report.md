# vnc-051-agent-3-saved-index-check report

Component C7 saved-index-check (`unimatrix-vector`).

## Files

Committed as `08cd4a88` "impl: pure move for saved-index check (#1245)":
- `crates/unimatrix-vector/src/saved_index.rs` (new; `verify`)
- `crates/unimatrix-vector/src/dump_check.rs` (`check_files_with_points`)
- `crates/unimatrix-vector/src/persistence.rs` (`load` calls `verify`)
- `crates/unimatrix-vector/src/lib.rs` (`mod saved_index;`)

Uncommitted:
- `crates/unimatrix-vector/src/saved_index.rs` (`SavedIndex`)
- `crates/unimatrix-vector/src/metadata.rs` (`names_other_directory`)
- `crates/unimatrix-vector/src/lib.rs` (re-exports)
- `crates/unimatrix-vector/src/saved_index_tests.rs` (new), `metadata_tests.rs`

## Tests

| Run | Result |
|---|---|
| `cargo test -p unimatrix-vector`, code of `08cd4a88` | 165 passed, 0 failed; no existing test changed |
| `cargo test -p unimatrix-vector`, final | 171 passed, 0 failed (6 new) |
| `vector_index_damage` (server crate), code of `08cd4a88` and final | 1 passed, 0 failed, each |
| `cargo clippy -p unimatrix-vector --all-targets -- -D warnings`, final | clean |
| `just size-ratchet-gate` | PASS, but it compares commits: the uncommitted files were not covered. `saved_index.rs` 109 lines, `saved_index_tests.rs` about 340 |

Not run: `just rust-test`, `cargo build --workspace`, `just infra-suite`.

## Issues

1. The first commit is not only a move. As the pseudocode says, it also adds `check_files_with_points`, which counts points per ID. `load` ignores the result.
2. The checksum error names `graph.parent()` instead of `dir`, as in the pseudocode. The text differs only if `dir` was passed with a trailing slash.
3. `names_other_directory`: the pseudocode treats `\` as a separator on every platform, the test plan only where it is one. Implemented as in the pseudocode; `a\b` is tested as true.
4. `/usr/local/lib` has no `libonnxruntime`, so `unimatrix-server` tests do not link here. `vector_index_damage` ran with the pinned library in a scratch directory (#6539). `just rust-test` needs the same or an installed library.
5. `cargo doc` with `-D warnings` fails on two links in `index.rs`, which this work did not touch.

Unimatrix entries consulted: #6526, #6376, #6020

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; used ADR #6376 (file checks), and #6526 from the ADR index
- Stored: entry #6539 "Link unimatrix-server tests without a system libonnxruntime: install the pinned wheel to a private prefix"
