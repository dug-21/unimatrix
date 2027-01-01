//! Database snapshot command (nan-007, D1).
//!
//! Produces a self-contained, full-fidelity SQLite copy of a database via `VACUUM INTO`. Unlike `export`, the snapshot includes *every* table — analytics
//! tables, query_log, co_access, shadow_evaluations — making it suitable as the
//! immutable input for the offline eval pipeline (D2–D4).
//!
//! There are two modes. `--slug` copies one project's store to the archive beside the store base
//! ([`slug`], vnc-051 ADR-001 to ADR-006). `--out` copies the store of the project directory to a
//! path that the user chooses; it is in this file. Both use [`copy_store`].
//!
//! # Safety invariants of `--out`
//!
//! * The output path is resolved via [`std::fs::canonicalize`] and compared against
//!   the active DB path before any I/O. Symlinks that point back to the live database
//!   are rejected (AC-02, R-06, NFR-06).
//! * An output directory that belongs to a project is refused, because the index files are
//!   written next to the output file (GH #1183).
//! * Nothing may exist at the output path, also no link (vnc-051 D-019). The `vector/` directory
//!   next to it must be new too. The snapshot creates it, also when there is no index to copy, so
//!   that no index is replaced and no later snapshot can add one to a database it does not belong
//!   to (GH #1190).
//! * The directory must have free space for one full copy (vnc-051 D-110).
//! * Everything is checked before the first file is written. After a failure the command removes
//!   what it created, and only that.
//! * The command creates every file itself, with mode 0600, and SQLite fills the database file
//!   (vnc-051 ADR-005). The index is copied first and checked against the database copy
//!   (vnc-051 ADR-004). The rules for `--out` are in ADR #6529.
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

use crate::export::block_export_sync;
use crate::project;

mod database;
mod files;
mod guards;
mod index_copy;
mod index_source;
mod plan;
mod plan_output;
mod refusals;
mod resolve;
mod slug;

use database::{OpenMode, vector_mappings, write_copy};
use files::Created;
use guards::quote;
use index_copy::{IndexCopy, IndexOutcome, RetryPolicy, find_files};
use slug::{Env, Stage, run_slug};

const VECTOR_META_FILENAME: &str = "unimatrix-vector.meta";
const VECTOR_DIR: &str = "vector";
/// The database name in the data directory of every project.
const PROJECT_DB_NAME: &str = "unimatrix.db";

/// Take a full-fidelity snapshot of the active database using VACUUM INTO.
///
/// The snapshot is a self-contained SQLite file containing ALL tables, with the saved vector
/// index in `vector/` next to it. It is the input to `unimatrix eval scenarios` and
/// `unimatrix eval run`.
///
/// With --slug, the snapshot is a new directory `$HOME/archive/<slug>/<UTC time>/` (in the
/// container `/data/archive/<slug>/<UTC time>/`) with `unimatrix.db` and `vector/`. Its path is
/// printed on stdout. The location is fixed: --slug cannot be combined with --out, and
/// --project-dir selects neither the store nor the archive, but it must exist. Snapshots are
/// never deleted automatically.
///
/// WARNING: The snapshot contains all database content including agent_id,
/// session_id, and query history. Do not commit snapshots to version control
/// or share outside your development environment. (NFR-07)
///
/// The snapshot can be taken while the daemon is running. WAL-mode SQLite
/// guarantees isolation: VACUUM INTO reads a consistent point-in-time snapshot.
#[derive(Debug, clap::Args)]
// Not `#[group]`: the derived group also contains `dry_run`.
#[command(group(clap::ArgGroup::new("target").required(true).multiple(false).args(["out", "slug"])))]
pub struct SnapshotArgs {
    /// Output SQLite file, for the project of --project-dir. Nothing may exist at this path, and
    /// its directory must have no `unimatrix.db` or `vector` entry and must have free space for
    /// a full copy (database, WAL and index). Conflicts with --slug.
    #[arg(long)]
    pub out: Option<PathBuf>,

    /// Snapshot the store `$HOME/.unimatrix/<slug>` of this project. Conflicts with --out.
    #[arg(long)]
    pub slug: Option<String>,

    /// Show the plan and the result of every check, and write nothing. Needs --slug. Exits
    /// non-zero if a real run would be refused.
    // clap does not apply `requires` if --out is given, because --out excludes --slug.
    #[arg(long, requires = "slug", conflicts_with = "out")]
    pub dry_run: bool,
}

/// An error of `--slug`. `main` prints the `Debug` form, which would escape the line breaks and
/// quotes in the repair commands.
struct Failure(String);

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::fmt::Debug for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Failure {}

/// Run `unimatrix snapshot`.
///
/// # Errors
///
/// See [`run_snapshot`]. With `--slug`, any refusal or failure; the text says what was written.
/// Also if `args` does not select exactly one mode.
pub fn run(
    project_dir: Option<&Path>,
    args: &SnapshotArgs,
) -> Result<(), Box<dyn std::error::Error>> {
    match (&args.out, &args.slug, args.dry_run) {
        (Some(out), None, false) => run_snapshot(project_dir, out),
        (None, Some(slug), dry_run) => {
            let mut stdout = std::io::stdout();
            run_slug(project_dir, slug, dry_run, &Env::for_process(&mut stdout))
                .map_err(|e| Failure(e.to_string()).into())
        }
        _ => Err("use either --slug <slug> or --out <path>; --dry-run needs --slug".into()),
    }
}

/// What [`copy_store`] copies, and where to.
struct CopyJob<'a> {
    source_db: &'a Path,
    source_vector: &'a Path,
    /// Absolute and resolved. Nothing exists there.
    db_out: &'a Path,
    /// An empty directory that this run created.
    vector_out: &'a Path,
    open: OpenMode,
    retry: &'a RetryPolicy,
    on_stage: &'a dyn Fn(Stage),
}

/// Copy the index and then the database, and compare the two (vnc-051 ADR-004).
///
/// After an error the caller removes what is in `created`.
fn copy_store(
    job: &CopyJob<'_>,
    created: &mut Created,
) -> Result<IndexOutcome, Box<dyn std::error::Error>> {
    let db_out = job.db_out;
    let mut index = IndexCopy::new(job.source_vector, job.vector_out, job.retry);
    index.copy(created)?;
    (job.on_stage)(Stage::IndexCopied);

    created
        .sidecars_of(db_out)
        .map_err(|e| format!("cannot look beside {}: {e}", quote(db_out)))?;
    // The handle is closed at once: SQLite opens the file itself.
    drop(
        created
            .file(db_out)
            .map_err(|e| format!("cannot create {}: {e}", quote(db_out)))?,
    );
    block_export_sync(write_copy(job.source_db, db_out, job.open))?;
    (job.on_stage)(Stage::DatabaseWritten);

    let mut mappings = None;
    if index.has_copy() {
        block_export_sync(async {
            mappings = Some(vector_mappings(db_out).await);
            Ok(())
        })?;
    }
    index.compare(mappings, created)
}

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
/// - Anything exists at `out`, also an empty file or a link.
/// - Anything exists at `vector` next to `out`, also a link, or the `vector` of a project leads
///   to that path.
/// - The index metadata names a file that is not an index file, or an index file is not a
///   regular file.
/// - The filesystem of `out` has less free space than one full copy takes, or that cannot be
///   determined.
/// - The sqlx pool cannot be opened (permissions, disk, etc.).
/// - `VACUUM INTO` or a write of the index copy fails (disk full, target path not writable, etc.).
///
/// A damaged or missing index is no error: `vector/` stays empty, with a warning on stderr.
pub fn run_snapshot(
    project_dir: Option<&Path>,
    out: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    run_snapshot_inner(project_dir, out, None, &|dir| fs2::available_space(dir))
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
    run_snapshot_inner(project_dir, out, Some(base_dir), &|dir| {
        fs2::available_space(dir)
    })
}

fn run_snapshot_inner(
    project_dir: Option<&Path>,
    out: &Path,
    base_dir: Option<&Path>,
    free_space: &dyn Fn(&Path) -> std::io::Result<u64>,
) -> Result<(), Box<dyn std::error::Error>> {
    // 1. Resolve project paths. This can create the index directory of the project.
    let had_vector_dir =
        project::resolve_paths(project_dir, base_dir).is_ok_and(|paths| paths.vector_dir.exists());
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
    // For the refusals (D-103, D-104). The database exists, so its directory did too: only
    // `vector` can be new.
    let written = if had_vector_dir {
        "nothing was written".to_string()
    } else {
        format!(
            "only the missing directory '{}' was created",
            paths.vector_dir.display()
        )
    };
    if exists(out)? {
        return Err(format!(
            "snapshot --out: '{}' already exists\n  {written}; choose a new path for --out",
            out.display()
        )
        .into());
    }
    let mut index_files = find_files(&paths.vector_dir)?;

    // 4. Absolute paths: SQLite takes a relative `file:` name as a URI.
    let out_dir = std::fs::canonicalize(out_parent)
        .map_err(|e| format!("cannot resolve directory '{}': {e}", out_parent.display()))?;
    let db_out = out_dir.join(
        out.file_name()
            .ok_or("snapshot --out path has no file name")?,
    );
    let vector_out = out_dir.join(VECTOR_DIR);

    // 5. Free space (D-110). A file that cannot be looked at is damage, which the copy finds; it
    //    takes no space (D-113).
    index_files.retain(|name| {
        let looked = std::fs::symlink_metadata(paths.vector_dir.join(name));
        !looked.is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied)
    });
    let needed = plan::bytes_needed(&paths.db_path, &paths.vector_dir, &index_files);
    if let Some(refusal) = plan::space_refusal(&out_dir, needed, free_space) {
        return Err(format!("snapshot --out: {refusal}\n  {written}").into());
    }

    // 6. Reserve the directory of the index files (a sibling of `out`, not nested inside it),
    //    and copy.
    let mut created = Created::new();
    let result = create_vector_dir(&vector_out, &written, &mut created)
        .and_then(|()| refuse_linked_project(&vector_out, &paths))
        .and_then(|()| {
            let job = CopyJob {
                source_db: &paths.db_path,
                source_vector: &paths.vector_dir,
                db_out: &db_out,
                vector_out: &vector_out,
                open: OpenMode::ReadOnlyOrFallback,
                retry: &RetryPolicy::default(),
                on_stage: &|_| (),
            };
            copy_store(&job, &mut created)
        });
    match result {
        Ok(outcome) => outcome.warn(&mut std::io::stderr()),
        Err(e) => return Err(created.undo(e)),
    }

    // 7. Report success.
    eprintln!("snapshot written to {}", out.display());

    Ok(())
}

/// Refuse an `--out` in the data directory of a project.
///
/// Its index would be next to the snapshot, and one from another project loads without an error
/// (ADR #6529, #6381).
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
///
/// `written` says what this run has written so far.
fn create_vector_dir(
    vector_dir: &Path,
    written: &str,
    created: &mut Created,
) -> Result<(), Box<dyn std::error::Error>> {
    created.dir(vector_dir).map_err(|e| {
        let path = vector_dir.display();
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            format!(
                "snapshot --out needs a directory without a 'vector' entry: '{path}' already exists\n  \
                 the index is written there and would replace the one of another snapshot or project\n  \
                 {written}; choose a new directory for --out"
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
                 nothing was copied; choose another directory for --out",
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
            let parent = match path.parent() {
                Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
                Some(parent) => parent,
                None => return Err("snapshot --out has no parent directory".into()),
            };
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
mod out_space_tests;
#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
