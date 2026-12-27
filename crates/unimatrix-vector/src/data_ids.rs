//! Data IDs join the graph files with VECTOR_MAP, which are saved at different times. An
//! ID is therefore never used twice (GH #1118): after a crash, a reused one would put an
//! entry under the vector of another.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use tracing::warn;
use unimatrix_store::SqlxStore;

use crate::config::VectorConfig;
use crate::error::{Result, VectorError};
use crate::index::VectorIndex;
use crate::metadata;

/// SQLite stores the IDs as `i64`.
pub(crate) const MAX_DATA_ID: u64 = i64::MAX as u64;

/// The highest counter that is accepted from a file or from VECTOR_MAP. The IDs above it
/// cannot run out while the server runs, so allocating one needs no check (ADR #6375).
pub(crate) const MAX_NEXT_DATA_ID: u64 = 1 << 62;

impl VectorIndex {
    /// An empty index for a project that may have used data IDs before.
    ///
    /// New IDs start above those in VECTOR_MAP and, if it is readable, the metadata file in
    /// `vector_dir`. Use this and not [`VectorIndex::new`] whenever the store has entries.
    pub async fn empty_for_store(
        store: Arc<SqlxStore>,
        config: VectorConfig,
        vector_dir: &Path,
    ) -> Result<Self> {
        let saved = metadata::read_next_data_id(vector_dir).unwrap_or(0);
        Self::empty_above(store, config, saved).await
    }

    /// An empty index whose IDs start at `floor` or above the highest ID in VECTOR_MAP.
    ///
    /// IDs from [`MAX_NEXT_DATA_ID`] on come only from edited files. They are ignored, so that
    /// they cannot make every start fail (GH #1182).
    pub(crate) async fn empty_above(
        store: Arc<SqlxStore>,
        config: VectorConfig,
        floor: u64,
    ) -> Result<Self> {
        let mappings = store.iter_vector_mappings().await?;
        let usable = mappings
            .iter()
            .map(|(_, data_id)| *data_id)
            .filter(|data_id| *data_id < MAX_NEXT_DATA_ID);
        let ignored = mappings.len() - usable.clone().count();
        if ignored > 0 {
            warn!(ignored, "vector_map holds data IDs that are out of range");
        }
        let next = next_free(floor, usable)?;
        let index = Self::new(store, config)?;
        index.next_data_id.store(next, Ordering::Relaxed);
        Ok(index)
    }
}

/// The first ID at or above `floor` that is higher than every one in `used`.
///
/// IDs in `used` that SQLite cannot store are skipped: no graph that passed the check has
/// them. `Err` if the result is above [`MAX_NEXT_DATA_ID`].
pub(crate) fn next_free(floor: u64, used: impl Iterator<Item = u64>) -> Result<u64> {
    let highest = used.filter(|id| *id <= MAX_DATA_ID).max();
    let next = match highest {
        Some(id) => id.checked_add(1).map(|next| next.max(floor)),
        None => Some(floor),
    };
    next.filter(|next| *next <= MAX_NEXT_DATA_ID)
        .ok_or_else(|| VectorError::Persistence("no free data IDs".to_string()))
}

/// The mappings whose data ID belongs to one entry and one graph point.
///
/// VECTOR_MAP can record entries that the graph does not hold, for example in a copy of the
/// database without the index files (GH #972). Older versions also gave one ID to several
/// entries or points (GH #1118), and nothing tells which one is right. Dropping both kinds
/// keeps `contains()` truthful, so that maintenance embeds those entries again.
pub(crate) fn unambiguous(
    mappings: Vec<(u64, u64)>,
    points_by_id: &HashMap<u64, usize>,
) -> Vec<(u64, u64)> {
    let mut entries_by_id: HashMap<u64, usize> = HashMap::with_capacity(mappings.len());
    for (_, data_id) in &mappings {
        *entries_by_id.entry(*data_id).or_default() += 1;
    }
    let recorded = mappings.len();
    let (mut absent, mut shared) = (0usize, 0usize);
    let kept: Vec<(u64, u64)> = mappings
        .into_iter()
        .filter(
            |(_, data_id)| match (points_by_id.get(data_id), entries_by_id.get(data_id)) {
                (None, _) => {
                    absent += 1;
                    false
                }
                (Some(1), Some(1)) => true,
                _ => {
                    shared += 1;
                    false
                }
            },
        )
        .collect();
    if absent + shared > 0 {
        warn!(
            recorded,
            kept = kept.len(),
            absent,
            shared,
            "vector_map does not match the loaded graph; dropped mappings that the graph \
             does not hold (absent) or whose data ID is not unique (shared). Maintenance \
             embeds these entries again"
        );
    }
    kept
}

#[cfg(test)]
#[path = "data_ids_tests.rs"]
mod tests;
