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

/// Control characters, and characters that are invisible or change the text around them (vnc-051
/// FR-40, D-136, D-138): every format character (general category Cf) of Unicode 18.0, all of
/// U+E0000-E007F, line and paragraph separators, variation selectors U+FE00-FE0F and
/// U+E0100-E01EF, the Hangul fillers, the combining grapheme joiner U+034F, the Mongolian
/// variation selectors U+180B-180D and U+180F, and the Khmer inherent vowels U+17B4-17B5.
///
/// Cf is from `extracted/DerivedGeneralCategory.txt` of the Unicode Character Database.
fn is_deceptive(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{ad}'
                | '\u{34f}'
                | '\u{600}'..='\u{605}'
                | '\u{61c}'
                | '\u{6dd}'
                | '\u{70f}'
                | '\u{890}'..='\u{891}'
                | '\u{8e2}'
                | '\u{115f}'..='\u{1160}'
                | '\u{17b4}'..='\u{17b5}'
                | '\u{180b}'..='\u{180f}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{2064}'
                | '\u{2066}'..='\u{206f}'
                | '\u{3164}'
                | '\u{fe00}'..='\u{fe0f}'
                | '\u{feff}'
                | '\u{ffa0}'
                | '\u{fff9}'..='\u{fffb}'
                | '\u{110bd}'
                | '\u{110cd}'
                | '\u{13430}'..='\u{1343f}'
                | '\u{1bca0}'..='\u{1bca3}'
                | '\u{1d173}'..='\u{1d17a}'
                | '\u{e0000}'..='\u{e007f}'
                | '\u{e0100}'..='\u{e01ef}'
        )
}

/// `text` from elsewhere, such as an SQLite error with names from the database, safe to print:
/// deceptive characters and bytes that are not UTF-8 become octal escapes as in [`quote`]. Not for
/// a text with line breaks of our own, and not for a shell.
///
/// Takes bytes, because sqlx does not check that an SQLite error is UTF-8: to read such a `str` as
/// characters is undefined behaviour. So pass `error.to_string().as_bytes()`, and do nothing else
/// with that string.
pub fn escape(text: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for chunk in text.utf8_chunks() {
        for c in chunk.valid().chars() {
            if is_deceptive(c) {
                push_octal(&mut out, c.encode_utf8(&mut [0; 4]).as_bytes());
            } else {
                out.push(c);
            }
        }
        push_octal(&mut out, chunk.invalid());
    }
    out
}

fn push_octal(out: &mut String, bytes: &[u8]) {
    for b in bytes {
        out.push_str(&format!("\\{b:03o}"));
    }
}

/// `path` as one shell word, safe to print: names on the disk can hold quotes, newlines,
/// terminal sequences and bidi controls. `$'...'` needs bash, zsh, ksh or busybox.
pub fn quote(path: &Path) -> String {
    let bytes = path.as_os_str().as_encoded_bytes();
    match std::str::from_utf8(bytes) {
        Ok(text) if !text.chars().any(is_deceptive) => {
            format!("'{}'", text.replace('\'', r"'\''"))
        }
        _ => {
            let mut out = String::from("$'");
            for &b in bytes {
                match b {
                    b'\'' | b'\\' => out.extend(['\\', char::from(b)]),
                    b' '..=b'~' => out.push(char::from(b)),
                    _ => push_octal(&mut out, &[b]),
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
#[path = "state_dirs_tests.rs"]
mod tests;
