# Test Plan: C6 index-copy

Files: `snapshot/index_copy_tests.rs`, CLI rows in `tests/snapshot_slug_cli.rs`. Risks: R-03, R-10, R-11, R-12. ACs: 12, 13, 14, 27, 42 (retry). Short `RetryPolicy` in tests. `test_shipped_retry_limits` asserts 500 ms, 1 s and 10 s.

## Outcome table (CLI, both modes, message asserted on stderr of the binary)

| Source state | `vector/` | stderr |
|---|---|---|
| Consistent, all searchable | Index, loads | No warning |
| N entries added after the save | Index | Both counts, exact |
| No checksums | Index | "could not be verified" |
| No checksums, entries missing | Index | Both warnings |
| No checksums, empty `vector_map` | Index | First warning only |
| Never saved | Empty | Vector search will find nothing (AC-13) |
| Saved empty, empty map | Metadata kept | None |
| Saved empty, filled map | Empty | Warning (D-032) |
| Truncated graph; truncated data; wrong checksum; unparsable metadata; metadata without files; wrong dimension | Empty | Warning with the reason |
| Index file 0000; metadata file 0000 | Empty | Warning (damage, not refusal) |
| No checksums and damaged | Empty | Not kept as "unverified" (R-03.10) |
| No mapped entry searchable; all entries share one ID | Empty | Warning (AC-27, D-066) |

Exit code 0 in every row. The copy of the database is complete and opens. No message says that the index belongs to the database; test with the index of another project (R-03.8, FR-29).

Refused instead (both modes): linked index file, FIFO or directory in place of a file, metadata that names a path elsewhere. `vector` directory without read permission: refusal with repair in slug mode, damage in local mode (R-11.3).

## Counts equal what search finds (AC-14, R-03.2, .7)

Load the snapshot with `VectorIndex::load`, search with each seeded vector, count the entries found: equal to "searchable" in the warning. Cases: entries added later; two entries with one data ID; two points with one ID. `eval run` twin: OVERVIEW.md, harness test 2.

## Retry (R-10)

Source changes are made from `on_stage` or by a thread, with real dumps and compactions.

| Test | Assertion |
|---|---|
| Compaction after the index copy, saved within the limit | Kept, all searchable (AC-27) |
| Same, saved after `settled_after` but announced by a file change before | Kept |
| Two compactions, second one after `DatabaseWritten` | Matching pair, or empty with warning; within the limit; `Ok` (D-049) |
| Source replaced on every attempt, with and without checksums | Empty with warning; elapsed, without the database copy, at most `give_up_after` plus one attempt (D-060) |
| Permanent mismatch of a consistent index | Waits until `give_up_after`, not `settled_after`; then empty with warning. The time of the database copy does not count (D-087): with a slow copy the retries still get the full time |
| Replaced between two of the three renames | Finished set comes from one save: compare with the bytes of both saves |
| No checksums, replaced once during the copy | Set equals the new save byte for byte; no mix (R-10.8) |
| A file becomes a link between attempts | Refused, output removed |

**One copy at a time (AC-42, D-051):** watch `vector/` at each attempt: before the next copy starts, no file of the previous one is there, and the metadata went first. At the end: no temporary and no old file. With free space for exactly one full copy on a small tmpfs, a run with one retry succeeds (R-12.7).

## Read against write errors (R-11)

- Read error at open (mode 0000) and in the middle of a file: `Unusable`, database kept. For the middle, use a reader that fails after n bytes; the copy loop is a function of its own over `impl Read` and `impl Write`, such as `copy_stream`. A writer that fails after n bytes gives the write error on the same seam.
- Write error at create, write, sync and rename: `Err`, cleanup, exit 1. `ENOSPC` on a small tmpfs is the real case.

## `vector_map` unreadable (D-061)

Table dropped from the copy at `DatabaseWritten`: empty `vector/`, warning with the reason, `Ok`.

Hostile name (AC-51, D-131, D-135): `vector_map` is a view that calls an unknown function whose name holds the names listed in database-copy.md, also those that are not UTF-8. CLI, `--slug` and `--out`: exit 0, the warning has the name in octal, nothing raw on stderr, no line starts with the planted text (`test_hostile_names_in_sqlite_errors`).

## Edge cases

Extra files and server temporary files in `vector/` are not copied and cause no failure. A numbered basename from `saved_basename` is copied and loads. `vector` as a plain file counts as a damaged index: empty `vector/`, warning, exit 0 (D-087), in both modes; slug mode also in the dry run, see `test_vector_as_plain_file` in slug-mode.md, never "no index". Warnings use `writeln!`: they appear with `RUST_LOG` unset (R-19.4).
