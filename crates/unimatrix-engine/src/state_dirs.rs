//! Modes of the directories under `~/.unimatrix` (#1113).
//!
//! `docker exec` can run with umask 0000. Whoever can write to a directory can
//! replace the files in it, whatever their own mode, so these directories are
//! never writable by group or others.

use std::fs::DirBuilder;
use std::io::{self, Write as _};
use std::path::Path;

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

/// Create `dir` and its missing parents, 0755 at most: the umask can only take
/// permissions away. Directories that already exist are left as they are.
pub fn create(dir: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o755);
    builder.create(dir)
}

/// What [`deny_others_write`] found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OthersWrite {
    /// Only the owner can write.
    Denied,
    /// Others could write until now.
    Removed,
    /// Others can write to the target of this symlink; nothing was changed.
    BehindLink,
}

/// Group or others can write to the file or directory at `path`, links followed.
#[cfg(unix)]
pub fn others_can_write(path: &Path) -> io::Result<bool> {
    Ok(std::fs::metadata(path)?.permissions().mode() & 0o022 != 0)
}

/// Remove group and other write access from an existing file or directory. A
/// symlink at `path` is not followed: a planted one could lead anywhere, and root
/// may run this. The mode is only changed when needed, so a path of another user
/// is no error as long as it is safe.
///
/// Opens the file when it changes the mode, so SQLite must not have it open in
/// this process: closing it would drop SQLite's locks.
#[cfg(unix)]
pub fn deny_others_write(path: &Path) -> io::Result<OthersWrite> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.is_symlink() {
        return Ok(match others_can_write(path)? {
            true => OthersWrite::BehindLink,
            false => OthersWrite::Denied,
        });
    }
    let mode = meta.permissions().mode() & 0o7777;
    if mode & 0o022 == 0 || !(meta.is_dir() || meta.is_file()) {
        return Ok(OthersWrite::Denied);
    }
    // Through a handle, because the path could be replaced with a link by now.
    let file = std::fs::File::open(path)?;
    let opened = file.metadata()?;
    if (opened.dev(), opened.ino()) != (meta.dev(), meta.ino()) {
        return Err(io::Error::other("it was replaced during the check"));
    }
    file.set_permissions(std::fs::Permissions::from_mode(mode & !0o022))?;
    Ok(OthersWrite::Removed)
}

/// No permission bits on this platform.
#[cfg(not(unix))]
pub fn others_can_write(_: &Path) -> io::Result<bool> {
    Ok(false)
}

/// No permission bits to change on this platform.
#[cfg(not(unix))]
pub fn deny_others_write(_: &Path) -> io::Result<OthersWrite> {
    Ok(OthersWrite::Denied)
}

impl OthersWrite {
    /// What the operator must be told about `path`, if anything.
    pub fn message(self, path: &Path) -> Option<String> {
        let path = path.display();
        match self {
            OthersWrite::Denied => None,
            OthersWrite::Removed => Some(format!(
                "removed group and other write access from {path}; other users could have \
                 changed it or replaced files in it until now"
            )),
            OthersWrite::BehindLink => Some(format!(
                "other users can write to {path}. Its mode was not changed, because the path \
                 leads through a symlink. Run `chmod go-w` on the target"
            )),
        }
    }
}

/// The message for a mode that could not be checked or changed.
pub fn check_failed(path: &Path, e: &io::Error) -> String {
    format!(
        "cannot check or remove other users' write access to {}: {e}",
        path.display()
    )
}

/// [`create`], then [`deny_others_write`]. Returns what to report. A mode that
/// cannot be changed is only reported: the directory belongs to someone else, who
/// has to correct it.
pub(crate) fn ensure(dir: &Path) -> io::Result<Option<String>> {
    create(dir)?;
    Ok(match deny_others_write(dir) {
        Ok(found) => found.message(dir),
        Err(e) => Some(check_failed(dir, &e)),
    })
}

/// [`create`], then set the mode to 0700, links followed. Returns what to report.
pub(crate) fn ensure_private(dir: &Path) -> io::Result<Option<String>> {
    create(dir)?;
    let exposed = others_can_write(dir)?;
    #[cfg(unix)]
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    Ok(exposed
        .then_some(OthersWrite::Removed)
        .and_then(|found| found.message(dir)))
}

/// Write a warning to stderr. Not a log line: most processes that correct a mode
/// have no tracing subscriber yet (#1154). A closed stderr is no error.
pub(crate) fn warn(message: &str) {
    let _ = writeln!(io::stderr(), "WARNING: {message}");
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    fn mode(dir: &Path) -> u32 {
        fs::metadata(dir).unwrap().permissions().mode() & 0o7777
    }

    #[test]
    fn test_deny_others_write_keeps_the_other_bits() {
        let tmp = tempfile::TempDir::new().unwrap();
        for (before, after, changed) in [
            (0o777, 0o755, OthersWrite::Removed),
            (0o1775, 0o1755, OthersWrite::Removed),
            (0o700, 0o700, OthersWrite::Denied),
            (0o755, 0o755, OthersWrite::Denied),
        ] {
            fs::set_permissions(tmp.path(), fs::Permissions::from_mode(before)).unwrap();
            assert_eq!(deny_others_write(tmp.path()).unwrap(), changed);
            assert_eq!(mode(tmp.path()), after);
        }
    }

    #[test]
    fn test_deny_others_write_does_not_follow_symlinks() {
        let tmp = tempfile::TempDir::new().unwrap();
        let (dir, file) = (tmp.path().join("dir"), tmp.path().join("file"));
        fs::create_dir(&dir).unwrap();
        fs::write(&file, "x").unwrap();
        for target in [&dir, &file] {
            let link = target.with_extension("link");
            symlink(target, &link).unwrap();
            for (loose, found) in [
                (0o777, OthersWrite::BehindLink),
                (0o700, OthersWrite::Denied),
            ] {
                fs::set_permissions(target, fs::Permissions::from_mode(loose)).unwrap();
                assert_eq!(deny_others_write(&link).unwrap(), found);
                assert_eq!(mode(target), loose, "target untouched");
            }
        }
    }

    /// `~/.unimatrix` on another disk.
    #[test]
    fn test_ensure_data_directory_works_behind_a_symlink() {
        let project = tempfile::TempDir::new().unwrap();
        let home = tempfile::TempDir::new().unwrap();
        let (disk, base) = (home.path().join("disk"), home.path().join(".unimatrix"));
        fs::create_dir(&disk).unwrap();
        fs::set_permissions(&disk, fs::Permissions::from_mode(0o775)).unwrap();
        symlink(&disk, &base).unwrap();
        let paths =
            crate::project::ensure_data_directory(Some(project.path()), Some(&base)).unwrap();
        assert!(paths.vector_dir.is_dir());
        assert_eq!(mode(&paths.data_dir), 0o700);
        assert_eq!(mode(&disk), 0o775);
        assert_eq!(
            paths.warnings,
            [OthersWrite::BehindLink.message(&base).unwrap()]
        );
    }

    #[test]
    fn test_ensure_data_directory_tightens_existing_directories() {
        let project = tempfile::TempDir::new().unwrap();
        let home = tempfile::TempDir::new().unwrap();
        let base = home.path().join(".unimatrix");
        let ensure =
            || crate::project::ensure_data_directory(Some(project.path()), Some(&base)).unwrap();
        let paths = ensure();
        assert!(paths.warnings.is_empty(), "nothing existed before");
        let dirs = [&base, &paths.data_dir, &paths.vector_dir];
        for dir in dirs {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o777)).unwrap();
        }
        let warnings = ensure().warnings;
        let expected = dirs.map(|dir| OthersWrite::Removed.message(dir).unwrap());
        assert_eq!(warnings, expected);
        assert!(ensure().warnings.is_empty(), "reported once");
        assert_eq!(mode(&base), 0o755);
        assert_eq!(mode(&paths.data_dir), 0o700);
        assert_eq!(mode(&paths.vector_dir), 0o755);
    }
}
