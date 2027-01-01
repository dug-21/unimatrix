# Test Plan: C1 cli-dispatch

Files: `snapshot_tests.rs`, `main_tests.rs` (no growth), `tests/snapshot_slug_cli.rs`. Risks: R-06, R-07, R-12, R-14, R-16. ACs: 06, 15 to 19, 22, 24, 34, 39, 42. B-07, B-08, B-12.

## Parser and dispatch (unit)

Test-only `Parser` around `SnapshotArgs` in `snapshot_tests.rs`.

| Test | Assertion |
|---|---|
| `test_snapshot_args_exactly_one_mode` | `--out x`, `--slug s` and `--slug s --dry-run` parse. Neither, both, both with `--dry-run`, and `--out x --dry-run` give a clap error |
| `test_run_refuses_invalid_combinations` | `run()` with hand-built `SnapshotArgs` (neither, both, dry run without slug) returns `Err`, and the base is unchanged |
| `test_snapshot_command_parsed` | Changed in place to the `SnapshotArgs` variant |

## Usage errors (CLI: B-07, B-12)

`test_usage_errors_create_nothing`: `--slug s --out p`, no option, each also with `--dry-run`, and `--out p --dry-run`. Exit code **2**, `tree()` equal, nothing at `p`. The store `s` exists and is valid, so only the usage can fail.

## Help (CLI: AC-24, AC-39)

- `snapshot --help`: `--slug`, `--dry-run`, the archive location, the conflict with `--out`, that `--project-dir` selects neither store nor archive in slug mode, and the existing sensitivity warning.
- `export --help`, `import --help`: the base of `--slug` comes from `HOME`; no text says that it comes from `--project-dir`.

## Local mode (CLI: B-08)

| Test | Assertion |
|---|---|
| `test_out_success_is_private` | Child with umask 0000: exit 0, stdout empty, path on stderr; database and index files 0600, `vector/` 0700 (AC-15). Source index files are 0644 first |
| `test_out_refuses_anything_that_exists` | File, empty file, directory, link, dangling link at `--out`: exit 1, the object unchanged (type, inode, content), no `vector/` (AC-16) |
| `test_out_link_to_missing_database_of_another_project` | Refused; `unimatrix.db` of that project still missing (AC-17) |
| `test_out_bare_name` | From an empty working directory, `--out s.db` and `--out ./s.db` give the same file names and both databases open (AC-18) |
| `test_out_names_are_literal` | `file:x.db?mode=memory`, `a?b.db`, `a%20b.db`: the literal file exists, is not empty and passes `integrity_check`; no other file appears (R-07.5) |
| `test_out_retry_after_failure` | Make the write fail although the space check passed (file size limit), run again with the cause removed and the same command: success (R-14.5) |

In-process, failure in each step with an unrelated file next to `--out`: only the created paths are gone. An existing `<out>-journal`, `-wal` or `-shm` survives our cleanup (R-06.1, R-06.3).

**Exception to AC-19 (D-117, #6545):** SQLite itself deletes an existing `<out>-journal` and `<out>-wal` when it writes the copy, on success and if the write fails. This is accepted as SQLite's behaviour; `<out>-shm` stays. So no `--out` run asserts anything about `-journal` and `-wal`; that our own cleanup keeps older ones is tested on `undo` (files.md).

- Failure before SQLite writes (source is no database), `test_failed_database_copy_is_cleaned_up`: all three exist beforehand; the unrelated file and `<out>-shm` survive, `vector/` is gone, and a retry succeeds.
- Failure during the write (D-126, R-06.3): `test_out_disk_that_fills_up` with an existing `s.db-shm` beside `s.db`, on a small tmpfs, for the index copy and the database copy. The run fails; `s.db-shm` has the same content and the unrelated file is still there; nothing else is left. The database case has to fail inside `VACUUM INTO`, otherwise SQLite never touched the output. After enlarging the tmpfs, the same command succeeds.

## Free space (AC-42, R-12.6, D-110, ADR #6552)

Local mode refuses before anything is copied, with the same function as slug mode. These tests cover R-12.6.

| Test | Assertion |
|---|---|
| `test_out_too_little_space` (CLI) | `--out` on a tmpfs of 64 KiB (as `test_too_little_space` in `snapshot_slug_refusals.rs`), with an unrelated file in it. Exit 1, stdout empty, "not enough free space in '<directory of --out>'", bytes needed and available. The directory is unchanged: no database, `vector/`, temporary file or side file |
| Same test, retry | Remount the tmpfs larger (`mount -o remount,size=..`), same command: success, and the unrelated file is still there |
| `test_out_free_space_limit` (in-process, `run_snapshot_inner`) | `needed - 1` refused with both amounts; exactly `needed` accepted. `needed` is the sum of database, `-wal` and index files. The closure gets the resolved directory of `--out`, also for a bare name and for a parent that is a link, and not `HOME` or the store |
| `test_out_space_unknown` (in-process) | `free_space` returns `Err`: refused, system error in the text, nothing created at `--out` |
| `test_out_needed_space_unknown` (in-process, D-114) | `unimatrix.db-wal` of the project is a link to itself and `free_space` returns `u64::MAX`: refused with "cannot determine the space needed", the system error and "nothing was written"; the directory of `--out` is empty. Link removed, same run: success |
| `test_out_with_unsearchable_vector` (CLI, D-113) | Project `vector` directory with mode 0000: its index files are left out of the count, and the run is not refused. Exit 0, stdout empty, damage warning on stderr, empty `vector/` beside the database, and the database passes `integrity_check` with all entries |
| `test_out_space_refusal_says_what_was_written` (in-process) | Project `vector` directory missing before the run, so step 1 creates it: the error does not say "nothing was written" and names it. Nothing created: the error says "nothing was written" (D-103) |
| Order | `--out` exists and there is too little space: the error is the existing `--out` |

The check is no reservation. A disk that fills up later still fails while writing and is cleaned up: `test_out_retry_after_failure`, and in-process with `free_space` reporting a large value on a small tmpfs, for index copy and database copy.

`--out` with `--dry-run` stays a usage error (D-108), so nothing predicts this refusal.

## Unchanged behaviour (R-14, AC-22)

- `test_out_has_no_slug_mode_checks`: with `~/archive` at 0777, with an unreadable directory beside the store, and with a store base of another owner simulated through `as_root`, `--out` succeeds. As root no user switch takes place: output owner is root.
- Free space is the one slug-mode check that also applies here (D-110). Caller and archive checks do not (D-044).
- The read-write fallback still works in local mode: twin of the C5 test, with `ReadOnlyOrFallback`.
- No `.partial` name appears at any stage; stdout stays empty.
- The existing tests pass. Only the four tests in ARCHITECTURE.md "Existing Tests That Change" differ. Review maps each changed assertion to a row of FR-36.

## Edge cases

`--out` in `HOME` or in the store base: a failure message names only paths the run created and suggests no deletion of a directory (R-06.5, #6434).
