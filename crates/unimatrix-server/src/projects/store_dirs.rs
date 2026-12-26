//! Permissions and owner of a slug's store directories (#1113, ADR-004).
//!
//! `register` may run with umask 0000 or as root (`docker exec -u 0`), while the
//! server that uses the store is neither.

use std::fs::{File, OpenOptions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use nix::libc::{O_NOFOLLOW, O_NONBLOCK};
use unimatrix_engine::state_dirs::{self, OthersWrite};

use super::{PROJECT_CONFIG_NAME, PROJECT_DB_NAME, PROJECT_VECTOR_DIR};
use crate::error::ServerError;
use crate::http::state_owner::{StateOwner, give};

fn failed(what: &str, path: &Path, e: &io::Error) -> ServerError {
    ServerError::Config(format!("failed to {what} {}: {e}", path.display()))
}

/// Create `{slug}/` and `{slug}/vector/` where missing, and remove group and
/// other write access from both and from the files in them.
pub(super) fn ensure(dir: &Path) -> Result<(), ServerError> {
    let report = |message: String| eprintln!("WARNING: {message}");
    for dir in [dir, &dir.join(PROJECT_VECTOR_DIR)] {
        state_dirs::create(dir).map_err(|e| failed("create data dir", dir, &e))?;
        deny_others(dir, false, &report)
            .map_err(|e| failed("remove other users' write access to", dir, &e))?;
    }
    secure_files(dir, &report);
    Ok(())
}

/// Remove group and other write access from the directory of all projects at
/// boot. Never stops the boot.
pub(super) fn secure_base_at_boot(base: &Path) {
    warn_on_error(base, deny_others(base, false, &log), &log);
}

/// The same for a project's directories and the files in them. Older versions
/// could leave it, and `register` stops early for a project that is already
/// registered. Must run before the store is opened.
pub(super) fn secure_store_at_boot(dir: &Path) {
    let vector = dir.join(PROJECT_VECTOR_DIR);
    warn_on_error(dir, deny_others(dir, false, &log), &log);
    warn_on_error(&vector, deny_others(&vector, dir.is_symlink(), &log), &log);
    secure_files(dir, &log);
}

type Report<'a> = &'a dyn Fn(String);

fn log(message: String) {
    tracing::warn!("{message}");
}

/// The files of the store. `config.toml` is left to its owner: the server checks
/// its mode when it loads it, and refuses a file others could have changed.
fn secure_files(dir: &Path, report: Report) {
    let mut linked = false;
    for dir in [dir, &dir.join(PROJECT_VECTOR_DIR)] {
        linked |= dir.is_symlink();
        let entries = match std::fs::read_dir(dir) {
            Err(e) => {
                warn_on_error(dir, Err(e), report);
                continue;
            }
            Ok(entries) => entries,
        };
        for path in entries.flatten().map(|entry| entry.path()) {
            if path.is_file() && !path.ends_with(PROJECT_CONFIG_NAME) {
                warn_on_error(&path, deny_others(&path, linked, report), report);
            }
        }
    }
}

/// Remove group and other write access from `path` and report it. Behind a
/// symlink (`path` itself, or `linked` for a directory above it) it is only
/// reported.
fn deny_others(path: &Path, linked: bool, report: Report) -> io::Result<()> {
    let found = match linked {
        true if state_dirs::others_can_write(path)? => OthersWrite::BehindLink,
        true => OthersWrite::Denied,
        false => state_dirs::deny_others_write(path)?,
    };
    let path = path.display();
    match found {
        OthersWrite::Denied => {}
        OthersWrite::Removed => report(format!(
            "removed group and other write access from {path}; other users could have \
             changed it or replaced files in it until now"
        )),
        OthersWrite::BehindLink => report(format!(
            "other users can write to {path}. Its mode was not changed, because the path \
             leads through a symlink. Run `chmod go-w` on the target"
        )),
    }
    Ok(())
}

fn warn_on_error(path: &Path, result: io::Result<()>, report: Report) {
    match result {
        Err(e) if e.kind() != ErrorKind::NotFound => report(format!(
            "cannot check or remove other users' write access to {}: {e}",
            path.display()
        )),
        _ => {}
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
