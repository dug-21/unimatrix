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
use std::time::{Duration, Instant};

use nix::libc::O_DIRECTORY;

use crate::error::ServerError;
use crate::http::token::TOKEN_FILE_NAME;

/// How long a writer waits for another one to finish.
const LOCK_WAIT: Duration = Duration::from_secs(30);

const LOCK_RETRY: Duration = Duration::from_millis(50);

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

    /// Owner of the file or directory at `path`. Links are followed, so for a linked
    /// database it is the owner of the file that is read.
    pub(crate) fn of_path(path: &Path) -> io::Result<Self> {
        let meta = std::fs::metadata(path)?;
        Ok(StateOwner {
            uid: meta.uid(),
            gid: meta.gid(),
        })
    }

    pub(crate) fn uid(self) -> u32 {
        self.uid
    }

    pub(crate) fn gid(self) -> u32 {
        self.gid
    }

    /// Continue as this user for the rest of the process. Does nothing if the caller
    /// already is that user.
    ///
    /// After an error the process may have lost its supplementary groups or its group,
    /// so the caller must stop.
    pub(crate) fn assume(self) -> Result<(), ServerError> {
        use nix::unistd::{Gid, Uid, geteuid, setgid, setgroups, setuid};

        if geteuid().as_raw() == self.uid {
            return Ok(());
        }
        let gid = Gid::from_raw(self.gid);
        // The groups go first, while the process may still change them. As root,
        // `setuid` also sets the real and saved IDs, so there is no way back.
        setgroups(&[gid])
            .and_then(|()| setgid(gid))
            .and_then(|()| setuid(Uid::from_raw(self.uid)))
            .map_err(|e| {
                ServerError::Config(format!(
                    "cannot continue as the server's user (uid {}): {e}; nothing was written",
                    self.uid
                ))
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

/// Why [`check_caller`] refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallerRefusal {
    /// The caller is neither root nor the server's user.
    NotServerUser { required: StateOwner },
    /// The store's database and the store base belong to different users, so it is
    /// unclear which one the server runs as.
    OwnersDiffer {
        database: StateOwner,
        base: StateOwner,
    },
}

/// The user a command on a slug store must continue as, given the owners of the
/// store's database and of the store base. Only user IDs are compared. The owner of
/// the database may proceed even if the base belongs to someone else; root may not.
pub(crate) fn check_caller(
    database: StateOwner,
    base: StateOwner,
    euid: u32,
) -> Result<StateOwner, CallerRefusal> {
    if euid != 0 && euid == database.uid {
        Ok(database)
    } else if database.uid != base.uid {
        Err(CallerRefusal::OwnersDiffer { database, base })
    } else if euid == 0 {
        Ok(database)
    } else {
        Err(CallerRefusal::NotServerUser { required: database })
    }
}

/// Holds the exclusive lock on the data directory for its lifetime. Versions up to
/// 0.12.x lock `tokens.lock` in it instead; that file is never touched.
#[derive(Debug)]
pub(crate) struct StateWriter {
    data_dir: PathBuf,
    /// `Some` when created files must be handed to the server's user.
    give_to: Option<StateOwner>,
    _lock: File,
}

impl StateWriter {
    /// Check the caller, then take the lock, waiting up to [`LOCK_WAIT`].
    pub(crate) fn acquire(data_dir: &Path) -> Result<Self, ServerError> {
        Self::acquire_as(data_dir, nix::unistd::geteuid().as_raw())
    }

    fn acquire_as(data_dir: &Path, euid: u32) -> Result<Self, ServerError> {
        let give_to = StateOwner::recipient_as(data_dir, euid)?;
        let lock = lock_dir(data_dir, LOCK_WAIT)?;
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

/// Take the exclusive lock on the data directory itself, waiting at most `wait`.
///
/// There is no lock file, so no lock file can have the wrong owner (#1117): who may
/// write the credentials can open the directory. The lock is advisory and does not
/// stop anyone from editing files in it. A symlinked data directory is supported.
/// The wait is bounded because a server holds a shared lock on every directory it
/// serves as a project, which could be this one.
fn lock_dir(dir: &Path, wait: Duration) -> Result<File, ServerError> {
    let failed = |e| io_err(&format!("locking the data directory {}", dir.display()), e);
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(O_DIRECTORY)
        .open(dir)
        .map_err(failed)?;
    let start = Instant::now();
    loop {
        // Fully qualified: std has a method of the same name (#189).
        match fs2::FileExt::try_lock_exclusive(&file) {
            Ok(()) => return Ok(file),
            Err(e) if e.kind() != io::ErrorKind::WouldBlock => return Err(failed(e)),
            Err(_) if start.elapsed() >= wait => return Err(still_locked(dir, wait)),
            Err(_) => std::thread::sleep(LOCK_RETRY),
        }
    }
}

fn still_locked(dir: &Path, wait: Duration) -> ServerError {
    let name = dir.file_name().unwrap_or(dir.as_os_str()).display();
    ServerError::Config(format!(
        "the data directory {} is still locked after {} s. Either another credential \
         command is running: run this command again when it has finished. Or a server has a \
         project named '{name}': run `unimatrix project delete {name}` and restart that server.",
        dir.display(),
        wait.as_secs()
    ))
}

#[cfg(test)]
#[path = "state_owner_tests.rs"]
mod tests;
