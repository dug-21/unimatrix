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

# Update: D-095 to D-098

This replaces issues 1 to 3 above. The departures are accepted (D-097). Only `guards.rs`, `refusals.rs` and their test files changed. Not committed.

- **D-095:** if a linked `unimatrix.db` leads to a file inside the store directory and the `chown -hR` is printed, the text no longer mentions the link. Outside, it still says that the command does not change the target.
- **D-096:** no refusal says "nothing was written" any more. The caller adds what is true, see below.
- **D-098:** `repair` accepts only directories in `<HOME>/<name of the base>` and `<HOME>/archive`, and only if that path is not itself a link. With a linked base or archive nothing behind it gets a command, also no `chown -hR`; `owners_differ` then says "because the store base is a link".

Tests: `cargo test -p unimatrix-server --lib snapshot::guards`: 31 passed, 0 failed (3 new, 3 extended).

## Interface for C2 (D-096)

```rust
guards::nothing_written(error: &str) -> String                 // adds "nothing was written"
guards::after_cleanup(error: &str, partial: &Path) -> String   // adds what became of `.partial`
```

| Failure | Call |
|---|---|
| Refusal in the plan, real run or dry run: the error on stderr | `nothing_written(refusal)` |
| After this run created `.partial`, up to the rename, including checks 2 and 3 | `let e = created.undo(cause)`, then `after_cleanup(&e.to_string(), &archive.partial)` |
| In `reserve`, before this run holds `.partial` | `created.undo(cause)` only: the directory can belong to another run, and `archive` may have been created |
| After the rename | Neither; the texts of `slug-mode.md` apply |

- `after_cleanup` looks at the disk after `undo`: "the unfinished snapshot '<path>' was removed", "... is left at '<path>'", or "it is not known whether ...". What could not be removed is already in the text of `undo`.
- `build` must tell the caller whether `reserve` succeeded.
- `nothing_written` adds nothing if the text already ends that way, as the error of `StateOwner::assume` does. Do not put the sentence into a `Guard`.
- The dry-run plan prints `Guard::refusal` as it is; its header already says that nothing was written.

## Notes

1. Reading of "at its configured path" (D-098): a link above both directories, such as `/home` -> `/usr/home`, is followed; only a link at the base or at `archive` itself removes the limit. A strict comparison as text would give no repair at all for such a `HOME`.
2. Operators whose `.unimatrix` is a link to another disk now get the path and the system error, without a command.
3. For the architect: ADR #6537, `ARCHITECTURE.md` (sample text, "Refusal text with a remedy"), `pseudocode/store-protection.md` and `test-plan/store-protection.md` ("a base that is itself a link to another disk" is listed as `Some`) still describe D-089 without D-098, and "nothing was written; to repair it, run" as one line. It is now "to repair it, run", with the outcome as the last line.

Stored in this update: nothing, the changes follow decisions of this feature.

# Update: check against ADR #6542

- `repair`: correct since the D-098 change. The limits are `<resolved HOME>/<name of the base>` and `<resolved HOME>/archive`, each only if it is not a link. This confirms note 1 above.
- `owners_differ`: "outside the store base" was already printed only for a base that is no link. The other text gave the linked base as the reason for the store's location, which is wrong if the store is itself a link. It is now "the store is at '<path>'; no command is given, because the store base is a link".
- Test cases: `test_repair_does_not_follow_a_linked_base_or_archive` (texts and `repair`, now also a linked store in a linked base), `test_check_accepts_a_base_on_another_disk`, `test_no_command_behind_a_linked_archive` (through `check`).
- `cargo test -p unimatrix-server --lib snapshot::`: 91 passed, 0 failed (31 of C3).

Unimatrix entries consulted: #6542

# Update: D-116 to D-118, ADR #6554

Not committed.

- **D-116:** `repair` gives no command if `HOME`, as configured and made absolute, differs from its resolved path (a link in any component, or `..`). This replaces note 1 of the D-095 to D-098 update. The refusals then give the path and the system error, or for an archive that others can write to or the server's user cannot use, what is wrong with it.
- `owners_differ` has its own reason for this: "the store is at '<path>'; no command is given, because the path of HOME contains a link or `..`". "outside the store base" is printed only if neither the base nor `HOME` is behind a link. `pseudocode/store-protection.md` has this text without "or `..`".
- Tests: `test_no_repair_if_home_is_not_its_resolved_path` (replaces the assertion that a link above is followed); in the CLI `test_no_command_if_a_link_is_above_home` with its twin, and two rows in `CASES` where `HOME` itself is a link, as dry run and real run.
- Docs: `docs/client-setup.md` names the link and `..` in the path of `HOME`. `README.md` does not describe repair commands.
- **D-117:** `test_failed_database_copy_is_cleaned_up` required an existing `s.db-journal` and `s.db-wal` to survive. It passed only because SQLite failed before it wrote. The two are still created, but no longer asserted. `files_tests.rs` still asserts that our own cleanup leaves older ones alone; no SQLite is involved there.
- **D-118:** the reason in `scripts/ci/quarantine.json` names the background model load. Issue 833 and the rest are unchanged.

| Check | Result |
|---|---|
| `cargo test -p unimatrix-server --no-fail-fast </dev/null` | 5399 passed, 0 failed, 3 ignored |
| `just ci-selftest` | 792 passed, 0 failed |
| `just rust-fmt`, `rust-clippy` | PASS |
| `just size-ratchet-gate` | PASS, but it compares commits; the changed files are under their limits (327, 383, 863, 907 lines) |

After the test run only a line break in a module comment of `refusals.rs` changed; fmt, clippy and the ratchet were repeated after it. `just docker-smoke` was not run; its texts for a linked base and a linked store are unchanged, and `/data` has no link. It has to be repeated after the commit, because code changed.

Unimatrix entries consulted: #6554. Stored: nothing, the changes follow decisions of this feature.
