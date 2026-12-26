//! Loading a project's vector index at server start.

use std::path::Path;
use std::sync::Arc;

use unimatrix_core::{CoreError, VectorConfig, VectorIndex};
use unimatrix_store::SqlxStore;

use crate::error::ServerError;

/// Load the index saved in `vector_dir`, or make an empty one if there is none.
///
/// Graceful degradation (Architectural Principle 5): a torn or missing dump must not abort
/// the start. The index is then empty, and the capped `run_maintenance` heal pass fills it
/// from the store on the next ticks (GH-824, lesson #5272).
///
/// A graph built by an older version is served as it is while a background thread rebuilds
/// it, because a rebuild can take longer than clients wait for the server (bugfix-1099
/// ADR-001, #6159).
pub async fn open_vector_index(
    store: &Arc<SqlxStore>,
    vector_dir: &Path,
) -> Result<Arc<VectorIndex>, ServerError> {
    let config = VectorConfig::default();
    if vector_dir.join("unimatrix-vector.meta").exists() {
        tracing::info!(vector_dir = %vector_dir.display(), "loading existing vector index");
        match VectorIndex::load(Arc::clone(store), config.clone(), vector_dir).await {
            Ok(index) => {
                let index = Arc::new(index);
                index.start_background_rebuild();
                return Ok(index);
            }
            Err(e) => tracing::warn!(
                vector_dir = %vector_dir.display(),
                error = %e,
                "failed to load vector index; booting empty and deferring to \
                 maintenance heal pass"
            ),
        }
    } else {
        tracing::info!(vector_dir = %vector_dir.display(), "creating new vector index");
    }
    VectorIndex::new(Arc::clone(store), config)
        .map(Arc::new)
        .map_err(|e| ServerError::Core(CoreError::Vector(e)))
}

#[cfg(test)]
#[path = "vector_boot_tests.rs"]
mod tests;
