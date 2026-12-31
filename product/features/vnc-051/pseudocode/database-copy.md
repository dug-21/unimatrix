# C5 database-copy: `snapshot/database.rs`

## Purpose

`VACUUM INTO` a file the command created, and read `vector_map` from the copy. Never `SqlxStore::open` (migrates).

## Types

```
pub(super) enum OpenMode { ReadOnly, ReadOnlyOrFallback }
```

## `write_copy`

```
pub(super) async fn write_copy(source: &Path, out: &Path, open: OpenMode) -> Result<(), Box<dyn Error>>:
    // precondition: `out` is absolute and an empty 0600 file made by Created::file
    debug_assert!(out.is_absolute())
    out_text = out.to_str() or Err("snapshot path is not valid UTF-8")
    pool = match connect(source, read_only = true):
        Ok(p) -> p
        Err(_) if open == ReadOnlyOrFallback -> connect(source, read_only = false)
                                                  or Err("failed to open source database '<source>': <e>")
        Err(e) -> Err("failed to open source database '<source>' read-only: <e>")
    result = query("VACUUM INTO ?").bind(out_text).execute(&pool)
    pool.close().await                                  // also after a failure, before Created::undo runs
    result.map_err("VACUUM INTO '<out>' from '<source>' failed: <e>")
```

- `connect`: `SqliteConnectOptions::new().filename(path).read_only(..)`, pool of one connection. Never `create_if_missing`.
- `source` is made absolute by the caller. A linked `unimatrix.db` is passed as the link: SQLite resolves it and finds the `-wal` beside the target.
- The error names both files because a file that is no database can fail at the open or only at the statement (AC-28).
- No `info!` line is needed for the operator; an existing one may move along.

## `vector_mappings`

```
pub(super) async fn vector_mappings(db: &Path) -> Result<Vec<(u64, u64)>, sqlx::Error>:
    pool = connect(db, read_only = true)?
    rows = query_as::<_, (i64, i64)>("SELECT entry_id, hnsw_data_id FROM vector_map ORDER BY entry_id").fetch_all(&pool)
    pool.close().await
    rows? -> map (e as u64, d as u64)                   // like SqlxStore::iter_vector_mappings
```

The copy is in `delete` journal mode, so this leaves no `-wal` or `-shm`.

## Bridge

Both run in `crate::export::block_export_sync`, which returns only `()`. Results leave through a captured variable. `export.rs` is not changed.

## Error handling

`write_copy` errors are fatal: the caller undoes. `vector_mappings` errors are not: C6 empties `vector/` and warns (D-061).

## Key test scenarios

- **Permanent regression test** through sqlx with the bundled SQLite: pre-created 0600 file keeps inode and mode after `VACUUM INTO`; a watcher or `on_stage` sees `-journal` at most 0600; output is not in WAL mode; no `-wal`/`-shm` after `vector_mappings` (NFR-05).
- `out` that already has content: error, content unchanged.
- Rows still only in the WAL are in the copy; multi-row transactions of a concurrent writer are whole; the writer sees no error, and the test asserts that writes overlapped the copy (AC-02).
- `ReadOnly` with a source that cannot be opened read-only: error names it, no second open, source unchanged (AC-28). `ReadOnlyOrFallback`: fallback still works.
- Older schema version: copied, not migrated.
- Missing `vector_map` table: `Err`, turned into the warning by C6.
