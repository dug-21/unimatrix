# Test Plan: C5 database-copy

Files: unit tests of `snapshot/database.rs`, `snapshot/slug_tests.rs`. Risks: R-04, R-07, R-17. ACs: 02, 15, 28; NFR-05.

## Regression on the bundled SQLite, through sqlx (permanent, R-07.1)

Not yet checked through sqlx (pattern #6506), so write these first.

| Test | Assertion |
|---|---|
| `test_vacuum_into_keeps_private_file` | Pre-created empty 0600 file: after `write_copy` same inode, mode 0600, `integrity_check` is ok. Runs in the umask 0000 child of files.md |
| `test_journal_is_private` | `-journal` seen during the copy is 0600, and gone afterwards |
| `test_vacuum_into_refuses_filled_file` | Existing content: error, content unchanged |
| `test_copy_is_not_in_wal_mode` | Read-only open of the copy leaves no `-wal`/`-shm` |

If one fails after an SQLite update, ADR-005 no longer holds: raise it, do not adapt the test.

## Open modes

| Test | Assertion |
|---|---|
| `test_read_only_never_falls_back` (AC-28, R-04.4) | WAL store without `-wal`/`-shm` in a directory with mode 0500, so the read-only open fails. `ReadOnly`: error contains the database path, source tree unchanged |
| `test_local_mode_falls_back` | Same reason for the failed read-only open, but a source that opens read-write: `ReadOnlyOrFallback` succeeds. Choose the setup by checking today's behaviour first |
| `test_corrupt_source` | Error names the source; cleanup runs; error type survives `block_export_sync` (R-06) |
| `test_old_schema_is_not_migrated` | Same schema version in store and copy (R-04.5) |

CLI trace as additional proof of AC-28: in the `strace` run of files.md, no `openat` of the source `unimatrix.db` with `O_RDWR` or `O_CREAT`. `-shm` may be opened read-write (D-025).

## Consistency under load (AC-02, R-17)

`test_snapshot_during_writes`: a writer thread with its own pool commits transactions of 10 rows, each with one batch number. The store is prefilled (several MiB). Record the last committed batch, run the snapshot, stop the writer.

- `integrity_check` is ok.
- All batches committed before the start are present.
- Every batch in the copy has exactly 10 rows.
- Writer errors: 0.
- Overlap: at least one commit has a time between `IndexCopied` and `DatabaseWritten`. Otherwise the test fails with "no overlap"; enlarge the prefill, do not remove the check.

`test_snapshot_reads_the_wal` (R-17.3): committed rows that are only in the WAL (autocheckpoint off, connection open) are in the copy.

`test_snapshot_during_compaction_and_save` (R-17.2): real index compaction and dump at `IndexCopied` while the writer runs.

## `vector_mappings`

Returns `(entry_id, hnsw_data_id)` as `u64`, also for large values; empty table gives an empty list; missing table gives `Err` (used in index-copy.md); leaves no side files beside the copy.
