# Test Plan: C2 slug-mode

Files: `snapshot/slug_tests.rs` (through `Env`), `tests/snapshot_slug_cli.rs`, `tests/snapshot_slug_refusals.rs`. Risks: R-01, R-04, R-06, R-08, R-09, R-12, R-16, R-18, R-19. ACs: 03 to 05, 07 to 09, 11, 19, 29, 31 to 33, 35, 37, 41, 42, 47. B-03 to B-06, B-11.

## Naming and reservation (Test)

| Test | Assertion |
|---|---|
| `test_name_format_and_order` | Matches `^\d{8}T\d{6}\.\d{3}Z$`; text order equals time order across second, day and year ends and within one second. CLI twin with `TZ=Asia/Tokyo`: name within the UTC start and end of the run (AC-08) |
| `test_final_name_taken` | `<name>` exists as an empty and as a filled directory: unchanged, and the run finishes under another name (AC-29, R-09.4) |
| `test_same_millisecond` | Second run started from `on_stage(Reserved)` with the same time: two names, no replacement (R-18.3) |
| `test_parent_removed_by_parallel_run` | `archive/<slug>` removed after it was found: created again (R-18.2) |

## Success (CLI)

- `test_slug_snapshot_holds_named_store` (AC-03, B-05): marker rows in `acme`, `beta` and the hash store. Only the `acme` marker is in the copy. Working directory elsewhere, target `$HOME/archive/acme/`.
- `test_stdout_is_one_line` (AC-09, R-19.1): one line, absolute, existing directory with `unimatrix.db` and `vector/`; also for a store without an index, where the warning is on stderr only.
- `test_two_runs_give_two_snapshots` (AC-07, B-03): hash of the first unchanged after the second; each loads with its own index. Then remove the source store and open the first again (R-09.5).
- `test_parallel_runs` (AC-37): 8 processes at once, `archive` missing, 10 rounds. All exit 0, 8 different paths, each passes `integrity_check` and loads, no `.partial` left.
- `test_stores_are_unchanged` (AC-11, R-04.1, .2, .3, .5): server stopped, stores with unusual valid modes and an older schema version. After success, refusal and failure only `-wal`/`-shm` in the source differ; the hash store is not created; the schema version is the same in store and copy.

## Refusals: shared table, dry run and real run (AC-33)

`test_dry_run_and_real_run_refuse_alike` runs every row in both forms on the same tree. Exit 1 for both (2 for usage errors), the error on stderr has real line breaks and no `\n` or `\"` escapes (`Failure`, D-087), the reason of the real run occurs in the output of the dry run, tree unchanged (AC-31), stdout of the real run empty.

Rows: unknown slug (path named); `v1`, `health`, `observe`, `tools`, `../x`, upper case, empty, too long; `--project-dir` that does not exist; dangling `vector`, also with control characters in the target (D-122, dangling-link-error.md); linked index file; metadata with `basename` `../x` and an absolute path; every row in store-protection.md that runs as a normal user; too little space; AC-49 as root (server-user.md). Rows for AC-43 and AC-44 run in the image in both forms.

Further dry-run tests:

- `test_dry_run_output` (AC-32, B-11): resolved archive path, target path, source path, each action, each guard by name, "archive permissions" on its own line, "nothing was written", "a real run uses its own timestamp". A real run on the same tree then succeeds.
- `test_dry_run_not_checked` (AC-35): the texts "whether the database can be opened", "whether the index is complete", "whether the target is writable". A corrupt database and a truncated graph still give exit 0.
- `test_dry_run_prints_all_refusals` (R-08.3): two defects, both printed; the real run reports the first in ADR-006 order.
- `test_dry_run_not_determined` (R-08.5, .8): invalid slug, missing store, unreadable store. The rest is "not determined"; for the unreadable store the caller check is shown. With a refused caller only "archive permissions" is "not determined" (AC-32, D-090): server-user.md.
- Tree comparison with `archive` absent and present, server stopped (AC-31): no `-wal`/`-shm` appears. Positive control: a real run does create them on the same store.
- Read-only filesystem (R-08.10): mount through `as_root`. The dry run is not refused for the directory (EROFS is not "permission denied"); the real run fails and leaves nothing.

## Free space (AC-42, R-12)

- `Env::free_space` at `needed - 1` and `needed`: refused with both amounts and nothing created; accepted.
- `bytes_needed`: includes a large `-wal` and the index files; a missing `-wal` counts as 0. A `vector` that is a plain file (`ENOTDIR` for the index files) counts as 0, not as an error.
- `test_vector_as_plain_file` (CLI, D-087): the dry run gives exit 0 with "vector directory", "index files are regular files" and "free space" as `ok`. The real run gives exit 0, an empty `vector/`, the damage warning on stderr and a database that opens. The file in the store is unchanged.
- `free_space` returns `Err`: refused in both forms.
- `test_needed_space_unknown` (CLI, D-114): `unimatrix.db` of the store is a link to a file with a 253-character name, so the name of its `-wal` is too long to look up. A `-wal` that links to itself does not reach this check: it is refused earlier as a store entry. The real run and `--dry-run` are refused with "cannot determine the space needed" and the system error; the dry run shows it on the "free space" line; `archive` is not created. Database moved back to its place, same command: success.
- `archive` on another filesystem: the closure receives the nearest existing directory among `archive/<slug>`, `archive`, `HOME`.
- CLI: `HOME` on a tmpfs that is too small; tree unchanged.
- Disk full in spite of the check (R-12.5): store base and archive on a small tmpfs, `free_space` reports a large value. Separately for index copy and database copy: error, all created paths gone, and a write to the store works afterwards.

## Failure and interruption

- `test_failure_at_each_stage` (AC-19, R-06.1, .2): failure at `Reserved`, `IndexCopied`, `DatabaseWritten`, `BeforeRename`, with unrelated files in `archive` and `archive/<slug>`. Existing levels survive, created ones are gone, the next run succeeds. The error states what the cleanup did, and it matches the tree; with a failed cleanup it names what is left (D-096).
- `test_guard_runs_after_creation_and_before_rename` (R-01.7): dangerous link placed at `Reserved`, then at `BeforeRename`: refused, nothing of the run left, the link's store unchanged. The error says that the partial snapshot was removed, not "nothing was written" (D-096).
- `test_store_deleted_during_run`: failure with cleanup; the store is not created again.
- `test_sigkill_leaves_only_partial` (AC-29, B-04): kill during the index copy, during the database copy and before the rename. Only `.partial` remains; the next run succeeds and leaves it unchanged. Assert that the process died from the signal and that the stage was reached; a run that finished first is repeated, not passed. Deterministic way: `strace -e inject=<syscall>:signal=KILL`.
- `test_sync_failure_before_and_after_rename` (AC-41, AC-47): `Env::sync_dir` fails before: cleanup. After: `Err` that names the snapshot and the host crash, stdout empty, snapshot stays and loads.
- `test_closed_stdout_and_stderr` (AC-47 as narrowed by D-127, R-19.2): stdout is a pipe with no reader: exit 1, no "PANIC" on stderr, snapshot named and present. A closed file descriptor 1 is outside AC-47 and not tested: the Rust runtime reopens it as `/dev/null`, so the run exits 0 and the path is lost. With closed stderr and an index warning, the snapshot is complete (R-19.3).

## HOME (R-16.3) and edge cases

`HOME` unset, empty, relative, with a trailing slash, through a link: an error, or `$HOME/archive`. Slug of maximum length; slug that looks like a hash; `archive/<slug>` with unknown entries (left alone); `archive` as a file (refused).
