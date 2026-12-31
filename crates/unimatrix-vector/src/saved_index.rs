//! The rule for whether a saved index loads.

use std::collections::HashMap;
use std::path::Path;

use crate::config::VectorConfig;
use crate::dump_check::{self, Expected};
use crate::error::{Result, VectorError};
use crate::metadata::Metadata;

/// The points per data ID, if `hnsw_rs` can load the files that `metadata` describes.
///
/// Not for a metadata with a point count of 0: such an index has no files.
pub(crate) fn verify(
    metadata: &Metadata,
    graph: &Path,
    data: &Path,
    config: &VectorConfig,
) -> Result<HashMap<u64, usize>> {
    if let Some(dim) = metadata.dimension.filter(|&d| d != config.dimension) {
        return Err(VectorError::Persistence(format!(
            "dimension mismatch: metadata says {dim}, config says {}",
            config.dimension
        )));
    }

    let (found, points_by_id) = dump_check::check_files_with_points(
        graph,
        data,
        Expected {
            config,
            point_count: metadata.point_count,
            recompute: metadata.checksums.is_none(),
        },
    )?;
    if metadata
        .checksums
        .as_ref()
        .is_some_and(|saved| *saved != found)
    {
        let dir = graph.parent().unwrap_or(graph);
        return Err(VectorError::Persistence(format!(
            "index files in {} do not match their checksums",
            dir.display()
        )));
    }
    Ok(points_by_id)
}
