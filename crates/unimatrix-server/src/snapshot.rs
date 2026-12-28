//! Database snapshot command (nan-007, D1).
//!
//! Produces a self-contained, full-fidelity SQLite copy of the active database via
//! `VACUUM INTO`. Unlike `export`, the snapshot includes *every* table — analytics
//! tables, query_log, co_access, shadow_evaluations — making it suitable as the
//! immutable input for the offline eval pipeline (D2–D4).
//!
//! # Safety invariants
//!
//! * The output path is resolved via [`std::fs::canonicalize`] and compared against
//!   the active DB path before any I/O. Symlinks that point back to the live database
//!   are rejected (AC-02, R-06, NFR-06).
//! * An output directory that belongs to a project is refused, because the index files are
//!   written next to the output file (GH #1183).
//! * The `vector/` directory next to the output file must be new. The snapshot creates it, also
//!   when there is no index to copy, so that no index is replaced and no later snapshot can add
//!   one to a database it does not belong to (GH #1190).
//! * Everything is checked before `VACUUM INTO`, so that a refused snapshot leaves nothing
//!   behind.
//! * `SqlxStore::open()` is never called here — doing so would trigger schema
//!   migrations against a potentially stale snapshot or produce spurious writes
//!   (R-02, C-02).
//! * The entire async portion runs inside [`crate::export::block_export_sync`], which
//!   creates a minimal current-thread tokio runtime. No outer runtime is assumed (C-09).
//!
//! # Content-sensitivity warning (NFR-07, C-12)
//!
//! The snapshot contains all database content including `agent_id`, `session_id`, and
//! full query history. Snapshots must not be committed to version control or shared
//! outside the development environment. No `--anonymize` flag is provided or planned.

use std::path::{Path, PathBuf};

use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;
use tracing::info;
use unimatrix_vector::saved_basename;

use crate::export::block_export_sync;
use crate::project;

const VECTOR_META_FILENAME: &str = "unimatrix-vector.meta";
const VECTOR_DIR: &str = "vector";
/// The database name in the data directory of every project.
const PROJECT_DB_NAME: &str = "unimatrix.db";

/// Produce a full-fidelity SQLite snapshot of the active database at `out`.
///
/// # WARNING
/// The snapshot contains all database content including `agent_id`, `session_id`, and
/// query history. **Do not commit snapshots to version control or share outside your
/// development environment.**
///
/// # Errors
///
/// Returns an error when:
/// - The active DB path cannot be resolved via `canonicalize` (DB not initialised).
/// - The parent directory of `out` does not exist.
/// - `out` (after canonicalization) resolves to the same path as the active DB.
/// - The directory of `out` belongs to a project. This includes a directory with an earlier
///   snapshot named `unimatrix.db`.
/// - Anything exists at `vector` next to `out`, also a link, or the `vector` of a project leads
///   to that path.
/// - The index metadata names a file that is not an index file, or an index file is not a
///   regular file.
/// - The sqlx pool cannot be opened (permissions, disk, etc.).
/// - `VACUUM INTO` fails (disk full, target path not writable, etc.).
pub fn run_snapshot(
    project_dir: Option<&Path>,
    out: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    run_snapshot_inner(project_dir, out, None)
}

/// Produce a snapshot with an explicit `base_dir` for test isolation.
///
/// Identical to [`run_snapshot`] but routes data storage to the given `base_dir`
/// instead of `~/.unimatrix/`. Use this in tests to avoid leaking directories
/// into the user's home directory.
pub fn run_snapshot_with_base(
    project_dir: Option<&Path>,
    out: &Path,
    base_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    run_snapshot_inner(project_dir, out, Some(base_dir))
}

fn run_snapshot_inner(
    project_dir: Option<&Path>,
    out: &Path,
    base_dir: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Resolve project paths.
    let paths = project::ensure_data_directory(project_dir, base_dir)?;

    // 2. Live-DB path guard (C-13, FR-04, NFR-06, ADR-001).
    let active_db = std::fs::canonicalize(&paths.db_path).map_err(|e| {
        format!(
            "cannot resolve active database path: {e}; abort\n  path: {}",
            paths.db_path.display()
        )
    })?;

    let out_resolved = canonicalize_or_parent(out)?;

    if active_db == out_resolved {
        return Err(format!(
            "snapshot --out path resolves to the active database\n  active: {}\n  out:    {}\n  refusing to overwrite the live database",
            active_db.display(),
            out_resolved.display()
        )
        .into());
    }

    // 3. Guard the directory of the index files, and check them, before anything is written.
    //    Not the parent of `out_resolved`: that is another directory if `out` is a link.
    let out_parent = match out.parent() {
        Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
        Some(parent) => parent,
        None => return Err("snapshot --out path has no parent directory".into()),
    };
    refuse_project_directory(out_parent, &paths)?;
    let vector_files = find_vector_files(&paths.vector_dir)?;

    // 4. Reserve the directory of the index files (a sibling of `out`, not nested inside it).
    let out_vector_dir = out_parent.join(VECTOR_DIR);
    create_vector_dir(&out_vector_dir)?;

    // 5. Bridge to async via block_export_sync (C-09, ADR-001).
    let source = paths.db_path.clone();
    let written = refuse_linked_project(&out_vector_dir, &paths)
        .and_then(|()| block_export_sync(async move { do_snapshot(source, out).await }));
    if let Err(e) = written {
        // Never recursively: only the empty directory from step 4 may go.
        return Err(match std::fs::remove_dir(&out_vector_dir) {
            Ok(()) => e,
            Err(remove) => format!(
                "{e}\n  cannot remove the new directory '{}': {remove}",
                out_vector_dir.display()
            )
            .into(),
        });
    }

    // 6. Copy the HNSW vector files (FR-new, GH-323).
    copy_vector_files(&paths.vector_dir, &vector_files, &out_vector_dir).map_err(|e| {
        format!(
            "{e}\n  the snapshot is incomplete; delete the output directory '{}' before you retry, \
             or only '{}' and '{}' if it holds other files",
            out_parent.display(),
            out.display(),
            out_vector_dir.display()
        )
    })?;

    // 7. Report success.
    eprintln!("snapshot written to {}", out.display());

    Ok(())
}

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
async fn do_snapshot(source: PathBuf, out: &Path) -> Result<(), Box<dyn std::error::Error>> {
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

/// Refuse an `--out` in the data directory of a project.
///
/// Its index would be next to the snapshot, and one from another project loads without an error
/// (ADR #6415, #6381).
fn refuse_project_directory(
    out_parent: &Path,
    paths: &project::ProjectPaths,
) -> Result<(), Box<dyn std::error::Error>> {
    let resolve = |path: &Path| {
        std::fs::canonicalize(path)
            .map_err(|e| format!("cannot resolve directory '{}': {e}", path.display()))
    };
    let target = resolve(out_parent)?;
    let db = target.join(PROJECT_DB_NAME);
    let active = [resolve(&paths.data_dir)?, resolve(&paths.vector_dir)?];
    let reason = if active.contains(&target) {
        format!("'{}' belongs to the active project", target.display())
    } else if exists(&db)? {
        format!("a project database exists at '{}'", db.display())
    } else {
        return Ok(());
    };
    Err(format!(
        "snapshot --out would write index files into a project directory: {reason}\n  \
         refusing to overwrite its vector index; choose another directory for --out"
    )
    .into())
}

/// Create `vector_dir`, and refuse if anything is there, also a dangling link.
///
/// The owner of an existing directory cannot be determined: nothing in it points back to a
/// project whose `vector` is a link (GH #1190).
fn create_vector_dir(vector_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(vector_dir).map_err(|e| {
        let path = vector_dir.display();
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!(
                "snapshot --out needs a directory without a 'vector' entry: '{path}' already exists\n  \
                 the index is written there and would replace the one of another snapshot or project\n  \
                 nothing was written; choose a new directory for --out"
            )
        } else {
            format!("failed to create output vector directory '{path}': {e}")
        }
        .into()
    })
}

/// Refuse if the `vector` of a project in the same base is a link to the new directory `created`.
///
/// This finds a link whose target was missing until now, which only resolves once the target
/// exists. A `vector` that is not a link is skipped: it can be `created` itself, if `--out` is in
/// a new directory under the base. Entries that cannot be resolved are skipped too: they must
/// not block a snapshot.
fn refuse_linked_project(
    created: &Path,
    paths: &project::ProjectPaths,
) -> Result<(), Box<dyn std::error::Error>> {
    let created = std::fs::canonicalize(created)
        .map_err(|e| format!("cannot resolve directory '{}': {e}", created.display()))?;
    let Some(Ok(projects)) = paths.data_dir.parent().map(std::fs::read_dir) else {
        return Ok(());
    };
    for project in projects.flatten() {
        let vector = project.path().join(VECTOR_DIR);
        if vector.is_symlink()
            && std::fs::canonicalize(&vector).is_ok_and(|resolved| resolved == created)
        {
            return Err(format!(
                "snapshot --out would write index files into a project directory: '{}' leads to '{}'\n  \
                 nothing was written; choose another directory for --out",
                vector.display(),
                created.display()
            )
            .into());
        }
    }
    Ok(())
}

/// Whether there is anything at `path`, also a dangling link. Only "not found" means no.
fn exists(path: &Path) -> Result<bool, Box<dyn std::error::Error>> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("cannot access '{}': {e}", path.display()).into()),
    }
}

/// The names of the index files in `src_vector_dir` that the snapshot needs, metadata last.
///
/// Empty when there is no metadata file: the live index is empty or has never been dumped.
/// Graph and data files are absent for an empty index. Anything that is not a regular file is
/// an error, because a link could lead to a file outside the directory (GH #1183).
fn find_vector_files(src_vector_dir: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let is_present = |name: &str| -> Result<bool, Box<dyn std::error::Error>> {
        let path = src_vector_dir.join(name);
        if !exists(&path)? {
            return Ok(false);
        }
        if !std::fs::symlink_metadata(&path)?.is_file() {
            return Err(format!("vector file '{}' is not a regular file", path.display()).into());
        }
        Ok(true)
    };

    if !is_present(VECTOR_META_FILENAME)? {
        return Ok(Vec::new());
    }
    let meta_src = src_vector_dir.join(VECTOR_META_FILENAME);
    let in_metadata = |e: &dyn std::fmt::Display| {
        format!(
            "failed to read vector metadata '{}': {e}",
            meta_src.display()
        )
    };
    let metadata = std::fs::read_to_string(&meta_src).map_err(|e| in_metadata(&e))?;
    let basename = saved_basename(&metadata).map_err(|e| in_metadata(&e))?;

    let mut names = Vec::new();
    for name in [
        format!("{basename}.hnsw.graph"),
        format!("{basename}.hnsw.data"),
    ] {
        if is_present(&name)? {
            names.push(name);
        }
    }
    names.push(VECTOR_META_FILENAME.to_string());
    Ok(names)
}

/// Copy the files `names` from `src_vector_dir` into `dst_vector_dir`.
fn copy_vector_files(
    src_vector_dir: &Path,
    names: &[String],
    dst_vector_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if names.is_empty() {
        return Ok(());
    }

    for name in names {
        let src = src_vector_dir.join(name);
        let dst = dst_vector_dir.join(name);
        // Never write to `dst` itself: `fs::copy` empties a file that is copied onto itself,
        // and it writes through links.
        let temp = dst_vector_dir.join(format!(".{name}.snapshot.tmp"));
        let copied = remove_if_exists(&temp)
            .and_then(|()| std::fs::copy(&src, &temp))
            .and_then(|_| std::fs::rename(&temp, &dst));
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&temp);
            return Err(format!(
                "failed to copy vector file '{}' to '{}': {e}",
                src.display(),
                dst.display()
            )
            .into());
        }
    }

    info!(
        src = %src_vector_dir.display(),
        dst = %dst_vector_dir.display(),
        "vector files copied into snapshot"
    );

    Ok(())
}

fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Resolve `path` to a canonical absolute path, tolerating a non-existent leaf.
///
/// When `path` does not yet exist (the expected case for a new snapshot output), the
/// parent directory is canonicalized and the filename is re-appended. This allows the
/// path guard to compare against the active DB path correctly even when the output file
/// has not been created yet.
///
/// Returns an error when the parent directory does not exist or `path` has no filename
/// component.
fn canonicalize_or_parent(path: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    match std::fs::canonicalize(path) {
        Ok(p) => Ok(p),
        Err(_) => {
            // Output file does not exist yet — canonicalize the parent instead.
            let parent = path
                .parent()
                .ok_or("snapshot --out has no parent directory")?;
            let canon_parent = std::fs::canonicalize(parent).map_err(|e| {
                format!(
                    "parent directory not found for --out '{}': {e}",
                    path.display()
                )
            })?;
            let file_name = path
                .file_name()
                .ok_or("snapshot --out path has no file name")?;
            Ok(canon_parent.join(file_name))
        }
    }
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
