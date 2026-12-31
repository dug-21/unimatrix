# vnc-051-agent-7b-cli-dispatch Report: C1 cli-dispatch

Local mode is done on the shared parts. `--slug` and `--dry-run` do not exist yet: they need C2.

## Files (uncommitted)
Under `crates/unimatrix-server/`:
- `src/snapshot.rs` (412 lines): `SnapshotArgs`, `run`, `Stage`, `CopyJob`, `copy_store`, local mode on them
- `src/snapshot/index_copy.rs` (369): `find_vector_files`, `copy_vector_files`, `remove_if_exists` deleted
- `src/main.rs` (2420 -> 2403), `src/main_tests.rs` (1448, unchanged)
- `src/snapshot_tests.rs` (768): `Project` and its methods `pub(super)`; the listed tests changed; 4 new tests
- `src/eval/profile/layer_tests.rs`: one comment that named a deleted function
- `tests/snapshot_slug_cli.rs` (260), `tests/snapshot_common/mod.rs` (166), new (D-085)

## Tests
- Third run, `cargo test -p unimatrix-server --no-fail-fast`: 5329 passed, 0 failed, 3 ignored. Of these: lib 4960, bin 139, `snapshot_slug_cli` 11.
- An earlier full run did not finish: `eval::runner::sweep_tests::test_ac14_correlated_sweep_non_vacuous` failed, and a `bridge::tests` test hung for over 5 minutes until I killed the process. Both passed alone and in the last full run. The failure message was not kept, so the causes are unknown. Neither test calls snapshot code. They were not run on the unchanged commit.
- `cargo fmt --check` clean. `just size-ratchet-gate` passes, but it covers commits only; the files above are within their limits.
- Clippy: dead-code and unused-import findings for C3, C4, C8, C9 items that only C2 uses, so `just rust-clippy` fails until C2. No `#[allow]` added in production code.
- Not run: `just rust-test`, `just ci-pr`.

## Left to C2
1. `SnapshotArgs`: fields `slug` and `dry_run`, the group `target` in place of `required = true` on `out`, and the help for them. `out` is already an `Option`, so `main.rs` and `main_tests.rs` need no change.
2. `run`: the slug arm, the refusal of invalid combinations, and `Failure`.
3. `Stage`: `Reserved` and `BeforeRename`.
4. `Env::for_process`.
5. Module docs of `snapshot.rs`: the two modes.
6. Tests: `test_snapshot_args_exactly_one_mode`, `test_run_refuses_invalid_combinations` and `test_usage_errors_create_nothing` for the slug forms (now only "no option": `test_run_refuses_missing_target`, `test_snapshot_without_target_is_a_usage_error`); `snapshot --help` for `--slug`; `Home::seed(slug, ..)`.

## Departures
1. `Stage` is in `snapshot.rs`, not in `snapshot/slug.rs`, because `copy_store` needs it now. C2 can move it.
2. Errors of `created.file` and `sidecars_of` in `copy_store` get the path and action; the pseudocode passes the bare `io::Error`.
3. D-103: the refusal names the index directory `<hash>/vector`, not the hash directory. The command stops earlier if `unimatrix.db` is missing, so at this point the hash directory always existed, and only `vector` can be new. Text: "only the missing directory '<path>' was created; choose a new path for --out".

## For decision
1. **"nothing was written" in two older refusals** can be false in the same way as in D-103: "'vector' already exists" (the project's index directory may have been created) and "leads to" (also, `vector/` was created and removed again). Left as they are, because D-103 names only the `--out` refusal and FR-38 keeps these guards.
2. **SQLite deletes existing `<out>-journal` and `<out>-wal` files**, on success and when the write fails. This does not meet "removes nothing else" (AC-19) and "an existing `<out>-wal` survives" (test plan). Our cleanup does not touch them, and they survive a failure before the write (tested with a corrupt source). SQLite does the same without the pre-created file, so it is not new. Options: accept it, or refuse if one of these files exists (a change in local mode).

## Tests not written
- Small tmpfs (R-12.6): replaced by a file size limit, which makes the database write fail (`test_out_retry_after_failure`). A full disk itself is not tested.
- Local-mode twin of the read-write fallback: no source is known for which it helps (D-102); `test_only_local_mode_opens_twice` covers the open.
- Failure after `Stage::DatabaseWritten` in local mode. The stage hook is there for it.
- `test_out_as_root_does_not_switch_users` needs `sudo -n` and fails without it (D-088).

## Unimatrix entries consulted
#6529, #6020. Read as titles in the briefing only: #6498, #6438, #1192, #4577. The other ADRs (#6526, #6527, #6542, #6536) were used through ARCHITECTURE.md, the pseudocode and the C4 to C6 reports, not read in full.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 10 entries; #6529 (from the ADR index) governs this component
- Stored: entry #6545 "VACUUM INTO deletes foreign -journal and -wal files beside its output, also when it then fails" via context_store
