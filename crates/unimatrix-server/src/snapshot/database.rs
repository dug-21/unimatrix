//! The database copy of a snapshot.

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tracing::info;

/// Execute the `VACUUM INTO` operation against the source database.
///
/// Opens a minimal read-only pool against `source` (no migration triggered) and
/// issues `VACUUM INTO out_path`. The output file is created by SQLite — it must
/// not already exist or VACUUM INTO will fail.
///
/// # Note on read-only pool + VACUUM INTO
///
/// `VACUUM INTO` is issued against a read-only connection that opens the *source* DB.
/// The output path is written directly by the SQLite engine, not through the pool.
/// If SQLite rejects `VACUUM INTO` on a strictly read-only connection, the source pool
/// is opened without `read_only(true)` and the path guard (checked above) is the sole
/// write-protection boundary. Document: the path guard is the security layer; read_only
/// is defence-in-depth only (ADR-001 note).
pub(super) async fn do_snapshot(
    source: PathBuf,
    out: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    // Open source read-only (defence-in-depth). No migration — raw pool only (C-02).
    // If SQLite rejects VACUUM INTO on a strict read-only connection, fall back to
    // read-write. The path guard above is the actual security boundary; read_only is
    // defence-in-depth only (ADR-001 note).
    let pool = {
        let ro_opts = SqliteConnectOptions::new()
            .filename(&source)
            .read_only(true);
        match SqlitePool::connect_with(ro_opts).await {
            Ok(p) => p,
            Err(_) => {
                // Fallback: open without read_only and rely solely on the path guard.
                let rw_opts = SqliteConnectOptions::new().filename(&source);
                SqlitePool::connect_with(rw_opts).await.map_err(|e| {
                    format!("failed to open source database '{}': {e}", source.display())
                })?
            }
        }
    };

    // Execute VACUUM INTO (ADR-001).
    let out_str = out
        .to_str()
        .ok_or("snapshot --out path is not valid UTF-8")?;

    sqlx::query("VACUUM INTO ?")
        .bind(out_str)
        .execute(&pool)
        .await
        .map_err(|e| format!("VACUUM INTO '{}' failed: {e}", out.display()))?;

    pool.close().await;

    info!(out = %out.display(), "snapshot written");

    Ok(())
}
