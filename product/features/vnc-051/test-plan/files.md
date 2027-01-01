# Test Plan: C4 files

Files: unit tests of `snapshot/files.rs` (inline, or `files_tests.rs` if it gets long), `tests/snapshot_slug_cli.rs` for the trace. Risks: R-06, R-07, R-09. ACs: 15, 16, 19, 29, 41.

## Private creation

| Test | Assertion |
|---|---|
| `test_files_are_private_under_umask_0` | The test re-executes its own binary (pattern: `tests/vector_index_damage.rs`), and the child sets umask 0000 without `main`. Files 0600, directories 0700, at every `Stage`, temporary index files and `-journal` included (AC-15, R-07.2) |
| `test_create_is_exclusive` | File, link and dangling link at the path: `AlreadyExists`, link target not created |

CLI: under umask 0000, a poller lists modes of everything below `.partial` while the binary runs, with a store large enough to be seen; assert at least one sample, and no group or other bit in any. Repeat for `--out`.

## `Created::undo`

| Test | Assertion |
|---|---|
| Reverse order | Files, then directories; unrelated files beside and above untouched |
| `shared_dir` | Goes only if this run created it and it is empty |
| `sidecars_of` | `-journal`, `-wal`, `-shm` created later are removed; ones that existed before survive (R-06.3). This is about `undo` only; SQLite may delete `-journal` and `-wal` itself (D-117, cli-dispatch.md) |
| Path already gone | Not reported (R-06.7) |
| Created path replaced by a link to a file and to a directory | Target untouched (R-06.6) |
| Unknown file in a created directory | Directory stays, file untouched, directory named as left over |
| Removal fails (parent 0500) | Cause first, then what is left; no advice to delete anything else (R-06.4, .5) |
| Drop without `undo` | Nothing removed |

## `rename_no_replace` (R-09.4)

Target missing: moved. Target is an empty directory, a filled directory, a file: `AlreadyExists`, source and target unchanged. The same cases for the fallback, called directly. The empty directory is the case a plain `rename` would replace.

## Sync and order (AC-41, R-09.2)

`test_sync_order_in_trace` (CLI, `strace -f -y`, trace of `fsync`, `fdatasync`, the `rename` family and `write`):

1. Before the rename: `unimatrix.db`, every index file, `vector/`, `.partial`, `archive`, `HOME`. The expected list comes from the finished directory, not from a constant.
2. One rename `.partial` to the final name.
3. Then a sync of `archive/<slug>`.
4. Then the write of the path to fd 1.

Run it with `archive` missing and with `archive` present; `archive` and `HOME` are synced both times. If `strace` is missing the test **fails**; there is no skip. See OVERVIEW.md, Prerequisites.

`test_sync_dir_error_is_returned`: missing directory gives `Err`. Failing sync before and after the rename: slug-mode.md.

## Review

Every creation call in `snapshot/` uses `create_new` or `create_dir` (AC-16); no `remove_dir_all`.
