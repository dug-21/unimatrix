//! Reading the source files of the index copy (vnc-051 C6): which files there are, whether they
//! are safe to copy, and reading them apart from writing the copy.

use std::error::Error;
use std::fs::{File, OpenOptions, symlink_metadata};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use nix::errno::Errno;
use nix::fcntl::OFlag;
use unimatrix_vector::{names_other_directory, saved_basename};

use super::VECTOR_META_FILENAME;
use super::guards::quote;

#[derive(Debug)]
pub(super) enum CopyError {
    /// The source cannot be read or is inconsistent. Another attempt may succeed.
    Damage(String),
    /// An unsafe source file, or a failed write to the snapshot.
    Fatal(Box<dyn Error>),
}

/// The state of the source files. Every save makes new files, so it changes with every save.
#[derive(Debug, PartialEq)]
pub(super) struct SourceSet {
    /// The text of the metadata file, or why it cannot be read.
    pub metadata: Result<String, String>,
    /// Metadata last.
    pub files: Vec<SourceFile>,
}

#[derive(Debug, PartialEq)]
pub(super) struct SourceFile {
    pub name: String,
    /// Length, modification time (seconds, nanoseconds) and inode. `None` if unknown.
    pub stat: Option<(u64, i64, i64, u64)>,
}

/// The names of the index files in `vector_dir`, metadata last. Empty if no index was ever saved.
///
/// `Err` only for files that must not be copied: links and other files that are not regular, and
/// metadata that names files elsewhere (GH #1183). Damage is left for the copy to find.
pub(super) fn find_files(vector_dir: &Path) -> Result<Vec<String>, String> {
    let set = inspect(vector_dir)?;
    Ok(set.map_or_else(Vec::new, |set| {
        set.files.into_iter().map(|file| file.name).collect()
    }))
}

/// `None` if there is no metadata file. `Err` as in [`find_files`].
pub(super) fn inspect(vector_dir: &Path) -> Result<Option<SourceSet>, String> {
    let look = |name: &str| -> Result<std::io::Result<SourceFile>, String> {
        let path = vector_dir.join(name);
        match symlink_metadata(&path) {
            Ok(meta) if !meta.is_file() => Err(not_regular(&path)),
            Ok(meta) => Ok(Ok(SourceFile {
                name: name.to_string(),
                stat: Some((meta.len(), meta.mtime(), meta.mtime_nsec(), meta.ino())),
            })),
            Err(e) => Ok(Err(e)),
        }
    };

    let meta_file = match look(VECTOR_META_FILENAME)? {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        // Also if `vector_dir` is a plain file.
        Err(_) => SourceFile {
            name: VECTOR_META_FILENAME.to_string(),
            stat: None,
        },
    };
    let meta_path = vector_dir.join(VECTOR_META_FILENAME);
    let metadata = match read_text(&meta_path) {
        Ok(text) => Ok(text),
        Err(CopyError::Damage(reason)) => Err(reason),
        Err(CopyError::Fatal(e)) => return Err(e.to_string()),
    };

    let mut files = Vec::new();
    if let Ok(text) = &metadata {
        if names_other_directory(text) {
            return Err(format!(
                "the 'basename' in {} names a file outside the index directory",
                quote(&meta_path)
            ));
        }
        if let Ok(basename) = saved_basename(text) {
            for name in index_names(&basename) {
                files.extend(look(&name)?.ok());
            }
        }
    }
    files.push(meta_file);
    Ok(Some(SourceSet { metadata, files }))
}

pub(super) fn index_names(basename: &str) -> [String; 2] {
    ["graph", "data"].map(|extension| format!("{basename}.hnsw.{extension}"))
}

fn not_regular(path: &Path) -> String {
    format!("vector file {} is not a regular file", quote(path))
}

pub(super) fn cannot_read(path: &Path, e: &dyn std::fmt::Display) -> CopyError {
    CopyError::Damage(format!("cannot read {}: {e}", quote(path)))
}

pub(super) fn cannot_write(path: &Path, e: &dyn std::fmt::Display) -> CopyError {
    CopyError::Fatal(format!("cannot write {}: {e}", quote(path)).into())
}

fn read_text(path: &Path) -> Result<String, CopyError> {
    let mut text = String::new();
    open_source(path)?
        .read_to_string(&mut text)
        .map_err(|e| cannot_read(path, &e))?;
    Ok(text)
}

/// Open a file of the source. It can have been replaced since [`inspect`], so this follows no
/// link and does not wait for the writer of a pipe.
pub(super) fn open_source(path: &Path) -> Result<File, CopyError> {
    let unsafe_file = || CopyError::Fatal(not_regular(path).into());
    let opened = OpenOptions::new()
        .read(true)
        .custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits())
        .open(path);
    let file = match opened {
        Ok(file) => file,
        Err(e) if e.raw_os_error() == Some(Errno::ELOOP as i32) => return Err(unsafe_file()),
        Err(e) => return Err(cannot_read(path, &e)),
    };
    match file.metadata() {
        Ok(meta) if meta.is_file() => Ok(file),
        Ok(_) => Err(unsafe_file()),
        Err(e) => Err(cannot_read(path, &e)),
    }
}

/// Copy everything. A failed read is `Damage`, a failed write is `Fatal`; `std::io::copy` does not
/// tell them apart. The caller adds the paths.
pub(super) fn copy_stream(from: &mut impl Read, to: &mut impl Write) -> Result<(), CopyError> {
    let mut buffer = vec![0; 128 * 1024];
    loop {
        match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(n) => to
                .write_all(&buffer[..n])
                .map_err(|e| CopyError::Fatal(e.into()))?,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(CopyError::Damage(e.to_string())),
        }
    }
}
