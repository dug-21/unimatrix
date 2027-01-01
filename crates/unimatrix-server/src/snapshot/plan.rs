//! The first phase of `snapshot --slug`: what a run would do, and every check that can refuse it
//! (vnc-051 C2, ADR-006). `--out` uses the free-space functions too. Nothing here writes or opens the database.

use std::error::Error;
use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use nix::unistd::geteuid;
use unimatrix_engine::state_dirs::missing_link_target;

use super::guards::{self, ArchivePaths, Guard, Unreadable, quote, resolve_missing_ok};
use super::index_copy::find_files;
use super::refusals::examine_failed;
use super::resolve::is_missing;
use super::slug::Env;
use crate::client_bundle::rfc3339;
use crate::http::state_owner::{CallerRefusal, StateOwner, check_caller};
use crate::project;
use crate::projects::slug_store::{SlugStoreError, SlugStorePaths, find_slug_store};

pub(super) const SLUG_AND_STORE: &str = "slug and store";
pub(super) const CALLER: &str = "caller is the server's user";
pub(super) const VECTOR_DIRECTORY: &str = "vector directory";
pub(super) const INDEX_FILES: &str = "index files are regular files";
pub(super) const FREE_SPACE: &str = "free space";

/// What a run would do, and the result of every check. A check that is not in `guards` could not
/// be determined.
#[derive(Debug)]
pub(super) struct Plan {
    /// `None` if the slug was refused, or its store is missing or cannot be examined.
    pub resolved: Option<(SlugStorePaths, ArchivePaths)>,
    pub index_files: Vec<String>,
    pub guards: Vec<Guard>,
}

impl Plan {
    fn unresolved(guards: Vec<Guard>) -> Self {
        Plan {
            resolved: None,
            index_files: Vec::new(),
            guards,
        }
    }
}

fn ok(name: &'static str) -> Guard {
    Guard {
        name,
        refusal: None,
    }
}

fn refused(name: &'static str, refusal: String) -> Guard {
    Guard {
        name,
        refusal: Some(refusal),
    }
}

/// Resolve everything and run every check. Writes nothing and does not open the database, but
/// root continues as the server's user.
///
/// `Err` is only for failures that are no check, such as a `--project-dir` that does not exist.
pub(super) fn plan(
    project_dir: Option<&Path>,
    slug: &str,
    env: &Env,
    now: SystemTime,
) -> Result<Plan, Box<dyn Error>> {
    let mut paths =
        project::resolve_paths(project_dir, env.base_dir).map_err(|e| match project_dir {
            Some(dir) => format!("cannot use --project-dir {}: {e}", quote(dir)),
            None => e.to_string(),
        })?;
    // HOME can be relative.
    paths.data_dir = std::path::absolute(&paths.data_dir)?;

    let (store, owner, caller) = loop {
        let euid = geteuid().as_raw();
        let store = match find_slug_store(&paths, slug) {
            Ok(store) => store,
            Err(SlugStoreError::Refused(e)) => {
                let guards = vec![refused(SLUG_AND_STORE, e.to_string())];
                return Ok(Plan::unresolved(guards));
            }
            Err(SlugStoreError::CannotExamine { store, error }) => {
                return Ok(Plan::unresolved(unexaminable(&store, &error, euid)));
            }
        };
        match caller(&store, euid) {
            // Root has become the server's user, who may not be able to look at the store.
            Ok((owner, None)) if owner.uid() != euid => {}
            Ok((owner, refusal)) => break (store, owner, refusal),
            Err(error) => return Ok(Plan::unresolved(unexaminable(&store, &error, euid))),
        }
    };
    // The result of the check, not a comparison of user IDs (D-090).
    let caller_refused = caller.is_some();
    let mut guards = vec![
        ok(SLUG_AND_STORE),
        Guard {
            name: CALLER,
            refusal: caller,
        },
    ];

    let mut index_files = Vec::new();
    if let Some(refusal) = vector_dir_refusal(&store, owner) {
        guards.push(refused(VECTOR_DIRECTORY, refusal));
    } else {
        guards.push(ok(VECTOR_DIRECTORY));
        match find_files(&store.vector_dir) {
            Ok(names) => {
                index_files = names;
                guards.push(ok(INDEX_FILES));
            }
            Err(refusal) => guards.push(refused(INDEX_FILES, refusal)),
        }
    }

    let archive = ArchivePaths::new(&store.base, &store.slug, &name_at(now))
        .ok_or("the store base has no parent directory")?;
    guards.extend(guards::check(&archive, &store.base, owner, caller_refused));
    guards.extend(free_space_guard(&store, &archive, &index_files, env));
    Ok(Plan {
        resolved: Some((store, archive)),
        index_files,
        guards,
    })
}

/// The server's user, and why the caller may not continue as that user. Root has switched if
/// there is no reason.
fn caller(store: &SlugStorePaths, euid: u32) -> io::Result<(StateOwner, Option<String>)> {
    let database = StateOwner::of_path(&store.db_path)?;
    let base = StateOwner::of_path(&store.base)?;
    let refusal = match check_caller(database, base, euid) {
        Ok(owner) => switch(owner).err(),
        Err(refusal) => Some(caller_text(refusal, euid, store)),
    };
    Ok((database, refusal))
}

/// Continue as `owner`. The caller of [`plan`] adds what was written to every refusal.
fn switch(owner: StateOwner) -> Result<(), String> {
    owner.assume().map_err(|e| {
        let text = e.to_string();
        let reason = text.strip_suffix("; nothing was written");
        reason.unwrap_or(&text).to_string()
    })
}

fn caller_text(refusal: CallerRefusal, euid: u32, store: &SlugStorePaths) -> String {
    match refusal {
        CallerRefusal::NotServerUser { required } => guards::not_server_user(required, euid),
        CallerRefusal::OwnersDiffer { database, base } => {
            guards::owners_differ(database, base, store)
        }
    }
}

/// The checks if the look at the database failed with `error`. The owner of the store base then
/// stands in for the owner of the database (D-065); without that owner there is no caller check
/// and no switch (D-070).
fn unexaminable(store: &SlugStorePaths, error: &io::Error, euid: u32) -> Vec<Guard> {
    let base = match StateOwner::of_path(&store.base) {
        Ok(base) => base,
        Err(e) => return vec![refused(SLUG_AND_STORE, examine_failed(&store.base, &e))],
    };
    let owner = match check_caller(base, base, euid) {
        Ok(owner) => owner,
        Err(refusal) => return vec![refused(CALLER, caller_text(refusal, euid, store))],
    };
    if let Err(refusal) = switch(owner) {
        return vec![refused(CALLER, refusal)];
    }
    // Look again as the server's user, for the directory at fault.
    let reason = match resolve_missing_ok(&store.db_path) {
        Err(u) => guards::cannot_examine(&u, &store.base, owner),
        Ok(_) => examine_failed(&store.db_path, error),
    };
    vec![refused(SLUG_AND_STORE, reason), ok(CALLER)]
}

/// A missing `vector` is no index, and a file in its place is damage, which the copy finds.
fn vector_dir_refusal(store: &SlugStorePaths, owner: StateOwner) -> Option<String> {
    let vector = &store.vector_dir;
    if let Some(e) = missing_link_target(vector) {
        return Some(e.to_string());
    }
    let error = match std::fs::read_dir(vector) {
        Err(e) if !is_missing(&e) => e,
        _ => return None,
    };
    if error.kind() != io::ErrorKind::PermissionDenied {
        return Some(examine_failed(vector, &error));
    }
    let at_fault = resolve_missing_ok(vector).map(|real| Unreadable {
        dir: real.unwrap_or_else(|| vector.clone()),
        error,
    });
    let (Ok(u) | Err(u)) = at_fault;
    Some(guards::cannot_examine(&u, &store.base, owner))
}

/// `None` if the archive cannot be used anyway, so that it has no filesystem to look at.
fn free_space_guard(
    store: &SlugStorePaths,
    archive: &ArchivePaths,
    index_files: &[String],
    env: &Env,
) -> Option<Guard> {
    let dir = nearest_existing(archive)?;
    let needed = bytes_needed(&store.db_path, &store.vector_dir, index_files);
    Some(Guard {
        name: FREE_SPACE,
        refusal: space_refusal(dir, needed, env.free_space),
    })
}

/// Why `dir` cannot take a copy of `needed` bytes (D-038, D-061, D-110). `None` if it can, also if
/// the space is exactly enough. The caller adds what was written.
pub(super) fn space_refusal(
    dir: &Path,
    needed: io::Result<u64>,
    free_space: &dyn Fn(&Path) -> io::Result<u64>,
) -> Option<String> {
    let needed = match needed {
        Ok(needed) => needed,
        Err(e) => return Some(format!("cannot determine the space needed: {e}")),
    };
    match free_space(dir) {
        Ok(free) if free >= needed => None,
        Ok(free) => Some(format!(
            "not enough free space in {}: {needed} bytes needed, {free} bytes available",
            quote(dir)
        )),
        Err(e) => Some(format!(
            "cannot determine the free space of {}: {e}",
            quote(dir)
        )),
    }
}

/// The last directory that exists among `HOME`, `archive` and `archive/<slug>`. `None` if one of
/// the other two is no directory or cannot be looked at.
fn nearest_existing(archive: &ArchivePaths) -> Option<&Path> {
    let mut nearest = archive.archive.parent()?;
    for dir in [&archive.archive, &archive.slug_dir] {
        match std::fs::symlink_metadata(dir) {
            Ok(meta) if meta.is_dir() => nearest = dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => break,
            _ => return None,
        }
    }
    Some(nearest)
}

/// One full copy: the database `db`, its `-wal` and the index files in `vector_dir`. A file that is missing counts as 0.
pub(super) fn bytes_needed(
    db: &Path,
    vector_dir: &Path,
    index_files: &[String],
) -> io::Result<u64> {
    let size = |path: &Path| match std::fs::metadata(path) {
        Ok(meta) => Ok(meta.len()),
        Err(e) if is_missing(&e) => Ok(0),
        Err(e) => Err(e),
    };
    // The `-wal` of a linked database is beside the target.
    let db = std::fs::canonicalize(db)?;
    let mut wal = OsString::from(&db);
    wal.push("-wal");
    let mut total = size(&db)?.saturating_add(size(Path::new(&wal))?);
    for name in index_files {
        total = total.saturating_add(size(&vector_dir.join(name))?);
    }
    Ok(total)
}

/// The directory name for a snapshot at `now`: UTC, sorts as text, and valid on every platform.
pub(super) fn name_at(now: SystemTime) -> String {
    let time = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = rfc3339(time.as_secs()).replace(['-', ':', 'Z'], "");
    format!("{seconds}.{:03}Z", time.subsec_millis())
}
