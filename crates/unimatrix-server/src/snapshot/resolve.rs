//! Looking at paths without changing them (vnc-051 ADR-002): the link resolver, and the
//! permissions of the current user.

use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf};

use nix::libc::ELOOP;
use nix::unistd::{AccessFlags, access};

/// As in the kernel.
const MAX_LINKS: u32 = 40;

/// A path could not be examined. For "permission denied", `dir` is the directory at fault,
/// with links resolved, otherwise the path that gave the error.
#[derive(Debug)]
pub(super) struct Unreadable {
    pub dir: PathBuf,
    pub error: io::Error,
}

/// Resolve all links in the absolute `path`. From the first missing component on, names are
/// appended as they are, so a dangling link resolves to where it would lead. `None` is a link
/// loop. Creates nothing.
pub(super) fn resolve_missing_ok(path: &Path) -> Result<Option<PathBuf>, Unreadable> {
    // `done` never holds a link, so its parent is the real parent.
    let mut done = PathBuf::from("/");
    let mut todo: Vec<OsString> = Vec::new();
    push_components(&mut todo, path);
    let mut links = 0;
    while let Some(part) = todo.pop() {
        if part == ".." {
            done.pop();
            continue;
        }
        let next = done.join(part);
        let step = match std::fs::symlink_metadata(&next) {
            Ok(meta) if meta.is_symlink() => std::fs::read_link(&next).map(Some),
            Ok(_) => Ok(None),
            Err(e) => Err(e),
        };
        match step {
            Ok(None) => done = next,
            Ok(Some(target)) => {
                links += 1;
                if links > MAX_LINKS {
                    return Ok(None);
                }
                if target.is_absolute() {
                    done = PathBuf::from("/");
                }
                push_components(&mut todo, &target);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => done = next,
            Err(e) if e.raw_os_error() == Some(ELOOP) => return Ok(None),
            Err(error) => return Err(unreadable(&done, next, error)),
        }
    }
    Ok(Some(done))
}

/// Push the components of `path`, the first one on top.
fn push_components(todo: &mut Vec<OsString>, path: &Path) {
    todo.extend(path.components().rev().filter_map(|c| match c {
        Component::Normal(name) => Some(name.to_os_string()),
        Component::ParentDir => Some(OsString::from("..")),
        Component::CurDir | Component::RootDir | Component::Prefix(_) => None,
    }));
}

/// The look at `path`, an entry of `parent`, failed. If permission is missing, it is missing
/// in `parent`.
pub(super) fn unreadable(parent: &Path, path: PathBuf, error: io::Error) -> Unreadable {
    let dir = if error.kind() == io::ErrorKind::PermissionDenied {
        parent.to_path_buf()
    } else {
        path
    };
    Unreadable { dir, error }
}

/// The permissions among `wanted` that the current user lacks in `dir`, in words. Only
/// "permission denied" counts, so a read-only filesystem is not reported.
pub(super) fn missing_permissions(dir: &Path, wanted: AccessFlags) -> Option<String> {
    let missing: Vec<&str> = [
        (AccessFlags::R_OK, "read"),
        (AccessFlags::W_OK, "write to"),
        (AccessFlags::X_OK, "search"),
    ]
    .into_iter()
    .filter(|(flag, _)| wanted.contains(*flag) && access(dir, *flag) == Err(nix::Error::EACCES))
    .map(|(_, what)| what)
    .collect();
    match missing.as_slice() {
        [] => None,
        [one] => Some((*one).to_string()),
        [first @ .., last] => Some(format!("{} and {last}", first.join(", "))),
    }
}

/// A link loop at `path`, as an error.
pub(super) fn looped(path: &Path) -> Unreadable {
    Unreadable {
        dir: path.to_path_buf(),
        error: io::Error::from_raw_os_error(ELOOP),
    }
}

/// The path does not exist, also because a parent is not a directory.
pub(super) fn is_missing(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}
