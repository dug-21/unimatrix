# vnc-051-agent-4-store-protection: C3 store-protection

## Files (under `crates/unimatrix-server/src/`)

- `snapshot/guards.rs` (new, 402 lines): `ArchivePaths`, `Guard`, `check`, guard names. Re-exports the resolver and the texts, so C2 can use `guards::...` throughout.
- `snapshot/refusals.rs` (new, 289): refusal texts, `quote`, `repair`.
- `snapshot/resolve.rs` (new, 115): `Unreadable`, `resolve_missing_ok`, access check.
- `snapshot/guards_tests.rs` (new, 813), `snapshot/refusals_tests.rs` (new, 216).
- `snapshot.rs`: `mod guards; mod refusals; mod resolve;` only.

`ArchivePaths` is in `guards.rs`, as in the pseudocode. Not committed, as instructed.

## Tests

`cargo test -p unimatrix-server --lib snapshot::`: 87 passed, 0 failed, of which 28 are C3; the rest are C4 and existing tests. `cargo build --workspace` has no errors, `cargo fmt --check` is clean. The workspace test suite was not run.

The printed host commands are executed for real (`sudo -n`), also with foreign owners and hostile names, and the check then passes. The container line is only checked for its arguments, with a stub `docker`.

## Deferred tests

- Rows for `tests/snapshot_slug_refusals.rs` (CLI, dry run and real run, whole snapshot after a repair): need C1 and C2.
- Source cases decided before `check`: "no store found" for a plain file, loop at the source's `unimatrix.db`, no `project register`: C2.
- A real bind mount: container-proof. The unit test replaces the device and inode of the archive instead.

## Departures from the pseudocode

1. The resolver is in its own file `snapshot/resolve.rs`; `guards.rs` was 506 lines with it. `resolve.rs`, `refusals.rs` and `refusals_tests.rs` are not in the brief's file list.
2. If the target paths cannot be resolved for a reason that was not refused already (I/O error, link loop at the final path), `check` refuses. The pseudocode skips the store rules, which would let the real run go on without them.
3. `cannot_use` names exactly the missing permissions, for example "cannot write to", not always "write to and search".
4. The text for a target inside a store reached through a link also says where the link leads. The same refusal is listed once.
5. Test plan: printed lines are run with `bash -c`, not `sh -c`. `/bin/sh` is dash here, which does not know `$'...'` (names with control characters or not UTF-8). An operator with a dash login shell has the same limit.

## Issues to decide

1. D-089: the limit uses the resolved `archive` and base. If `archive` is itself a link, for example to `/etc`, the snapshot is refused, but a store that links to an unreadable directory below `/etc` would still get a printed `chown`/`chmod`. Same if the base links to such a directory. Implemented as in the pseudocode and ADR #6537. Fix for `archive`: do not count it as a limit when it is a link.
2. `owners_differ` says that `chown -hR` does not change the target of a linked `unimatrix.db`. That is wrong if the target is inside the same store directory. Implemented as written.
3. "nothing was written" is also printed by the second and third check, where `.partial` exists until `undo` removes it.
4. Nothing calls C3 until C2, so the lib build has `dead_code` and `unused_imports` warnings and `just rust-clippy` (`-D warnings`) fails until then. No `#[allow]` added. No other clippy finding in these files.
5. `just size-ratchet-gate` passes, but it compares commits and does not see this work. All files are under their limits; repeat after the commit.

Unimatrix entries consulted: #6537, #6521, #6531, #6536, #6020, #6263

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6537 and #6263 applied; ADRs #6521, #6531, #6536 and #6020 read
- Stored: entry #6541 "Path checks that must hold for missing link targets: resolve component by component, and print hostile names with $'...'" via context_store
