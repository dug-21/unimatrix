# Test Plan: C1 cli-dispatch

Files: `snapshot_tests.rs`, `main_tests.rs` (no growth), `tests/snapshot_slug_cli.rs`. Risks: R-06, R-07, R-14, R-16. ACs: 06, 15 to 19, 22, 24, 34, 39. B-07, B-08, B-12.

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
| `test_out_retry_after_failure` | Make the write fail, run again with the cause removed and the same command: success (R-14.5) |

In-process, failure in each step with an unrelated file next to `--out`: only the created paths are gone. An existing `<out>-journal`, `-wal` or `-shm` survives (R-06.1, R-06.3).

## Unchanged behaviour (R-14, AC-22)

- `test_out_has_no_slug_mode_checks`: with `~/archive` at 0777, with an unreadable directory beside the store, and with a store base of another owner simulated through `as_root`, `--out` succeeds. As root no user switch takes place: output owner is root.
- With too little free space (small tmpfs): no text about space needed and available; the run fails while writing and cleans up (R-12.6).
- The read-write fallback still works in local mode: twin of the C5 test, with `ReadOnlyOrFallback`.
- No `.partial` name appears at any stage; stdout stays empty.
- The existing tests pass. Only the four tests in ARCHITECTURE.md "Existing Tests That Change" differ. Review maps each changed assertion to a row of FR-36.

## Edge cases

`--out` in `HOME` or in the store base: a failure message names only paths the run created and suggests no deletion of a directory (R-06.5, #6434).
