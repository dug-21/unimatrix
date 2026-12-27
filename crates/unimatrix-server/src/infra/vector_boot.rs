//! Loading a project's vector index at server start.

use std::path::Path;
use std::sync::Arc;

use unimatrix_core::{CoreError, VectorConfig, VectorIndex};
use unimatrix_store::SqlxStore;

use crate::error::ServerError;

/// Load the index saved in `vector_dir`, or make an empty one if there is none.
///
/// Graceful degradation (Architectural Principle 5): damaged or missing files must not abort
/// the start. The index is then empty. If files were rejected, the first maintenance tick
/// embeds all entries again (GH #1119); without any, the capped heal pass fills it over the
/// next ticks (GH-824, lesson #5272). Data IDs continue after those that the project used
/// before (GH #1118).
///
/// A graph built by an older version is served as it is while a background thread rebuilds
/// it, because a rebuild can take longer than clients wait for the server (bugfix-1099
/// ADR-001, #6159).
///
/// Maintenance saves the index to `vector_dir` after a compaction.
pub async fn open_vector_index(
    store: &Arc<SqlxStore>,
    vector_dir: &Path,
) -> Result<Arc<VectorIndex>, ServerError> {
    let config = VectorConfig::default();
    let has_files = has_index_files(vector_dir);
    let mut loaded = None;
    if has_files {
        tracing::info!(vector_dir = %vector_dir.display(), "loading existing vector index");
        match VectorIndex::load(Arc::clone(store), config.clone(), vector_dir).await {
            Ok(index) => loaded = Some(index),
            Err(e) => tracing::warn!(
                vector_dir = %vector_dir.display(),
                error = %e,
                "failed to load vector index; booting empty, the first maintenance tick \
                 embeds all entries again"
            ),
        }
    } else {
        tracing::info!(vector_dir = %vector_dir.display(), "creating new vector index");
    }
    let index = match loaded {
        Some(index) => index,
        None => {
            let index = VectorIndex::empty_for_store(Arc::clone(store), config, vector_dir)
                .await
                .map_err(|e| ServerError::Core(CoreError::Vector(e)))?;
            if has_files {
                index.request_reembed();
            }
            index
        }
    };
    index.set_save_dir(vector_dir);
    let index = Arc::new(index);
    index.start_background_rebuild();
    Ok(index)
}

/// Whether `vector_dir` holds any file of a saved index. Graph or data files without the
/// metadata file are a damaged index, not a new project (GH #1119). The temporary files of an
/// unfinished save start with a dot and do not count.
fn has_index_files(vector_dir: &Path) -> bool {
    std::fs::read_dir(vector_dir).is_ok_and(|files| {
        files
            .flatten()
            .any(|file| file.file_name().to_string_lossy().starts_with("unimatrix"))
    })
}

#[cfg(test)]
#[path = "vector_boot_tests.rs"]
mod tests;
