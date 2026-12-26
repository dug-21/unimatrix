//! Permissions and owner of a slug's store directories (#1113, ADR-004).
//!
//! `register` may run with umask 0000 or as root (`docker exec -u 0`), while the
//! server that uses the store is neither.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use nix::libc::{O_NOFOLLOW, O_NONBLOCK};
use unimatrix_engine::state_dirs;

use super::{PROJECT_DB_NAME, PROJECT_VECTOR_DIR};
use crate::error::ServerError;
use crate::http::state_owner::{StateOwner, give};

fn failed(what: &str, path: &Path, e: &io::Error) -> ServerError {
    ServerError::Config(format!("failed to {what} {}: {e}", path.display()))
}

/// Create `{slug}/` and `{slug}/vector/` where missing, and remove group and
/// other write access from both.
pub(super) fn ensure(dir: &Path) -> Result<(), ServerError> {
    for dir in [dir, &dir.join(PROJECT_VECTOR_DIR)] {
        state_dirs::create(dir).map_err(|e| failed("create data dir", dir, &e))?;
        state_dirs::deny_others_write(dir)
            .map_err(|e| failed("remove other users' write access to", dir, &e))?;
    }
    Ok(())
}

/// Remove group and other write access from an existing directory at boot. Older
/// versions could leave it, and `register` stops early for a project that is
/// already registered. Never stops the boot.
pub(super) fn secure_at_boot(dir: &Path) {
    match state_dirs::deny_others_write(dir) {
        Ok(false) => {}
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Ok(true) => tracing::warn!(
            path = %dir.display(),
            "removed group and other write access from this directory; \
             other users could have replaced files in it until now"
        ),
        Err(e) => tracing::warn!(
            path = %dir.display(),
            error = %e,
            "other users can write to this directory and replace files in it, \
             and the server cannot change that"
        ),
    }
}

/// Hand the store to the server's user. The DB must be closed: SQLite loses its
/// file locks when the same process closes another handle to the file. The
/// directories go last, so that nobody else can swap an entry before that.
pub(super) fn give_store(dir: &Path, to: Option<StateOwner>) -> Result<(), ServerError> {
    if to.is_none() {
        return Ok(());
    }
    for suffix in ["", "-wal", "-shm"] {
        let path = dir.join(format!("{PROJECT_DB_NAME}{suffix}"));
        give_path(&path, to, false)?;
    }
    give_path(&dir.join(PROJECT_VECTOR_DIR), to, true)?;
    give_path(dir, to, true)
}

/// Change the owner of a directory or a plain file; a missing one is skipped. A
/// symlink or a second hard link could lead to a file outside the store.
fn give_path(path: &Path, to: Option<StateOwner>, is_dir: bool) -> Result<(), ServerError> {
    let hand_over = |file: File| {
        let meta = file.metadata()?;
        let expected = match is_dir {
            true => meta.is_dir(),
            false => meta.is_file() && meta.nlink() == 1,
        };
        if !expected {
            return Err(io::Error::other("it is a link or not the expected type"));
        }
        give(&file, to)
    };
    match OpenOptions::new()
        .read(true)
        .custom_flags(O_NOFOLLOW | O_NONBLOCK)
        .open(path)
    {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        other => other.and_then(hand_over),
    }
    .map_err(|e| failed("give to the server's user", path, &e))
}

#[cfg(test)]
#[path = "store_dirs_tests.rs"]
mod tests;
