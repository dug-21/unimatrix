//! Refusal texts of slug mode, and the repair commands in them (vnc-051 ADR-002, ADR-003).
//!
//! [`repair`] is the only function that writes a `chown` or `chmod` for the operator. It gives
//! no command for a directory outside the store base and the archive, because a link in a store
//! can lead to a system directory (D-089). No text suggests deleting anything.

use std::fs::Metadata;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use nix::unistd::AccessFlags;

use super::guards::archive_of;
use super::resolve::{Unreadable, missing_permissions, resolve_missing_ok};
use crate::http::state_owner::StateOwner;
use crate::projects::slug_store::SlugStorePaths;

/// `path` as one shell word, safe to print: names on the disk can hold quotes, newlines and
/// terminal sequences. `$'...'` needs bash, zsh, ksh or busybox.
pub(super) fn quote(path: &Path) -> String {
    let bytes = path.as_os_str().as_bytes();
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

/// Like [`quote`], but without quotes if the path needs none.
fn quote_if_needed(path: &Path) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"/._-+".contains(b);
    match path.to_str() {
        Some(text) if text.as_bytes().iter().all(plain) => text.to_string(),
        _ => quote(path),
    }
}

/// `path` with all links resolved, or `None` if that is not possible.
fn resolved(path: &Path) -> Option<PathBuf> {
    resolve_missing_ok(path).ok().flatten()
}

/// How to run `commands` (one per line, without the path) on `dir`: on the host and through a
/// container. `None` without commands, and for a directory that is not the store base or the
/// archive and not in one of them, all with links resolved.
pub(super) fn repair(dir: &Path, base: &Path, commands: &str) -> Option<String> {
    let dir = resolved(dir)?;
    let home = resolved(base.parent()?);
    let limits = [resolved(base), resolved(&archive_of(base)?)];
    if commands.is_empty()
        || home.as_ref() == Some(&dir)
        || !limits.iter().flatten().any(|limit| dir.starts_with(limit))
    {
        return None;
    }
    let path = quote(&dir);
    let mut lines: Vec<String> = commands
        .lines()
        .map(|c| format!("    on this host:       sudo {c} {path}"))
        .collect();
    if let Some(home) = home.filter(|home| dir.starts_with(home)) {
        let home = quote_if_needed(&home);
        lines.extend(commands.lines().map(|c| {
            format!("    for a container:    docker run --rm -v <mount>:{home} busybox {c} {path}")
        }));
        lines.push(format!(
            "  <mount> is the volume name or host path behind {home}, see docs/client-setup.md"
        ));
    }
    Some(lines.join("\n"))
}

/// What a repair has to achieve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Need {
    /// The server's user can list and search the directory.
    Examine,
    /// It can also create entries.
    Use,
    /// Nobody else can write to it.
    OthersWrite,
}

/// The commands for [`repair`], one per line. Empty if nothing is wrong or the directory cannot
/// be looked at.
fn commands_for(dir: &Path, owner: StateOwner, need: Need) -> String {
    match std::fs::metadata(dir) {
        Ok(meta) => commands_for_mode(meta.uid(), meta.mode(), owner, need),
        Err(_) => String::new(),
    }
}

pub(super) fn commands_for_mode(uid: u32, mode: u32, owner: StateOwner, need: Need) -> String {
    let mut commands = Vec::new();
    if uid != owner.uid() && !(need == Need::OthersWrite && uid == 0) {
        commands.push(format!("chown -h {}:{}", owner.uid(), owner.gid()));
    }
    let (wrong, chmod) = match need {
        Need::Examine => (mode & 0o500 != 0o500, "chmod u+rx"),
        Need::Use => (mode & 0o700 != 0o700, "chmod u+rwx"),
        Need::OthersWrite => (mode & 0o022 != 0, "chmod go-w"),
    };
    if wrong {
        commands.push(chmod.to_string());
    }
    commands.join("\n")
}

/// `text`, then the repair of `dir` if there is one.
fn with_repair(mut text: String, dir: &Path, base: &Path, owner: StateOwner, need: Need) -> String {
    match repair(dir, base, &commands_for(dir, owner, need)) {
        Some(repair) => {
            text.push_str("\n  nothing was written; to repair it, run\n");
            text.push_str(&repair);
        }
        None => text.push_str("\n  nothing was written"),
    }
    text
}

/// A path could not be examined, for a reason that has no repair.
pub(super) fn examine_failed(path: &Path, error: &io::Error) -> String {
    format!(
        "cannot examine {}: {error}\n  nothing was written",
        quote(path)
    )
}

/// Rule 7: a directory or entry could not be examined, so it may lead into the archive.
pub(super) fn cannot_examine(u: &Unreadable, base: &Path, owner: StateOwner) -> String {
    let Unreadable { dir, error } = u;
    if error.kind() != io::ErrorKind::PermissionDenied {
        return examine_failed(dir, error);
    }
    if let Some(repair) = repair(dir, base, &commands_for(dir, owner, Need::Examine)) {
        return format!(
            "cannot examine {} for links into the archive: permission denied\n  \
             every directory in {} must be readable by the server's user (uid {})\n  \
             nothing was written; to repair it, run\n{repair}",
            quote(dir),
            quote(base),
            owner.uid()
        );
    }
    let mut text = examine_failed(dir, error);
    let is_home = base.parent().and_then(resolved).as_ref() == Some(dir);
    if is_home
        && let Some(missing) = missing_permissions(dir, AccessFlags::R_OK | AccessFlags::X_OK)
    {
        text.push_str(&format!(
            "\n  the server's user (uid {}) cannot {missing} it",
            owner.uid()
        ));
    }
    text
}

/// Rule 3. `what` is for example "write to and search".
pub(super) fn cannot_use(dir: &Path, what: &str, base: &Path, owner: StateOwner) -> String {
    let text = format!(
        "the server's user (uid {}) cannot {what} {}",
        owner.uid(),
        quote(dir)
    );
    with_repair(text, dir, base, owner, Need::Use)
}

/// Rule 2.
pub(super) fn others_can_write(
    dir: &Path,
    meta: &Metadata,
    base: &Path,
    owner: StateOwner,
) -> String {
    let text = format!(
        "others can write to {} (mode {:04o}, owner uid {}), so they could replace snapshots",
        quote(dir),
        meta.mode() & 0o7777,
        meta.uid()
    );
    with_repair(text, dir, base, owner, Need::OthersWrite)
}

/// Rule 1.
pub(super) fn archive_not_a_directory(dir: &Path, is_link: bool) -> String {
    let what = if is_link { "a link" } else { "not a directory" };
    format!(
        "{} is {what}; use a bind mount to put the archive on another disk\n  \
         nothing was written",
        quote(dir)
    )
}

/// Rule 4, by name.
pub(super) fn holds_database(dir: &Path) -> String {
    format!("{} holds a project database", quote(dir))
}

/// Rule 4, by device and inode.
pub(super) fn same_directory(dir: &Path, path: &Path) -> String {
    format!("{} is the same directory as {}", quote(dir), quote(path))
}

/// Rule 5. `real` is `path` with links resolved.
pub(super) fn would_be_inside(target: &Path, path: &Path, real: &Path) -> String {
    let mut text = format!("{} would be inside {}", quote(target), quote(path));
    if real != path {
        text.push_str(&format!(": {}", leads_into(path, real)));
    }
    text
}

/// Rule 6.
pub(super) fn leads_into(path: &Path, real: &Path) -> String {
    format!("{} leads to {}", quote(path), quote(real))
}

/// The caller is neither root nor the server's user.
pub(super) fn not_server_user(required: StateOwner, euid: u32) -> String {
    format!(
        "this command must run as the server's user (uid {}) or as root, not as uid {euid}; \
         nothing was written",
        required.uid()
    )
}

/// The database and the store base have different owners (D-064, D-068).
pub(super) fn owners_differ(
    database: StateOwner,
    base: StateOwner,
    store: &SlugStorePaths,
) -> String {
    let db = &store.db_path;
    let mut text = format!(
        "{} belongs to uid {}, but the store base {} to uid {}; nothing was written",
        quote(db),
        database.uid(),
        quote(&store.base),
        base.uid()
    );
    let mut repaired = false;
    if base.uid() == 0 {
        // A chown to the owner of the base would hand the server's store to root.
        text.push_str(&format!(
            "\n  run the command as the owner of the database (uid {}), without `-u 0`",
            database.uid()
        ));
    } else if let Some(dir) = db.parent() {
        let command = format!("chown -hR {}:{}", base.uid(), base.gid());
        if let Some(repair) = repair(dir, &store.base, &command) {
            text.push_str(&format!("\n  to repair it, run\n{repair}"));
            repaired = true;
        } else if let Some(real) = resolved(dir) {
            text.push_str(&format!(
                "\n  the store is at {}, outside the store base",
                quote(&real)
            ));
        }
    }
    if std::fs::symlink_metadata(db).is_ok_and(|m| m.is_symlink())
        && let Some(target) = resolved(db)
    {
        let unchanged = if repaired {
            ", which this command does not change"
        } else {
            ""
        };
        text.push_str(&format!(
            "\n  {} is a link to {}{unchanged}; check its owner too",
            quote(db),
            quote(&target)
        ));
    }
    text
}
