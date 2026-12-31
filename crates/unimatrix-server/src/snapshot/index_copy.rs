//! The index copy of a snapshot.

use std::path::Path;

use tracing::info;
use unimatrix_vector::saved_basename;

use super::{VECTOR_META_FILENAME, exists};

/// The names of the index files in `src_vector_dir` that the snapshot needs, metadata last.
///
/// Empty when there is no metadata file: the live index is empty or has never been dumped.
/// Graph and data files are absent for an empty index. Anything that is not a regular file is
/// an error, because a link could lead to a file outside the directory (GH #1183).
pub(super) fn find_vector_files(
    src_vector_dir: &Path,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let is_present = |name: &str| -> Result<bool, Box<dyn std::error::Error>> {
        let path = src_vector_dir.join(name);
        if !exists(&path)? {
            return Ok(false);
        }
        if !std::fs::symlink_metadata(&path)?.is_file() {
            return Err(format!("vector file '{}' is not a regular file", path.display()).into());
        }
        Ok(true)
    };

    if !is_present(VECTOR_META_FILENAME)? {
        return Ok(Vec::new());
    }
    let meta_src = src_vector_dir.join(VECTOR_META_FILENAME);
    let in_metadata = |e: &dyn std::fmt::Display| {
        format!(
            "failed to read vector metadata '{}': {e}",
            meta_src.display()
        )
    };
    let metadata = std::fs::read_to_string(&meta_src).map_err(|e| in_metadata(&e))?;
    let basename = saved_basename(&metadata).map_err(|e| in_metadata(&e))?;

    let mut names = Vec::new();
    for name in [
        format!("{basename}.hnsw.graph"),
        format!("{basename}.hnsw.data"),
    ] {
        if is_present(&name)? {
            names.push(name);
        }
    }
    names.push(VECTOR_META_FILENAME.to_string());
    Ok(names)
}

/// Copy the files `names` from `src_vector_dir` into `dst_vector_dir`.
pub(super) fn copy_vector_files(
    src_vector_dir: &Path,
    names: &[String],
    dst_vector_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    if names.is_empty() {
        return Ok(());
    }

    for name in names {
        let src = src_vector_dir.join(name);
        let dst = dst_vector_dir.join(name);
        // Never write to `dst` itself: `fs::copy` empties a file that is copied onto itself,
        // and it writes through links.
        let temp = dst_vector_dir.join(format!(".{name}.snapshot.tmp"));
        let copied = remove_if_exists(&temp)
            .and_then(|()| std::fs::copy(&src, &temp))
            .and_then(|_| std::fs::rename(&temp, &dst));
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&temp);
            return Err(format!(
                "failed to copy vector file '{}' to '{}': {e}",
                src.display(),
                dst.display()
            )
            .into());
        }
    }

    info!(
        src = %src_vector_dir.display(),
        dst = %dst_vector_dir.display(),
        "vector files copied into snapshot"
    );

    Ok(())
}

fn remove_if_exists(path: &Path) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
