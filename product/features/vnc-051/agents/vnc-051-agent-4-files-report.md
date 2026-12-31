# vnc-051-agent-4-files Report: C4 files

## Files
- `crates/unimatrix-server/src/snapshot/files.rs` (new, 217 lines)
- `crates/unimatrix-server/src/snapshot/files_tests.rs` (new, 454 lines)
- `crates/unimatrix-server/src/snapshot.rs` (`mod files;` only)

## Tests
- `cargo test -p unimatrix-server --lib snapshot::files`: 24 passed, 0 failed.
- `cargo test -p unimatrix-server --lib snapshot::`, before `guards.rs` was added: 59 passed, 0 failed.
- `cargo build --workspace` passes. `rustfmt --check` is clean. Clippy reports 11 findings in `files.rs`, all "never used" (see below).
- By `strace`: `renameat2` with `RENAME_NOREPLACE` is the call that succeeds here, so both it and the fallback are exercised.
- Not run: `just rust-test`, `just size-ratchet-gate` (it compares commits, and this is uncommitted).

## Left for later components
- `sync_dir`, `sync_file`, `Created` and the rest have no caller until C1, C2 and C6, so the build prints dead-code warnings. No `#[allow]` was added.
- From `test-plan/files.md`: the umask 0000 test covers `dir`, `shared_dir` and `file`. "Every `Stage`, temporary index files and `-journal`", the CLI mode poller and `test_sync_order_in_trace` need C1, C2, C5 and C6.

## For decision or attention
1. `undo` follows the pseudocode for a recorded directory that was replaced by another *empty* directory: `remove_dir` removes it, because only the ancestors of a path are compared by dev/ino, not the path itself. No content can be lost. Comparing the path too would be a small change.
2. The ancestor check compares paths as text. `slug-mode.md` records `vector` under the resolved `partial` but the reservation under `archive.partial`. If the two differ (`HOME` reached through a link), a replaced `.partial` is not noticed for the paths under the resolved name. Recording all paths in one form in C2 avoids that.
3. `undo` prints paths as `'{path}'`, as in `files.md`. `pseudocode/OVERVIEW.md` says that slug-mode messages use `guards::quote`.
4. `nix` 0.31 has `renameat2` only for Linux with glibc. No `cfg` was added (D-091), so the crate does not build for macOS or musl.

Readings of the pseudocode, not departures: a recorded ancestor that is missing counts as "already gone" (R-06.7), not as replaced. `remove` uses the same ancestor check as `undo`, and keeps the path recorded if removal fails.

## Unimatrix entries consulted
#6527, #6020, #6506

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nothing specific to file creation or cleanup; #6527 and #6506 were the relevant entries
- Stored: entry #6540 "Publish a directory with renameat2 RENAME_NOREPLACE; a plain rename replaces an empty target directory" via context_store
