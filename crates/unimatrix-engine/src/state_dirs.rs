//! Modes of the directories under `~/.unimatrix` (#1113).
//!
//! `docker exec` can run with umask 0000. Whoever can write to a directory can
//! replace the files in it, whatever their own mode, so these directories are
//! never writable by group or others.

use std::fs::DirBuilder;
use std::io;
use std::path::Path;

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

/// Create `dir` and its missing parents, 0755 at most: the umask can only take
/// permissions away. Directories that already exist are left as they are.
pub fn create(dir: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o755);
    builder.create(dir)
}

/// Remove group and other write access from the existing `dir`. Returns whether
/// there was any. The mode is only changed when needed, so a directory of
/// another user is no error as long as it is safe.
#[cfg(unix)]
pub fn deny_others_write(dir: &Path) -> io::Result<bool> {
    let mode = std::fs::metadata(dir)?.permissions().mode() & 0o7777;
    if mode & 0o022 == 0 {
        return Ok(false);
    }
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode & !0o022))?;
    Ok(true)
}

/// No permission bits to change on this platform.
#[cfg(not(unix))]
pub fn deny_others_write(_: &Path) -> io::Result<bool> {
    Ok(false)
}

/// [`create`], then [`deny_others_write`]. A mode that cannot be changed is only
/// logged: the directory belongs to someone else, who has to correct it.
pub(crate) fn ensure(dir: &Path) -> io::Result<()> {
    create(dir)?;
    if let Err(e) = deny_others_write(dir) {
        tracing::warn!(
            path = %dir.display(),
            error = %e,
            "cannot remove the write access other users have to this directory"
        );
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;

    fn mode(dir: &Path) -> u32 {
        fs::metadata(dir).unwrap().permissions().mode() & 0o7777
    }

    #[test]
    fn test_deny_others_write_keeps_the_other_bits() {
        let tmp = tempfile::TempDir::new().unwrap();
        for (before, after, changed) in [
            (0o777, 0o755, true),
            (0o1775, 0o1755, true),
            (0o700, 0o700, false),
            (0o755, 0o755, false),
        ] {
            fs::set_permissions(tmp.path(), fs::Permissions::from_mode(before)).unwrap();
            assert_eq!(deny_others_write(tmp.path()).unwrap(), changed);
            assert_eq!(mode(tmp.path()), after);
        }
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
