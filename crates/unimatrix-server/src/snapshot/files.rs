//! Private creation, cleanup, sync and publication of snapshot files (vnc-051 ADR-005).
//!
//! All functions return the bare `io::Error`; callers add the path and the action.

use std::error::Error;
use std::ffi::OsString;
use std::fs::{self, DirBuilder, File};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use nix::errno::Errno;
use nix::fcntl::{AT_FDCWD, RenameFlags, renameat2};

use super::guards::quote;
use crate::http::state_owner::create_exclusive;

const FILE_MODE: u32 = 0o600;
const DIR_MODE: u32 = 0o700;

/// Files that SQLite may create beside a database, appended to its whole name.
const SIDECAR_SUFFIXES: [&str; 3] = ["-journal", "-wal", "-shm"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A directory of this run only, with its identity.
    Dir {
        dev: u64,
        ino: u64,
    },
    /// `archive` or `archive/<slug>`: another run may use it too.
    SharedDir,
    File,
    /// Did not exist when it was recorded; SQLite may create it.
    Sidecar,
}

/// The paths this run created, in order. Only [`Created::undo`] cleans up. Dropping the
/// list removes nothing, so a panic leaves the same state as a kill.
#[derive(Debug)]
pub(super) struct Created {
    entries: Vec<(PathBuf, Kind)>,
}

impl Created {
    pub(super) fn new() -> Self {
        Created {
            entries: Vec::new(),
        }
    }

    /// Create a directory that must not exist yet, also not as a dangling link.
    pub(super) fn dir(&mut self, path: &Path) -> io::Result<()> {
        create_dir_private(path)?;
        let meta = fs::symlink_metadata(path)?;
        let kind = Kind::Dir {
            dev: meta.dev(),
            ino: meta.ino(),
        };
        self.entries.push((path.to_path_buf(), kind));
        Ok(())
    }

    /// Create a directory that parallel runs share. Whatever exists at `path` is accepted
    /// here; the store protection check judges it. One that a parallel run removed and this
    /// run made again is recorded once.
    pub(super) fn shared_dir(&mut self, path: &Path) -> io::Result<()> {
        match create_dir_private(path) {
            Ok(()) => {
                if self.position(path).is_err() {
                    self.entries.push((path.to_path_buf(), Kind::SharedDir));
                }
                Ok(())
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Create a file that must not exist yet, also not as a dangling link.
    pub(super) fn file(&mut self, path: &Path) -> io::Result<File> {
        let file = create_exclusive(path, FILE_MODE)?;
        self.entries.push((path.to_path_buf(), Kind::File));
        Ok(file)
    }

    /// Record the names of the files that SQLite may create beside `db`, except those
    /// that exist already. Call it before SQLite opens `db`.
    pub(super) fn sidecars_of(&mut self, db: &Path) -> io::Result<()> {
        for suffix in SIDECAR_SUFFIXES {
            let mut name = OsString::from(db);
            name.push(suffix);
            let path = PathBuf::from(name);
            match fs::symlink_metadata(&path) {
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    self.entries.push((path, Kind::Sidecar));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// Rename a recorded file without replacing anything, and record its new name.
    pub(super) fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let index = self.position(from)?;
        rename_no_replace(from, to)?;
        self.entries[index].0 = to.to_path_buf();
        Ok(())
    }

    /// Remove one recorded path now and forget it. It stays recorded if that fails.
    pub(super) fn remove(&mut self, path: &Path) -> io::Result<()> {
        let index = self.position(path)?;
        self.remove_from_disk(path, self.entries[index].1)?;
        self.entries.remove(index);
        Ok(())
    }

    /// Remove everything this run created, newest first. Returns `cause`, followed by the
    /// paths that could not be removed. Names no other path, so that nobody deletes
    /// a directory with other content (#6434).
    pub(super) fn undo(self, cause: Box<dyn Error>) -> Box<dyn Error> {
        let mut left = String::new();
        for (path, kind) in self.entries.iter().rev() {
            match self.remove_from_disk(path, *kind) {
                Ok(()) => {}
                // Another run uses it.
                Err(e)
                    if *kind == Kind::SharedDir && e.kind() == io::ErrorKind::DirectoryNotEmpty => {
                }
                Err(e) => left.push_str(&format!("\n  cannot remove {}: {e}", quote(path))),
            }
        }
        if left.is_empty() {
            cause
        } else {
            format!("{cause}{left}").into()
        }
    }

    fn position(&self, path: &Path) -> io::Result<usize> {
        self.entries
            .iter()
            .position(|(recorded, _)| recorded == path)
            .ok_or_else(|| io::Error::other("not created by this snapshot"))
    }

    /// Never recursive, and never through a link: a link at `path` itself is removed or
    /// refused, and a directory of this run that was replaced is not entered. A path that
    /// is already gone is fine.
    fn remove_from_disk(&self, path: &Path, kind: Kind) -> io::Result<()> {
        self.check_ancestors(path)?;
        let removed = match kind {
            Kind::File | Kind::Sidecar => fs::remove_file(path),
            Kind::Dir { .. } | Kind::SharedDir => fs::remove_dir(path),
        };
        match removed {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    /// Refuse if a recorded directory above `path` is no longer the one this run created.
    /// A missing one is fine: then `path` is gone too.
    fn check_ancestors(&self, path: &Path) -> io::Result<()> {
        for (ancestor, kind) in &self.entries {
            let Kind::Dir { dev, ino } = *kind else {
                continue;
            };
            if ancestor == path || !path.starts_with(ancestor) {
                continue;
            }
            match fs::symlink_metadata(ancestor) {
                Ok(meta) if (meta.dev(), meta.ino()) == (dev, ino) => {}
                Ok(_) => return Err(io::Error::other("its directory was replaced")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

fn create_dir_private(path: &Path) -> io::Result<()> {
    DirBuilder::new().mode(DIR_MODE).create(path)
}

/// Write the entries of a directory to disk. Needs read permission on it.
pub(super) fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

/// Write the content of a file to disk.
pub(super) fn sync_file(path: &Path) -> io::Result<()> {
    File::open(path)?.sync_all()
}

/// Rename `from` to `to`. Anything at `to`, also an empty directory or a dangling link, is
/// an `AlreadyExists` error.
pub(super) fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    match renameat2(AT_FDCWD, from, AT_FDCWD, to, RenameFlags::RENAME_NOREPLACE) {
        // The kernel or the filesystem does not support the flag.
        Err(Errno::EINVAL | Errno::ENOSYS | Errno::EOPNOTSUPP) => rename_checked(from, to),
        other => Ok(other?),
    }
}

/// A plain rename replaces a file or an empty directory, so look first.
fn rename_checked(from: &Path, to: &Path) -> io::Result<()> {
    match fs::symlink_metadata(to) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
        Err(e) => Err(e),
        Ok(_) => Err(io::ErrorKind::AlreadyExists.into()),
    }
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
