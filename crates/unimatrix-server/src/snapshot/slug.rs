//! `snapshot --slug`: a project's store to `$HOME/archive/<slug>/<UTC time>/` (vnc-051 C2).
//!
//! [`plan()`] only reads, and holds every check that can refuse. `--dry-run` stops after it
//! (ADR-006). [`execute`] builds the snapshot under a `.partial` name and publishes it with one
//! rename (ADR-005). Both run as the server's user, also when started as root (ADR-003).

use std::cell::RefCell;
use std::error::Error;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use super::database::OpenMode;
use super::files::{Created, rename_no_replace, sync_dir, sync_file};
use super::guards::{self, ArchivePaths, Guard, quote};
use super::index_copy::RetryPolicy;
use super::plan::{Plan, name_at, plan};
use super::refusals::examine_failed;
use super::{CopyJob, PROJECT_DB_NAME, VECTOR_DIR, copy_store, plan_output};
use crate::http::ProjectSlug;
use crate::http::state_owner::StateOwner;
use crate::projects::slug_store::SlugStorePaths;

/// How often to look for a free name before giving up.
const RESERVE_ROUNDS: usize = 100;

/// A point of the run at which tests can change the source or the target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// `.partial` exists and is empty.
    Reserved,
    IndexCopied,
    DatabaseWritten,
    /// Everything is synced. The last check follows.
    BeforeRename,
}

/// What a run takes from its surroundings, so that tests can replace it.
pub(super) struct Env<'a> {
    /// The store base, if it is not `$HOME/.unimatrix`.
    pub base_dir: Option<&'a Path>,
    pub stdout: RefCell<&'a mut dyn Write>,
    pub retry: RetryPolicy,
    pub on_stage: &'a dyn Fn(Stage),
    pub free_space: &'a dyn Fn(&Path) -> io::Result<u64>,
    pub sync_dir: &'a dyn Fn(&Path) -> io::Result<()>,
}

impl<'a> Env<'a> {
    pub(super) fn for_process(stdout: &'a mut dyn Write) -> Self {
        Env {
            base_dir: None,
            stdout: RefCell::new(stdout),
            retry: RetryPolicy::default(),
            on_stage: &|_| (),
            free_space: &|dir| fs2::available_space(dir),
            sync_dir: &sync_dir,
        }
    }
}

/// Take a snapshot of the store of `slug`, and print its path on stdout. With `dry_run`, print
/// the plan instead and write nothing.
///
/// # Errors
///
/// Any refusal or failure. The text says what became of the files of this run.
pub(super) fn run_slug(
    project_dir: Option<&Path>,
    slug: &str,
    dry_run: bool,
    env: &Env,
) -> Result<(), Box<dyn Error>> {
    let plan = plan(project_dir, slug, env, SystemTime::now()).map_err(nothing_written)?;
    if dry_run {
        plan_output::print(&plan, &mut **env.stdout.borrow_mut())
            .map_err(|e| nothing_written(format!("cannot print the plan: {e}")))?;
        return refuse_if(&plan.guards).map_err(nothing_written);
    }
    let finished = execute(plan, env)?;

    let mut line = finished.as_os_str().as_bytes().to_vec();
    line.push(b'\n');
    let mut stdout = env.stdout.borrow_mut();
    stdout
        .write_all(&line)
        .and_then(|()| stdout.flush())
        .map_err(|e| {
            format!(
                "the snapshot {} is complete, but its path could not be printed: {e}",
                quote(&finished)
            )
            .into()
        })
}

fn nothing_written(e: impl Into<Box<dyn Error>>) -> Box<dyn Error> {
    guards::nothing_written(&e.into().to_string()).into()
}

/// The first refusal, as an error.
fn refuse_if(guards: &[Guard]) -> Result<(), Box<dyn Error>> {
    match guards.iter().find_map(|guard| guard.refusal.as_deref()) {
        Some(refusal) => Err(refusal.into()),
        None => Ok(()),
    }
}

/// Build and publish the snapshot. Returns its path.
fn execute(plan: Plan, env: &Env) -> Result<PathBuf, Box<dyn Error>> {
    refuse_if(&plan.guards).map_err(nothing_written)?;
    let (store, planned) = plan
        .resolved
        .ok_or_else(|| nothing_written("the store was not resolved"))?;
    let owner = StateOwner::of_path(&store.db_path)
        .map_err(|e| nothing_written(examine_failed(&store.db_path, &e)))?;
    let real_base = real_base(&store.base).map_err(nothing_written)?;
    let mut archive = planned
        .finished
        .file_name()
        .and_then(|name| ArchivePaths::new(&real_base, &store.slug, name.to_str()?))
        .ok_or_else(|| nothing_written("the store base has no parent directory"))?;

    let mut created = Created::new();
    if let Err(cause) = reserve(&real_base, &store.slug, &mut archive, &mut created) {
        return Err(created.undo(cause));
    }
    if let Err(cause) = build(&store, &archive, owner, env, &mut created) {
        let error = created.undo(cause).to_string();
        return Err(guards::after_cleanup(&error, &archive.partial).into());
    }

    // Published: from here on the snapshot stays. It is printed as HOME is written.
    let finished = match archive.finished.file_name() {
        Some(name) => planned.slug_dir.join(name),
        None => archive.finished,
    };
    (env.sync_dir)(&archive.slug_dir).map_err(|e| {
        format!(
            "the snapshot {} was written, but syncing {} failed: {e}; it may not survive a \
             crash of the host",
            quote(&finished),
            quote(&planned.slug_dir)
        )
    })?;
    Ok(finished)
}

/// `base` with the links in `HOME` resolved. Every path that is created is recorded in this form,
/// because [`Created::undo`] compares paths as text. The archive itself is no link.
fn real_base(base: &Path) -> Result<PathBuf, String> {
    let (Some(home), Some(name)) = (base.parent(), base.file_name()) else {
        return Err("the store base has no parent directory".to_string());
    };
    let home = std::fs::canonicalize(home).map_err(|e| examine_failed(home, &e))?;
    Ok(home.join(name))
}

/// Create `.partial` for a name that no other run has, and the levels above it if needed. If the
/// name in `archive` is taken, `archive` gets a new one.
///
/// The holder of `<name>.partial` is the only run that may create `<name>`.
fn reserve(
    real_base: &Path,
    slug: &ProjectSlug,
    archive: &mut ArchivePaths,
    created: &mut Created,
) -> Result<(), Box<dyn Error>> {
    let cannot_create = |path: &Path, e| format!("cannot create {}: {e}", quote(path));
    let gone = |e: &io::Error| e.kind() == io::ErrorKind::NotFound;
    for _ in 0..RESERVE_ROUNDS {
        created
            .shared_dir(&archive.archive)
            .map_err(|e| cannot_create(&archive.archive, e))?;
        match created.shared_dir(&archive.slug_dir) {
            // A parallel run that failed has removed the parent.
            Err(e) if gone(&e) => continue,
            other => other.map_err(|e| cannot_create(&archive.slug_dir, e))?,
        }
        match created.dir(&archive.partial) {
            Err(e) if gone(&e) => continue,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(cannot_create(&archive.partial, e).into()),
            Ok(()) => match std::fs::symlink_metadata(&archive.finished) {
                Err(e) if gone(&e) => return Ok(()),
                Err(e) => return Err(examine_failed(&archive.finished, &e).into()),
                Ok(_) => created
                    .remove(&archive.partial)
                    .map_err(|e| format!("cannot remove {}: {e}", quote(&archive.partial)))?,
            },
        }
        *archive = next_name(real_base, slug, archive)?;
    }
    Err(format!(
        "cannot find a free name for the snapshot in {}",
        quote(&archive.slug_dir)
    )
    .into())
}

/// The same archive, with the name of a later moment.
fn next_name(
    real_base: &Path,
    slug: &ProjectSlug,
    taken: &ArchivePaths,
) -> Result<ArchivePaths, &'static str> {
    loop {
        std::thread::sleep(Duration::from_millis(1));
        let next = ArchivePaths::new(real_base, slug, &name_at(SystemTime::now()))
            .ok_or("the store base has no parent directory")?;
        if next != *taken {
            return Ok(next);
        }
    }
}

/// Fill `.partial`, sync it and rename it. After an error the caller cleans up.
fn build(
    store: &SlugStorePaths,
    archive: &ArchivePaths,
    owner: StateOwner,
    env: &Env,
    created: &mut Created,
) -> Result<(), Box<dyn Error>> {
    let check = || refuse_if(&guards::check(archive, &store.base, owner, false));
    let sync =
        |dir: &Path| (env.sync_dir)(dir).map_err(|e| format!("cannot sync {}: {e}", quote(dir)));
    (env.on_stage)(Stage::Reserved);
    check()?;

    let partial = &archive.partial;
    let (db_out, vector_out) = (partial.join(PROJECT_DB_NAME), partial.join(VECTOR_DIR));
    created
        .dir(&vector_out)
        .map_err(|e| format!("cannot create {}: {e}", quote(&vector_out)))?;
    let job = CopyJob {
        source_db: &store.db_path,
        source_vector: &store.vector_dir,
        db_out: &db_out,
        vector_out: &vector_out,
        open: OpenMode::ReadOnly,
        retry: &env.retry,
        on_stage: env.on_stage,
    };
    copy_store(&job, created)?.warn(&mut io::stderr());

    let mut files = vec![db_out];
    for entry in std::fs::read_dir(&vector_out).map_err(|e| examine_failed(&vector_out, &e))? {
        files.push(entry.map_err(|e| examine_failed(&vector_out, &e))?.path());
    }
    for file in &files {
        sync_file(file).map_err(|e| format!("cannot sync {}: {e}", quote(file)))?;
    }
    sync(&vector_out)?;
    sync(partial)?;
    // Also if they existed: a parallel run may have made them and not synced them yet.
    sync(&archive.archive)?;
    if let Some(home) = archive.archive.parent() {
        sync(home)?;
    }

    (env.on_stage)(Stage::BeforeRename);
    check()?;
    rename_no_replace(partial, &archive.finished).map_err(|e| {
        let (from, to) = (quote(partial), quote(&archive.finished));
        format!("cannot rename {from} to {to}: {e}").into()
    })
}

#[cfg(test)]
#[path = "slug_tests.rs"]
mod tests;
