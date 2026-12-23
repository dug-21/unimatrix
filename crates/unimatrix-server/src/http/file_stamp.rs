//! Stat stamp for files the server re-reads when they change (#1088).
//!
//! Shared by the scoped token table (`tokens.json`) and the host token
//! (`token`): one `stat` per request, a re-read only when the stamp differs.

use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// Identity of one file version. Atomic replacement always changes the inode.
/// `chown`/`chmod` do NOT change it, so read errors must never be cached under
/// a stamp.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(crate) struct Stamp {
    mtime_ns: i128,
    len: u64,
    inode: u64,
}

impl Stamp {
    /// Stat `path`. `Ok(None)` when the file does not exist.
    pub(crate) fn of(path: &Path) -> io::Result<Option<Stamp>> {
        match std::fs::metadata(path) {
            Ok(m) => Ok(Some(Stamp {
                mtime_ns: i128::from(m.mtime()) * 1_000_000_000 + i128::from(m.mtime_nsec()),
                len: m.len(),
                inode: m.ino(),
            })),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}
