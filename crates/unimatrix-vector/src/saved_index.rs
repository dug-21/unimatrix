//! The rule for whether a saved index loads. [`VectorIndex::load`](crate::VectorIndex::load)
//! uses it too, so a copy that passes [`SavedIndex::check`] loads.

use std::collections::HashMap;
use std::path::Path;

use crate::config::VectorConfig;
use crate::data_ids;
use crate::dump_check::{self, Expected};
use crate::error::{Result, VectorError};
use crate::metadata::Metadata;

/// Index files that passed the checks of [`VectorIndex::load`](crate::VectorIndex::load).
#[derive(Debug)]
pub struct SavedIndex {
    points: usize,
    points_by_id: HashMap<u64, usize>,
    verified: bool,
}

impl SavedIndex {
    /// Check a saved index without loading it. Every `Err` means that it is damaged or was
    /// saved with another `config`.
    ///
    /// `metadata` is the text of the metadata file. The files are given separately, so they
    /// may have other names than the ones in it. They are not read if it lists no points.
    ///
    /// `load` can still fail on data IDs in VECTOR_MAP that are out of range.
    pub fn check(
        metadata: &str,
        graph: &Path,
        data: &Path,
        config: &VectorConfig,
    ) -> Result<SavedIndex> {
        let metadata = Metadata::parse(metadata)?;
        if metadata.point_count == Some(0) {
            return Ok(SavedIndex {
                points: 0,
                points_by_id: HashMap::new(),
                verified: true,
            });
        }
        let points_by_id = verify(&metadata, graph, data, config)?;
        Ok(SavedIndex {
            points: points_by_id.values().sum(),
            points_by_id,
            verified: metadata.checksums.is_some(),
        })
    }

    /// The number of points in the graph.
    pub fn points(&self) -> usize {
        self.points
    }

    /// False if there are points but no checksums, as in files of older versions. Small
    /// changes to such files cannot be found.
    pub fn verified(&self) -> bool {
        self.verified
    }

    /// How many of the `(entry ID, data ID)` pairs of VECTOR_MAP vector search can find.
    pub fn searchable(&self, mappings: Vec<(u64, u64)>) -> usize {
        data_ids::unambiguous(mappings, &self.points_by_id).len()
    }
}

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

#[cfg(test)]
#[path = "saved_index_tests.rs"]
mod tests;
