//! Locked, owner-preserving writes to the server's credential files (#1088).
//!
//! `tokens.json` and `token` are 0600 and read by the running server, while the
//! CLI that writes them may run as another user (`docker exec -u 0`). A file
//! left owned by the wrong user locks every client out, so every writer goes
//! through [`StateWriter`]: files it creates belong to the server's user, and a
//! caller that is neither that user nor root is refused before anything is
//! touched.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, fchown};
use std::path::{Path, PathBuf};

use fs2::FileExt;

use crate::error::ServerError;
use crate::http::token::TOKEN_FILE_NAME;

/// Exclusive lock shared by every credential-file writer.
pub(crate) const TOKENS_LOCK: &str = "tokens.lock";

/// Mode of the credential files.
const SECRET_MODE: u32 = 0o600;

fn io_err(what: &str, e: io::Error) -> ServerError {
    ServerError::Config(format!("{what} failed: {e}"))
}

/// The user the server runs as, inferred from the files it created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct StateOwner {
    uid: u32,
    gid: u32,
}

impl StateOwner {
    /// Who must be given a file this process creates for the server in
    /// `data_dir`, if not already its owner. Refuses a user that is neither the
    /// server's nor root.
    pub(crate) fn recipient(data_dir: &Path) -> Result<Option<Self>, ServerError> {
        Self::recipient_as(data_dir, nix::unistd::geteuid().as_raw())
    }

    fn recipient_as(data_dir: &Path, euid: u32) -> Result<Option<Self>, ServerError> {
        let owner = Self::of(data_dir)?;
        Ok(owner.needs_chown(euid)?.then_some(owner))
    }

    /// Owner of `{data_dir}/token`, or of `data_dir` when there is no token.
    fn of(data_dir: &Path) -> Result<Self, ServerError> {
        let meta = match std::fs::metadata(data_dir.join(TOKEN_FILE_NAME)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => std::fs::metadata(data_dir),
            other => other,
        }
        .map_err(|e| io_err("reading the data directory owner", e))?;
        Ok(StateOwner {
            uid: meta.uid(),
            gid: meta.gid(),
        })
    }

    #[cfg(test)]
    pub(crate) fn owner_of(data_dir: &Path) -> Self {
        Self::of(data_dir).expect("data directory owner")
    }

    /// Whether a writer running as `euid` must hand its files to this owner.
    /// A writer that is neither the owner nor root is refused.
    fn needs_chown(self, euid: u32) -> Result<bool, ServerError> {
        if euid == 0 {
            Ok(true)
        } else if euid == self.uid {
            Ok(false)
        } else {
            Err(ServerError::Config(format!(
                "this command must run as the server's user (uid {}) or root, not uid {euid}; \
                 nothing was changed",
                self.uid
            )))
        }
    }
}

/// Holds the exclusive lock for its lifetime.
#[derive(Debug)]
pub(crate) struct StateWriter {
    data_dir: PathBuf,
    /// `Some` when created files must be handed to the server's user.
    give_to: Option<StateOwner>,
    _lock: File,
}

impl StateWriter {
    /// Check the caller, then take the lock (blocking).
    pub(crate) fn acquire(data_dir: &Path) -> Result<Self, ServerError> {
        Self::acquire_as(data_dir, nix::unistd::geteuid().as_raw())
    }

    fn acquire_as(data_dir: &Path, euid: u32) -> Result<Self, ServerError> {
        let give_to = StateOwner::recipient_as(data_dir, euid)?;
        let lock = open_lock(&data_dir.join(TOKENS_LOCK), give_to)?;
        lock.lock_exclusive()
            .map_err(|e| io_err("tokens.lock lock", e))?;
        Ok(StateWriter {
            data_dir: data_dir.to_path_buf(),
            give_to,
            _lock: lock,
        })
    }

    /// Atomically replace `{data_dir}/{name}`: exclusive 0600 temp file, owner,
    /// fsync, rename. On any error the temp file is removed and the existing
    /// file is left unchanged.
    pub(crate) fn replace(&self, name: &str, bytes: &[u8]) -> Result<(), ServerError> {
        let tmp = self.data_dir.join(format!("{name}.tmp"));
        match std::fs::remove_file(&tmp) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => {
                return Err(io_err(&format!("{name} stale tmp remove"), e));
            }
            _ => {}
        }
        let mut f = create_exclusive(&tmp, SECRET_MODE)
            .map_err(|e| io_err(&format!("{name} tmp create"), e))?;
        #[cfg(test)]
        if let Some(hook) = crate::http::token_table::AFTER_TMP_CREATE
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .as_ref()
        {
            hook(&tmp);
        }
        let res = give(&f, self.give_to)
            .and_then(|()| f.write_all(bytes))
            .and_then(|()| f.sync_all())
            .and_then(|()| std::fs::rename(&tmp, self.data_dir.join(name)));
        if let Err(e) = res {
            let _ = std::fs::remove_file(&tmp);
            return Err(io_err(&format!("{name} write"), e));
        }
        if let Err(e) = File::open(&self.data_dir).and_then(|d| d.sync_all()) {
            tracing::warn!(error = %e, file = name, "directory fsync failed");
        }
        Ok(())
    }
}

/// Create a file that must not exist yet, with `mode` at most (the umask applies).
pub(crate) fn create_exclusive(path: &Path, mode: u32) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
}

pub(crate) fn give(file: &File, to: Option<StateOwner>) -> io::Result<()> {
    match to {
        Some(o) => fchown(file, Some(o.uid), Some(o.gid)),
        None => Ok(()),
    }
}

/// Open the lock file, creating it for the server's user if it is missing.
/// Only a file created here is chowned, so a planted link is never followed.
fn open_lock(path: &Path, give_to: Option<StateOwner>) -> Result<File, ServerError> {
    match create_exclusive(path, SECRET_MODE) {
        Ok(f) => {
            if let Err(e) = give(&f, give_to) {
                let _ = std::fs::remove_file(path);
                return Err(io_err("tokens.lock chown", e));
            }
            Ok(f)
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => OpenOptions::new()
            .write(true)
            .open(path)
            .map_err(|e| io_err("tokens.lock open", e)),
        Err(e) => Err(io_err("tokens.lock create", e)),
    }
}

#[cfg(test)]
#[path = "state_owner_tests.rs"]
mod tests;
