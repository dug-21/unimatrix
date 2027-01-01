//! The database copy of a snapshot (vnc-051 C5, ADR-005).
//!
//! Opens databases with raw connect options only. `SqlxStore::open` would migrate them.

use std::error::Error;
use std::path::Path;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use tracing::info;
use unimatrix_engine::state_dirs::escape;

use super::guards::quote;

/// How the source database may be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OpenMode {
    /// Never open the source for writing (`--slug`).
    ReadOnly,
    /// Open it for writing if the read-only open fails (`--out`).
    ReadOnlyOrFallback,
}

/// Copy the database `source` to `out` with `VACUUM INTO`.
///
/// `out` must be absolute, because SQLite takes a relative `file:` name as a URI. The caller
/// creates it first as an empty file with mode 0600, and SQLite keeps that mode. Left to
/// itself, SQLite creates a 0644 file and writes through a dangling link. A file with content
/// is refused and stays as it is.
///
/// Both errors name the source: a file that is not a database can fail at either step. The text
/// of SQLite is escaped, because it can hold names from the schema of the source (D-131).
pub(super) async fn write_copy(
    source: &Path,
    out: &Path,
    open: OpenMode,
) -> Result<(), Box<dyn Error>> {
    debug_assert!(out.is_absolute());
    let out_text = out.to_str().ok_or("snapshot path is not valid UTF-8")?;

    let pool = match (connect(source, true).await, open) {
        (Ok(pool), _) => pool,
        (Err(_), OpenMode::ReadOnlyOrFallback) => connect(source, false).await.map_err(|e| {
            let (path, e) = (quote(source), escape(e.to_string().as_bytes()));
            format!("failed to open source database {path}: {e}")
        })?,
        (Err(e), OpenMode::ReadOnly) => {
            return Err(format!(
                "failed to open source database {} read-only: {}",
                quote(source),
                escape(e.to_string().as_bytes())
            )
            .into());
        }
    };

    let copied = sqlx::query("VACUUM INTO ?")
        .bind(out_text)
        .execute(&pool)
        .await;
    // Also after a failure: the caller then removes the files that SQLite had open.
    pool.close().await;
    copied.map_err(|e| {
        format!(
            "VACUUM INTO {} from {} failed: {}",
            quote(out),
            quote(source),
            escape(e.to_string().as_bytes())
        )
    })?;

    info!(out = %out.display(), "database copied into snapshot");
    Ok(())
}

/// The pairs `(entry_id, hnsw_data_id)` of `vector_map` in the copied database `db`.
///
/// The copy is not in WAL mode, so this leaves no files beside it.
pub(super) async fn vector_mappings(db: &Path) -> Result<Vec<(u64, u64)>, sqlx::Error> {
    let pool = connect(db, true).await?;
    let rows = sqlx::query_as::<_, (i64, i64)>(
        "SELECT entry_id, hnsw_data_id FROM vector_map ORDER BY entry_id",
    )
    .fetch_all(&pool)
    .await;
    pool.close().await;
    Ok(rows?
        .into_iter()
        .map(|(entry_id, data_id)| (entry_id as u64, data_id as u64))
        .collect())
}

async fn connect(db: &Path, read_only: bool) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(db)
        .read_only(read_only);
    SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
}

#[cfg(test)]
#[path = "database_tests.rs"]
mod tests;
