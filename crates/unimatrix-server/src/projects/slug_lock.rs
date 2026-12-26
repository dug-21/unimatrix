//! The per-slug directory lock between a running server and a purge (#1121).
//!
//! A server reads `[[projects]]` once at boot and keeps each slug's store open
//! until it exits, so neither the config nor a PID says whether a slug is in use.
//! It therefore holds a shared `flock` on every `{base}/{slug}` directory it
//! serves, and purge needs that lock exclusively before it reads or changes
//! anything. The kernel drops the lock when the process ends, SIGKILL included.
//!
//! A lock belongs to an inode. After locking, both sides check that the path
//! still names the inode they locked, since a purge followed by a register can
//! replace the directory between the open and the lock.

use std::fs::File;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::{PROJECT_VECTOR_DIR, db_path, per_slug_data_dir, store_dirs};
use crate::error::ServerError;
use crate::http::ProjectSlug;

/// Outcome of the server's attempt to claim one slug directory.
#[derive(Debug)]
enum Claim {
    Held(File),
    /// The filesystem cannot lock: the slug is served without protection.
    Unsupported,
    Missing,
    /// A purge holds the directory, or it is being replaced.
    Busy,
}

fn names_same_inode(file: &File, dir: &Path) -> io::Result<bool> {
    let held = file.metadata()?;
    match std::fs::metadata(dir) {
        Ok(now) => Ok((held.dev(), held.ino()) == (now.dev(), now.ino())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

/// Take the shared lock on `dir`. `before_lock` runs between the open and the
/// lock so that tests can replace the directory there.
fn claim_shared(dir: &Path, before_lock: &dyn Fn()) -> io::Result<Claim> {
    for _ in 0..2 {
        let file = match File::open(dir) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Claim::Missing),
            other => other?,
        };
        before_lock();
        // Fully qualified: std has a method of the same name with another error type.
        match fs2::FileExt::try_lock_shared(&file) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(Claim::Busy),
            Err(e) => {
                tracing::warn!(
                    path = %dir.display(),
                    error = %e,
                    "cannot lock the project directory; serving it without protection \
                     against `project delete --purge`"
                );
                return Ok(Claim::Unsupported);
            }
        }
        if names_same_inode(&file, dir)? {
            return Ok(Claim::Held(file));
        }
    }
    Ok(Claim::Busy)
}

fn missing_store(slug: &ProjectSlug, db: &Path) -> String {
    format!(
        "project '{slug}' is in [[projects]] but has no store at {}. \
         First check that the data volume is mounted, or restore the project's directory \
         from a backup. Only if the data is gone for good, run `unimatrix project delete \
         {slug}` to drop it from the config, or `unimatrix project register {slug}` to \
         start an empty project, then restart. If the container does not stay up, use \
         `docker run --rm -v <volume>:/data <image> --project-dir /data project ...`",
        db.display()
    )
}

/// Lock every declared slug, correct its directory modes (#1113), and keep those whose store exists. The files hold
/// the locks. Fails when slugs are declared and none of them can be served.
fn prepare(
    base: &Path,
    declared: &[ProjectSlug],
) -> Result<(Vec<ProjectSlug>, Vec<File>), ServerError> {
    store_dirs::secure_at_boot(base);
    let mut served = Vec::new();
    let mut locks = Vec::new();
    let mut skipped = Vec::new();
    for slug in declared {
        let dir = per_slug_data_dir(base, slug);
        let db = db_path(&dir);
        let fatal = |e: io::Error| {
            ServerError::Config(format!(
                "cannot access the store of project '{slug}' at {}: {e}",
                dir.display()
            ))
        };
        let reason = match claim_shared(&dir, &|| {}).map_err(fatal)? {
            Claim::Missing => missing_store(slug, &db),
            Claim::Busy => format!(
                "project '{slug}' is locked by a running `project delete --purge` at {}. \
                 Restart the server when that command has finished",
                dir.display()
            ),
            claim @ (Claim::Held(_) | Claim::Unsupported) => {
                store_dirs::secure_at_boot(&dir);
                store_dirs::secure_at_boot(&dir.join(PROJECT_VECTOR_DIR));
                if db.try_exists().map_err(fatal)? {
                    served.push(slug.clone());
                    if let Claim::Held(file) = claim {
                        locks.push(file);
                    }
                    continue;
                }
                missing_store(slug, &db)
            }
        };
        tracing::error!(slug = %slug, "skipping a project; its requests get 404: {reason}");
        skipped.push(reason);
    }
    if served.is_empty() && !skipped.is_empty() {
        return Err(ServerError::Config(format!(
            "none of the declared [[projects]] can be served:\n{}",
            skipped.join("\n")
        )));
    }
    Ok((served, locks))
}

/// Claim the declared projects for this server and return those it can serve.
///
/// Must run before any slug store is opened. The locks are held until the
/// process exits: connection tasks and index rebuild threads can outlive every
/// local in `main`, and the shutdown dump still writes to the directories.
pub fn claim_for_process(
    base: &Path,
    declared: &[ProjectSlug],
) -> Result<Vec<ProjectSlug>, ServerError> {
    let (served, locks) = prepare(base, declared)?;
    std::mem::forget(locks);
    Ok(served)
}

/// Take the exclusive lock purge needs. `None` when there is no directory.
/// Any failure refuses the purge.
pub(super) fn lock_for_purge(dir: &Path, slug: &ProjectSlug) -> Result<Option<File>, ServerError> {
    lock_exclusive(dir, slug, &|| {})
}

fn lock_exclusive(
    dir: &Path,
    slug: &ProjectSlug,
    before_lock: &dyn Fn(),
) -> Result<Option<File>, ServerError> {
    let refuse = |why: String| {
        ServerError::Config(format!(
            "project delete: refusing to purge '{slug}': {why}\nnothing was changed"
        ))
    };
    let unlockable = |e: io::Error| {
        refuse(format!(
            "cannot lock {} to check that no server is using it: {e}. \
             To destroy the project by hand, run 'project delete {slug}', stop every server \
             that uses this directory, revoke the project's tokens with \
             'client-bundle {slug} --revoke <label>', and remove the directory",
            dir.display()
        ))
    };
    let file = match File::open(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        other => other.map_err(unlockable)?,
    };
    before_lock();
    match fs2::FileExt::try_lock_exclusive(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::WouldBlock => {
            return Err(refuse(format!(
                "a running Unimatrix server is serving it. Stop the server, then re-run \
                 'project delete {slug} --purge --confirm {slug}'; or run \
                 'project delete {slug}', restart the server, then re-run the purge."
            )));
        }
        Err(e) => return Err(unlockable(e)),
    }
    if names_same_inode(&file, dir).map_err(unlockable)? {
        Ok(Some(file))
    } else {
        Err(refuse(format!(
            "{} was replaced while the purge was starting. Run the purge again",
            dir.display()
        )))
    }
}

#[cfg(test)]
#[path = "slug_lock_tests.rs"]
mod tests;
