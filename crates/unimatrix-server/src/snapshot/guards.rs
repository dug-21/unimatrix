//! The check that keeps slug snapshots out of every store (vnc-051 ADR-002).
//!
//! [`check`] only reads. It runs in the plan (also for `--dry-run`), after `.partial` exists,
//! and directly before the rename. Links are resolved with [`resolve_missing_ok`], so a link
//! whose target is missing counts by where it would lead.
//!
//! Accepted gaps (D-035): a store under another `HOME` that links into this archive, and a
//! link created between a check and the write that follows it.

use std::ffi::OsStr;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use nix::unistd::AccessFlags;

pub(super) use super::refusals::{
    after_cleanup, cannot_examine, not_server_user, nothing_written, owners_differ, quote,
};
use super::refusals::{
    archive_not_a_directory, cannot_use, examine_failed, holds_database, leads_into,
    others_can_write, same_directory, would_be_inside,
};
pub(super) use super::resolve::{Unreadable, resolve_missing_ok};
use super::resolve::{is_missing, looped, missing_permissions, unreadable};
use super::{PROJECT_DB_NAME, VECTOR_DIR};
use crate::http::ProjectSlug;
use crate::http::state_owner::StateOwner;

/// Rules 1, 2 and 4 to 7 of ADR-002.
pub(super) const STORE_PROTECTION: &str = "store protection";
/// Rule 3 of ADR-002: what the server's user may do in the archive and in `HOME`.
pub(super) const ARCHIVE_PERMISSIONS: &str = "archive permissions";

/// Where a snapshot goes. Nothing in it needs to exist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ArchivePaths {
    pub archive: PathBuf,
    pub slug_dir: PathBuf,
    /// The directory while the snapshot is written.
    pub partial: PathBuf,
    pub finished: PathBuf,
}

impl ArchivePaths {
    /// The archive is beside the store base as written: if the base is a link to another disk,
    /// the archive stays in `HOME` (ADR-001). `base` must be absolute. `None` if it has no
    /// parent.
    pub(super) fn new(base: &Path, slug: &ProjectSlug, name: &str) -> Option<Self> {
        let archive = archive_of(base)?;
        let slug_dir = archive.join(slug.as_str());
        Some(ArchivePaths {
            partial: slug_dir.join(format!("{name}.partial")),
            finished: slug_dir.join(name),
            slug_dir,
            archive,
        })
    }
}

pub(super) fn archive_of(base: &Path) -> Option<PathBuf> {
    Some(base.parent()?.join("archive"))
}

/// The result of one check. A check that is missing from a list was not determined. A refusal
/// does not say what was written: the caller adds that with [`nothing_written`] or
/// [`after_cleanup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Guard {
    pub name: &'static str,
    pub refusal: Option<String>,
}

/// Check that a snapshot at `paths` stays out of every store under `base`, and that the
/// server's user `owner` can use the archive.
///
/// `caller_refused` is the result of the caller check. The process is then not the server's
/// user, so the permissions are not tested and "archive permissions" is not in the list
/// (D-090).
pub(super) fn check(
    paths: &ArchivePaths,
    base: &Path,
    owner: StateOwner,
    caller_refused: bool,
) -> Vec<Guard> {
    let mut check = Check {
        paths,
        base,
        owner,
        caller_refused,
        guards: Vec::new(),
    };
    let archive = check.archive_rules();
    let stores_checked = archive != ArchiveState::NoPermission && check.store_rules();
    for (name, determined) in [
        (STORE_PROTECTION, stores_checked),
        (
            ARCHIVE_PERMISSIONS,
            archive == ArchiveState::Examined && !caller_refused,
        ),
    ] {
        if determined && !check.refused(name) {
            check.guards.push(Guard {
                name,
                refusal: None,
            });
        }
    }
    check.guards
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArchiveState {
    /// Both levels were looked at.
    Examined,
    /// A level is a link, no directory, or gave an error.
    Unusable,
    /// Permissions stopped the look.
    NoPermission,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Role {
    Base,
    Store,
    Vector,
    /// A link directly in a store or in its `vector`.
    Link,
}

struct Check<'a> {
    paths: &'a ArchivePaths,
    base: &'a Path,
    owner: StateOwner,
    caller_refused: bool,
    guards: Vec<Guard>,
}

/// What a snapshot may not touch: the resolved target paths, and the archive directories with
/// their device and inode.
struct Targets<'a> {
    paths: [PathBuf; 2],
    marks: Vec<(u64, u64, &'a Path)>,
}

impl<'a> Check<'a> {
    /// The same directory at fault can be met more than once; it is reported once.
    fn refuse(&mut self, name: &'static str, text: String) {
        let guard = Guard {
            name,
            refusal: Some(text),
        };
        if !self.guards.contains(&guard) {
            self.guards.push(guard);
        }
    }

    fn protect(&mut self, text: String) {
        self.refuse(STORE_PROTECTION, text);
    }

    fn unexaminable(&mut self, u: &Unreadable) {
        self.protect(cannot_examine(u, self.base, self.owner));
    }

    fn refused(&self, name: &str) -> bool {
        self.guards.iter().any(|g| g.name == name)
    }

    /// Rules 1 to 3.
    fn archive_rules(&mut self) -> ArchiveState {
        let paths = self.paths;
        let home = paths.archive.parent().unwrap_or(Path::new("/"));
        // The directories that exist. The last one is where this run creates an entry.
        let mut present = vec![home];
        for (dir, parent) in [
            (paths.archive.as_path(), home),
            (paths.slug_dir.as_path(), paths.archive.as_path()),
        ] {
            let meta = match std::fs::symlink_metadata(dir) {
                Ok(meta) => meta,
                Err(e) if e.kind() == io::ErrorKind::NotFound => break,
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    if !self.caller_refused {
                        let text = cannot_use(parent, "search", self.base, self.owner);
                        self.refuse(ARCHIVE_PERMISSIONS, text);
                    }
                    return ArchiveState::NoPermission;
                }
                Err(e) => {
                    self.protect(examine_failed(dir, &e));
                    return ArchiveState::Unusable;
                }
            };
            if !meta.is_dir() {
                self.protect(archive_not_a_directory(dir, meta.is_symlink()));
                return ArchiveState::Unusable;
            }
            // A sticky bit does not help: who can add entries can create the next name.
            if meta.mode() & 0o022 != 0 || ![self.owner.uid(), 0].contains(&meta.uid()) {
                self.protect(others_can_write(dir, &meta, self.base, self.owner));
            }
            present.push(dir);
        }
        if !self.caller_refused {
            // Creating needs write and search permission, the syncs need read permission.
            let create = AccessFlags::R_OK | AccessFlags::W_OK | AccessFlags::X_OK;
            let wanted = present
                .pop()
                .map(|dir| (dir, create))
                .into_iter()
                .chain(present.into_iter().map(|dir| (dir, AccessFlags::R_OK)));
            for (dir, wanted) in wanted {
                if let Some(missing) = missing_permissions(dir, wanted) {
                    let text = cannot_use(dir, &missing, self.base, self.owner);
                    self.refuse(ARCHIVE_PERMISSIONS, text);
                }
            }
        }
        ArchiveState::Examined
    }

    /// Rules 4 to 7. False if they could not be evaluated for lack of permissions.
    fn store_rules(&mut self) -> bool {
        let Some(targets) = self.targets() else {
            return false;
        };
        let paths = self.paths;
        for dir in [&paths.archive, &paths.slug_dir] {
            let db = dir.join(PROJECT_DB_NAME);
            match std::fs::symlink_metadata(&db) {
                Ok(_) => self.protect(holds_database(dir)),
                Err(e) if is_missing(&e) => {}
                Err(e) => self.unexaminable(&unreadable(dir, db, e)),
            }
        }
        let Some(base) = self.look(self.base, Role::Base, false, &targets) else {
            return true;
        };
        let entries = match std::fs::read_dir(&base) {
            Ok(entries) => entries,
            Err(error) => {
                self.unexaminable(&Unreadable { dir: base, error });
                return true;
            }
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.unexaminable(&Unreadable {
                        dir: base.clone(),
                        error,
                    });
                    break;
                }
            };
            match entry.file_type() {
                Ok(kind) if kind.is_dir() || kind.is_symlink() => {
                    let is_source = paths.slug_dir.file_name() == Some(&entry.file_name());
                    self.store(&entry.path(), is_source, &targets);
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => self.unexaminable(&unreadable(&base, entry.path(), e)),
            }
        }
        true
    }

    /// `None` if the targets cannot be resolved. The reason is then a refusal, unless it is a
    /// permission that [`Self::archive_rules`] reported or was told not to judge.
    fn targets(&mut self) -> Option<Targets<'a>> {
        let paths = self.paths;
        let mut resolved = Vec::new();
        for path in [&paths.partial, &paths.finished] {
            let failed = match resolve_missing_ok(path) {
                Ok(Some(path)) => {
                    resolved.push(path);
                    continue;
                }
                Ok(None) => looped(path),
                Err(u) => u,
            };
            let known = failed.error.kind() == io::ErrorKind::PermissionDenied
                && (self.caller_refused || self.refused(ARCHIVE_PERMISSIONS));
            if !known && !self.refused(STORE_PROTECTION) {
                self.unexaminable(&failed);
            }
            return None;
        }
        let marks = [&paths.archive, &paths.slug_dir]
            .into_iter()
            .filter_map(|dir| {
                let meta = std::fs::symlink_metadata(dir).ok()?;
                meta.is_dir()
                    .then_some((meta.dev(), meta.ino(), dir.as_path()))
            })
            .collect();
        Some(Targets {
            paths: resolved.try_into().ok()?,
            marks,
        })
    }

    fn store(&mut self, path: &Path, is_source: bool, targets: &Targets) {
        let Some(dir) = self.look(path, Role::Store, is_source, targets) else {
            return;
        };
        self.links_in(&dir, Some(OsStr::new(VECTOR_DIR)), is_source, targets);
        let vector = dir.join(VECTOR_DIR);
        if let Err(e) = std::fs::symlink_metadata(&vector)
            && e.kind() == io::ErrorKind::NotFound
        {
            return;
        }
        if let Some(vector) = self.look(&vector, Role::Vector, is_source, targets) {
            self.links_in(&vector, None, is_source, targets);
        }
    }

    /// Look at every link directly in `dir`, except the one named `skip`. The server creates and
    /// renames files here, so an entry that is gone is no error.
    fn links_in(&mut self, dir: &Path, skip: Option<&OsStr>, is_source: bool, targets: &Targets) {
        let failed = |error| Unreadable {
            dir: dir.to_path_buf(),
            error,
        };
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return,
            Err(e) => return self.unexaminable(&failed(e)),
        };
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(e) => return self.unexaminable(&failed(e)),
            };
            if skip == Some(entry.file_name().as_os_str()) {
                continue;
            }
            match entry.file_type() {
                Ok(kind) if kind.is_symlink() => {
                    self.look(&entry.path(), Role::Link, is_source, targets);
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => self.unexaminable(&unreadable(dir, entry.path(), e)),
            }
        }
    }

    /// Rules 4 to 7 for one path. The resolved path if it is an existing directory.
    fn look(
        &mut self,
        path: &Path,
        role: Role,
        is_source: bool,
        targets: &Targets,
    ) -> Option<PathBuf> {
        let real = match resolve_missing_ok(path) {
            Ok(Some(real)) => real,
            // A loop in another project's store leads nowhere (D-071).
            Ok(None) if is_source || role == Role::Base => {
                self.unexaminable(&looped(path));
                return None;
            }
            Ok(None) => return None,
            Err(u) => {
                self.unexaminable(&u);
                return None;
            }
        };
        let meta = match std::fs::symlink_metadata(&real) {
            Ok(meta) => Some(meta),
            Err(e) if is_missing(&e) => None,
            Err(e) => {
                let parent = real.parent().unwrap_or(&real).to_path_buf();
                self.unexaminable(&unreadable(&parent, real, e));
                return None;
            }
        };
        let is_directory = role != Role::Link;
        if let Some(target) = targets
            .paths
            .iter()
            .find(|t| is_directory && t.starts_with(&real))
        {
            self.protect(would_be_inside(target, path, &real));
        } else if targets.paths.iter().any(|t| real.starts_with(t)) {
            self.protect(leads_into(path, &real));
        } else if let Some(meta) = meta.as_ref().filter(|_| is_directory)
            && let Some((.., dir)) = targets
                .marks
                .iter()
                .find(|(dev, ino, _)| (*dev, *ino) == (meta.dev(), meta.ino()))
        {
            self.protect(same_directory(dir, path));
        }
        meta.is_some_and(|m| m.is_dir()).then_some(real)
    }
}

#[cfg(test)]
#[path = "guards_tests.rs"]
mod tests;
