//! Permissions of the model caches (#1113).
//!
//! `docker exec` can run with umask 0000 or as root. A cache created that way is
//! world-writable, and any local user could swap the model the server loads. Modes
//! are therefore set explicitly, and what root creates is given to the owner of
//! the directory it is created in.

use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(unix)]
mod sys {
    use std::fs::{DirBuilder, File, Metadata, OpenOptions, Permissions};
    use std::io;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt, lchown};
    use std::path::Path;

    const OTHERS_WRITE: u32 = 0o022;

    pub(super) fn dir_mode(builder: &mut DirBuilder, mode: u32) {
        builder.mode(mode);
    }

    pub(super) fn file_mode(options: &mut OpenOptions, mode: u32) {
        options.mode(mode);
    }

    /// Give a path owned by root to the owner of `parent`.
    pub(super) fn give(path: &Path, meta: &Metadata, parent: &Metadata) -> io::Result<()> {
        if meta.uid() == 0 && parent.uid() != 0 {
            lchown(path, Some(parent.uid()), Some(parent.gid()))?;
        }
        Ok(())
    }

    pub(super) fn same_file(a: &Metadata, b: &Metadata) -> bool {
        (a.dev(), a.ino()) == (b.dev(), b.ino())
    }

    /// Group or others can write. In a sticky directory they cannot replace
    /// what belongs to someone else.
    pub(super) fn others_can_write(meta: &Metadata) -> bool {
        let mode = meta.permissions().mode();
        !meta.is_symlink() && mode & OTHERS_WRITE != 0 && !(meta.is_dir() && mode & 0o1000 != 0)
    }

    /// Change the mode of what `meta` describes. A symlink is not followed: it
    /// could lead out of the cache. The handle covers a path replaced by one.
    fn chmod(path: &Path, meta: &Metadata, mode: u32) -> io::Result<()> {
        if meta.is_symlink() {
            return Err(io::Error::other("it is a symlink"));
        }
        let file = File::open(path)?;
        if !same_file(meta, &file.metadata()?) {
            return Err(io::Error::other("it was replaced during the check"));
        }
        file.set_permissions(Permissions::from_mode(mode))
    }

    pub(super) fn deny_others(path: &Path) -> io::Result<()> {
        chmod(path, &std::fs::symlink_metadata(path)?, 0o700)
    }

    pub(super) fn deny_others_write(path: &Path, meta: &Metadata) -> io::Result<()> {
        let mode = meta.permissions().mode();
        if !meta.is_symlink() && mode & OTHERS_WRITE != 0 {
            chmod(path, meta, mode & 0o7777 & !OTHERS_WRITE)?;
        }
        Ok(())
    }
}

#[cfg(not(unix))]
mod sys {
    use std::fs::{DirBuilder, Metadata, OpenOptions};
    use std::io;
    use std::path::Path;

    pub(super) fn dir_mode(_: &mut DirBuilder, _: u32) {}

    pub(super) fn file_mode(_: &mut OpenOptions, _: u32) {}

    pub(super) fn give(_: &Path, _: &Metadata, _: &Metadata) -> io::Result<()> {
        Ok(())
    }

    pub(super) fn same_file(_: &Metadata, _: &Metadata) -> bool {
        true
    }

    pub(super) fn others_can_write(_: &Metadata) -> bool {
        false
    }

    pub(super) fn deny_others(_: &Path) -> io::Result<()> {
        Ok(())
    }

    pub(super) fn deny_others_write(_: &Path, _: &Metadata) -> io::Result<()> {
        Ok(())
    }
}

/// The parent of `path`; `.` for a bare relative name.
fn parent_of(path: &Path) -> &Path {
    match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    }
}

/// Create `dir` with `mode` and its missing parents with 0755. Directories that
/// already exist are left as they are.
pub(crate) fn create_dirs(dir: &Path, mode: u32) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    let parent = parent_of(dir);
    create_dirs(parent, 0o755)?;
    let mut builder = DirBuilder::new();
    sys::dir_mode(&mut builder, mode);
    match builder.create(dir) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && dir.is_dir() => return Ok(()),
        other => other?,
    }
    sys::give(dir, &fs::symlink_metadata(dir)?, &fs::metadata(parent)?)
}

/// Refuse a repo directory that is a symlink: it would move the boundary that
/// [`install`] checks, and mode changes would reach a directory outside the cache.
pub(crate) fn refuse_symlink(repo: &Path) -> io::Result<()> {
    if fs::symlink_metadata(repo)?.is_symlink() {
        return Err(io::Error::other(format!(
            "refusing to use {}: it is a symlink. Remove it and download the model again",
            repo.display()
        )));
    }
    Ok(())
}

/// Open `from` if it is a regular file inside `repo` once links are resolved. In a
/// cache others could write to, a link may lead to a private file, and the copy is
/// readable by all. The links `hf-hub` makes from `snapshots` to `blobs` are fine.
fn open_inside(repo: &Path, from: &Path) -> io::Result<File> {
    let refused = || {
        io::Error::other(format!(
            "refusing to install {}: it is not a regular file inside {}. \
             Delete that directory and download the model again",
            from.display(),
            repo.display()
        ))
    };
    let real = from.canonicalize()?;
    let meta = fs::symlink_metadata(&real)?;
    if !real.starts_with(repo.canonicalize()?) || !meta.is_file() {
        return Err(refused());
    }
    let file = File::open(&real)?;
    if !sys::same_file(&meta, &file.metadata()?) {
        return Err(refused()); // replaced since the check
    }
    Ok(file)
}

/// Copy `from`, a file of the hub directory `repo`, to `to` through a 0644 temp file and a rename, so that `to` is
/// never writable by others and never partial.
pub(crate) fn install(repo: &Path, from: &Path, to: &Path) -> io::Result<()> {
    let mut src = open_inside(repo, from)?;
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut name = std::ffi::OsString::from(".");
    name.push(to.file_name().unwrap_or_default());
    name.push(format!(".{}.{nanos}.tmp", std::process::id()));
    let tmp: PathBuf = parent_of(to).join(name);

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    sys::file_mode(&mut options, 0o644);
    let mut out = options.open(&tmp)?;
    let result = io::copy(&mut src, &mut out)
        .and_then(|_| out.sync_all())
        .and_then(|()| sys::give(&tmp, &out.metadata()?, &fs::metadata(parent_of(to))?))
        .and_then(|()| fs::rename(&tmp, to));
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn warn_on_error(path: &Path, result: io::Result<()>) {
    if let Err(e) = result {
        tracing::warn!(
            path = %path.display(),
            error = %e,
            "cannot restrict write access to the model cache"
        );
    }
}

/// The `hf-hub` directories above a repo directory: `.cache/huggingface/hub`.
pub(crate) fn hub_parents(hub_dir: &Path) -> impl Iterator<Item = &Path> {
    hub_dir.ancestors().skip(1).take(3)
}

/// The first path at or below `path` that group or others can write to.
fn first_exposed(path: &Path) -> Option<PathBuf> {
    let meta = fs::symlink_metadata(path).ok()?;
    if sys::others_can_write(&meta) {
        return Some(path.to_path_buf());
    }
    if !meta.is_dir() {
        return None;
    }
    let mut entries = fs::read_dir(path).ok()?.flatten();
    entries.find_map(|entry| first_exposed(&entry.path()))
}

/// Log a WARN for a model cache that other users could already have changed: the
/// model directory, the directory holding it, and the `hf-hub` copy with its
/// parents. Missing paths are skipped. The model is used all the same.
pub(crate) fn warn_if_exposed(model_dir: &Path, hub_dir: &Path) {
    let writable = |dir: &&Path| fs::metadata(dir).is_ok_and(|m| sys::others_can_write(&m));
    let model = std::iter::once(parent_of(model_dir))
        .find(writable)
        .map(Path::to_path_buf)
        .or_else(|| first_exposed(model_dir));
    let hub = hub_parents(hub_dir)
        .find(writable)
        .map(Path::to_path_buf)
        .or_else(|| first_exposed(hub_dir));
    for path in [model, hub].into_iter().flatten() {
        tracing::warn!(
            path = %path.display(),
            "model cache is writable by other users, who may have replaced the model. \
             Remove that write access, delete {} and {}, and download the model again; \
             changing the permissions is not enough",
            model_dir.display(),
            hub_dir.display()
        );
    }
}

/// Set an existing directory to 0700. Symlinks are not followed. Best-effort, like [`secure_tree`].
pub(crate) fn make_private(dir: &Path) {
    warn_on_error(dir, sys::deny_others(dir));
}

/// Remove group and other write access from `dir` alone. A symlink is left as it is:
/// [`warn_if_exposed`] has reported a target that others can write to. Best-effort.
pub(crate) fn secure_dir(dir: &Path) {
    let result = fs::symlink_metadata(dir).and_then(|meta| sys::deny_others_write(dir, &meta));
    warn_on_error(dir, result);
}

/// Remove group and other write access from `dir` and everything below it, and
/// give what root owns there to the owner of `dir`'s parent. Symlinks are not
/// followed. Best-effort: a failure is logged, because entries owned by another
/// user cannot be changed.
pub(crate) fn secure_tree(dir: &Path) {
    if let Ok(owner) = fs::metadata(parent_of(dir)) {
        secure(dir, &owner);
    }
}

fn secure(path: &Path, owner: &fs::Metadata) {
    let result = fs::symlink_metadata(path).and_then(|meta| {
        // Mode first: after the chown a root without CAP_FOWNER could not set it.
        sys::deny_others_write(path, &meta)?;
        sys::give(path, &meta, owner)?;
        if meta.is_dir() {
            for entry in fs::read_dir(path)? {
                secure(&entry?.path(), owner);
            }
        }
        Ok(())
    });
    warn_on_error(path, result);
}

#[cfg(all(test, unix))]
#[path = "cache_perms_tests.rs"]
mod tests;
