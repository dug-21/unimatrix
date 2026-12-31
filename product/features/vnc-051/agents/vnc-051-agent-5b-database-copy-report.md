# vnc-051-agent-5b-database-copy Report: C5 database-copy

## Files
Commit e7e7ee4f (pure move, existing tests unchanged, 90 snapshot tests pass):
- `crates/unimatrix-server/src/snapshot.rs`
- `crates/unimatrix-server/src/snapshot/database.rs`, `crates/unimatrix-server/src/snapshot/index_copy.rs` (new)

Uncommitted (C5):
- `crates/unimatrix-server/src/snapshot/database.rs` (97 lines): `OpenMode`, `write_copy`, `vector_mappings`; `do_snapshot` is gone
- `crates/unimatrix-server/src/snapshot/database_tests.rs` (new, 492 lines)
- `crates/unimatrix-server/src/snapshot.rs`: calls `write_copy` instead of `do_snapshot`
- `crates/unimatrix-server/src/test_support.rs`: `ran_with_umask_0`, moved out of `files_tests.rs`
- `crates/unimatrix-server/src/snapshot/files_tests.rs`: uses that helper

## Tests
- `snapshot::database`: 13 passed, 0 failed; the same in 30 repeats, and in 10 more under full CPU load.
- `cargo test -p unimatrix-server`: 0 failed (lib: 4927 passed, 1 ignored). The working tree also held another agent's uncommitted C3 edits.
- `cargo build --workspace` passes. `just size-ratchet-gate` passes, but it covers commits only; the uncommitted files are below their limits.
- Not run: `just rust-test`, `just rust-clippy`. Plain clippy reports two findings in `database.rs`: `OpenMode::ReadOnly` and `vector_mappings` are unused until C1, C2 and C6. No `#[allow]` was added.
- ADR-005 holds through sqlx on the bundled SQLite: inode and 0600 kept, `-journal` 0600 under umask 0000, filled file refused, copy not in WAL mode.

## For decision
1. `test_local_mode_falls_back` could not be written as planned. SQLite reads the source only at the first statement, so the read-only connect succeeds for a WAL store in a 0500 directory, a hot rollback journal and a file that is no database; the error comes from `VACUUM INTO`. The fallback runs only if the connect fails, as before this change, and no source was found that it helps. The code follows the pseudocode (D-008). `test_only_local_mode_opens_twice` proves instead that only `ReadOnlyOrFallback` makes a second open. Choices: keep it, drop the fallback, or also fall back after a failed statement (changes local mode).

## Departures and limits
2. `snapshot.rs` already calls `write_copy`, with `out_resolved`, so that no second copy function stays. The local-mode `VACUUM INTO` error now shows the resolved output path and the source. Local mode does not create the file as 0600 yet: that is C1.
3. `test_read_only_never_falls_back` checks the error and an unchanged store, not the number of opens. The `strace` proof of AC-28 needs the CLI (C2).
4. Left for C2 and C6: `test_snapshot_during_writes` with the `Stage` hooks, and `test_snapshot_during_compaction_and_save`. The consistency and overlap checks exist here at `write_copy` level (`test_copy_during_writes`).

## Unimatrix entries consulted
#6529, #6527, #6020, #6506

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6529 relevant; #6506 through the files report
- Stored: entry #6544 "A read-only connect in sqlx-sqlite does not read the database; errors come at the first statement" via context_store
