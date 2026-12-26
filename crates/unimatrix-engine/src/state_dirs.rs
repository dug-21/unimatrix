//! Modes of the directories under `~/.unimatrix` (#1113).
//!
//! `docker exec` can run with umask 0000. Whoever can write to a directory can
//! replace the files in it, whatever their own mode, so these directories are
//! never writable by group or others.

use std::fs::DirBuilder;
use std::io;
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

/// [`create`], then [`deny_others_write`]. A mode that cannot be changed is only
/// logged: the directory belongs to someone else, who has to correct it.
pub(crate) fn ensure(dir: &Path) -> io::Result<()> {
    create(dir)?;
    match deny_others_write(dir) {
        Ok(OthersWrite::Denied | OthersWrite::Removed) => {}
        Ok(OthersWrite::BehindLink) => tracing::warn!(
            path = %dir.display(),
            "other users can write to this directory; its mode was not changed \
             because the path is a symlink"
        ),
        Err(e) => tracing::warn!(
            path = %dir.display(),
            error = %e,
            "cannot remove the write access other users have to this directory"
        ),
    }
    Ok(())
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
    }

    #[test]
    fn test_ensure_data_directory_tightens_existing_directories() {
        let project = tempfile::TempDir::new().unwrap();
        let home = tempfile::TempDir::new().unwrap();
        let base = home.path().join(".unimatrix");
        let ensure =
            || crate::project::ensure_data_directory(Some(project.path()), Some(&base)).unwrap();
        let paths = ensure();
        for dir in [&base, &paths.data_dir, &paths.vector_dir] {
            fs::set_permissions(dir, fs::Permissions::from_mode(0o777)).unwrap();
        }
        ensure();
        assert_eq!(mode(&base), 0o755);
        assert_eq!(mode(&paths.data_dir), 0o700);
        assert_eq!(mode(&paths.vector_dir), 0o755);
    }
}
