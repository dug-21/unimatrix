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
    builder
        .create(dir)
        .map_err(|e| match missing_link_target(dir) {
            Some(clear) => io::Error::new(e.kind(), clear.to_string()),
            None => e,
        })
}

/// `path` as one shell word, safe to print: names on the disk can hold quotes, newlines and
/// terminal sequences. `$'...'` needs bash, zsh, ksh or busybox.
pub fn quote(path: &Path) -> String {
    let bytes = path.as_os_str().as_encoded_bytes();
    match std::str::from_utf8(bytes) {
        Ok(text) if !text.chars().any(char::is_control) => {
            format!("'{}'", text.replace('\'', r"'\''"))
        }
        _ => {
            let mut out = String::from("$'");
            for &b in bytes {
                match b {
                    b'\'' | b'\\' => out.extend(['\\', char::from(b)]),
                    b' '..=b'~' => out.push(char::from(b)),
                    _ => out.push_str(&format!("\\{b:03o}")),
                }
            }
            out.push('\'');
            out
        }
    }
}

/// The error for a link at `path` whose target does not exist (#1204), of the
/// kind that `mkdir` reports for it. `None` for anything else, also for a link
/// that cannot be followed for another reason, such as a loop. Whoever can write to the
/// directory chooses the target, so the text has it in the form of [`quote`].
pub fn missing_link_target(path: &Path) -> Option<io::Error> {
    if !std::fs::symlink_metadata(path).ok()?.is_symlink() {
        return None;
    }
    match std::fs::metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        _ => return None,
    }
    let mut target = std::fs::read_link(path).ok()?;
    if let Some(parent) = path.parent() {
        // An absolute target replaces the parent.
        target = parent.join(target);
    }
    Some(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!(
            "{} is a link, but its target {} is missing; restore the target or \
             correct the link",
            quote(path),
            quote(&target)
        ),
    ))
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

    /// What `create` returned for a dangling link before it had its own text (#1204).
    const DANGLING_KIND: io::ErrorKind = io::ErrorKind::AlreadyExists;

    fn entries(dir: &Path) -> Vec<std::ffi::OsString> {
        let mut names: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        names.sort();
        names
    }

    fn assert_names_missing_target(error: &io::Error, link: &Path, target: &Path) {
        assert_eq!(error.kind(), DANGLING_KIND);
        let text = error.to_string();
        for part in [
            format!("'{}' is a link", link.display()),
            format!("target '{}' is missing", target.display()),
        ] {
            assert!(text.contains(&part), "{part:?} not in {text:?}");
        }
    }

    #[test]
    fn test_missing_link_target_only_for_dangling_links() {
        let tmp = tempfile::TempDir::new().unwrap();
        let at = |name: &str| tmp.path().join(name);
        fs::create_dir(at("dir")).unwrap();
        fs::write(at("file"), "x").unwrap();
        for (target, link) in [
            (at("dir"), "to_dir"),
            (at("file"), "to_file"),
            (at("loop"), "loop"),
            (at("gone"), "absolute"),
            ("gone".into(), "relative"),
            (at("absolute"), "chain"),
        ] {
            symlink(target, at(link)).unwrap();
        }
        for name in ["nothing", "dir", "file", "to_dir", "to_file", "loop"] {
            assert!(missing_link_target(&at(name)).is_none(), "{name}");
        }
        for (name, target) in [
            ("absolute", "gone"),
            ("relative", "gone"),
            ("chain", "absolute"),
        ] {
            let error = missing_link_target(&at(name)).unwrap();
            assert_names_missing_target(&error, &at(name), &at(target));
        }
        assert!(!at("gone").exists());
    }

    /// A name from the disk must not reach the terminal as it is (vnc-051 D-122).
    #[test]
    fn test_missing_link_target_escapes_hostile_names() {
        let tmp = tempfile::TempDir::new().unwrap();
        let dir = tmp.path().display();
        for (target, shown) in [
            (
                "gone\x1b[31m\n  sudo x",
                format!(r"$'{dir}/gone\033[31m\012  sudo x'"),
            ),
            ("it's", format!(r"'{dir}/it'\''s'")),
        ] {
            let link = tmp.path().join("link\u{7}");
            symlink(target, &link).unwrap();
            for error in [
                missing_link_target(&link).unwrap(),
                create(&link).unwrap_err(),
            ] {
                let text = error.to_string();
                let start =
                    format!(r"$'{dir}/link\007' is a link, but its target {shown} is missing; ");
                assert!(text.starts_with(&start), "{text:?}");
            }
            fs::remove_file(&link).unwrap();
        }
    }

    /// Only the text for a dangling link is new (#1204).
    #[test]
    fn test_ensure_data_directory_by_state_of_vector() {
        let project = tempfile::TempDir::new().unwrap();
        let home = tempfile::TempDir::new().unwrap();
        let base = home.path().join(".unimatrix");
        let ensure = || crate::project::ensure_data_directory(Some(project.path()), Some(&base));

        // Missing: created.
        let paths = ensure().unwrap();
        let vector = &paths.vector_dir;
        assert!(fs::symlink_metadata(vector).unwrap().is_dir());
        assert_eq!(mode(vector) & !0o755, 0);
        assert_eq!(entries(&paths.data_dir), ["vector"]);

        // Real directory: mode corrected.
        fs::set_permissions(vector, fs::Permissions::from_mode(0o777)).unwrap();
        let warnings = ensure().unwrap().warnings;
        assert_eq!(warnings, [OthersWrite::Removed.message(vector).unwrap()]);
        assert_eq!(mode(vector), 0o755);

        // Link to a directory: stays a link, target untouched.
        let target = home.path().join("index");
        fs::rename(vector, &target).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o775)).unwrap();
        symlink(&target, vector).unwrap();
        let warnings = ensure().unwrap().warnings;
        assert_eq!(warnings, [OthersWrite::BehindLink.message(vector).unwrap()]);
        assert_eq!(fs::read_link(vector).unwrap(), target);
        assert_eq!(mode(&target), 0o775);

        // Dangling, absolute and relative: an error, and nothing is created.
        fs::remove_dir(&target).unwrap();
        assert_names_missing_target(&ensure().unwrap_err(), vector, &target);
        fs::remove_file(vector).unwrap();
        symlink("gone", vector).unwrap();
        let gone = paths.data_dir.join("gone");
        assert_names_missing_target(&ensure().unwrap_err(), vector, &gone);
        assert_eq!(entries(&paths.data_dir), ["vector"]);
        assert_eq!(entries(home.path()), [".unimatrix"]);

        // The target is back: works again.
        fs::create_dir(&gone).unwrap();
        assert!(ensure().unwrap().warnings.is_empty());
    }

    #[test]
    fn test_ensure_data_directory_names_other_dangling_links() {
        let project = tempfile::TempDir::new().unwrap();
        let home = tempfile::TempDir::new().unwrap();
        let base = home.path().join(".unimatrix");
        let missing = home.path().join("missing");
        let ensure = || crate::project::ensure_data_directory(Some(project.path()), Some(&base));

        let data_dir = ensure().unwrap().data_dir;
        fs::remove_dir_all(&data_dir).unwrap();
        symlink(&missing, &data_dir).unwrap();
        assert_names_missing_target(&ensure().unwrap_err(), &data_dir, &missing);

        fs::remove_dir_all(&base).unwrap();
        symlink(&missing, &base).unwrap();
        assert_names_missing_target(&ensure().unwrap_err(), &base, &missing);
        assert_eq!(entries(home.path()), [".unimatrix"]);
    }

    #[test]
    fn test_create_keeps_the_error_of_a_link_loop() {
        let tmp = tempfile::TempDir::new().unwrap();
        let link = tmp.path().join("loop");
        symlink(&link, &link).unwrap();
        let error = create(&link).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(error.raw_os_error().is_some(), "not replaced: {error}");
    }
}
