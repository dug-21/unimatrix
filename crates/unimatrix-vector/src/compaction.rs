//! Replaces the graph with one built from new embeddings of all active entries.
//!
//! A compaction removes stale points. It is also the repair for an index that can hold
//! wrong vectors, and then runs because of [`VectorIndex::reembed_pending`].

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use crate::error::Result;
use crate::index::{GraphState, HnswGraph, IdMap, VectorIndex, new_graph};

/// A graph that [`VectorIndex::commit_compaction`] puts in use.
pub struct CompactedGraph {
    hnsw: HnswGraph,
    /// Pairs of `(entry_id, data_id)`.
    mappings: Vec<(u64, u64)>,
}

/// Lets its holder run the only compaction of an index. Released when dropped.
pub struct CompactionPermit(Arc<VectorIndex>);

impl Drop for CompactionPermit {
    fn drop(&mut self) {
        self.0.compacting.store(false, Ordering::Release);
    }
}

impl VectorIndex {
    /// Whether every entry still has to be embedded again, by the next compaction.
    ///
    /// Set when the saved files were damaged, or came from a version without checksums: they
    /// can hold damage or wrong IDs (GH #1118) that nothing reveals. `dump` saves the flag
    /// with the index, so it survives a restart. Only a compaction clears it. A graph rebuild
    /// does not, because it copies the vectors and IDs.
    pub fn reembed_pending(&self) -> bool {
        self.graph_read().reembed_pending
    }

    /// Set [`VectorIndex::reembed_pending`].
    pub fn request_reembed(&self) {
        self.graph_write().reembed_pending = true;
    }

    /// Set the directory that [`VectorIndex::save`] writes to. Only the first call counts.
    pub fn set_save_dir(&self, dir: &Path) {
        self.save_dir.get_or_init(|| dir.to_path_buf());
    }

    /// Dump the index to its directory. Does nothing if it has none.
    pub fn save(&self) -> Result<()> {
        match self.save_dir.get() {
            Some(dir) => self.dump(dir),
            None => Ok(()),
        }
    }

    /// Claim the compaction of this index. `None` while another one runs.
    pub fn start_compaction(self: &Arc<Self>) -> Option<CompactionPermit> {
        let running = self.compacting.swap(true, Ordering::AcqRel);
        (!running).then(|| CompactionPermit(Arc::clone(self)))
    }

    /// Rebuild the HNSW graph from the provided active entry embeddings,
    /// eliminating stale routing nodes. Uses build-new-then-swap (ADR-004).
    ///
    /// The caller obtains embeddings via the embed service and passes pre-computed pairs.
    /// The same as [`VectorIndex::build_compacted`] and [`VectorIndex::commit_compaction`].
    pub async fn compact(&self, embeddings: Vec<(u64, Vec<f32>)>) -> Result<()> {
        let compacted = self.build_compacted(&embeddings)?;
        self.commit_compaction(compacted).await
    }

    /// Build the new graph under new data IDs: numbering from 0 again would let a graph file
    /// saved before the compaction match the new VECTOR_MAP (GH #1118).
    ///
    /// Takes seconds for large indexes. Changes nothing but the next data ID.
    pub fn build_compacted(&self, embeddings: &[(u64, Vec<f32>)]) -> Result<CompactedGraph> {
        for (_, embedding) in embeddings {
            self.validate_vector(embedding)?;
        }
        let hnsw = new_graph(self.config());
        let mut mappings = Vec::with_capacity(embeddings.len());
        for (entry_id, embedding) in embeddings {
            let data_id = self.allocate_data_id();
            hnsw.insert_slice((embedding, data_id as usize));
            mappings.push((*entry_id, data_id));
        }
        Ok(CompactedGraph { hnsw, mappings })
    }

    /// Write VECTOR_MAP in one transaction, then swap graph and IdMap. If the write fails,
    /// the old graph stays in use.
    ///
    /// The caller must drive this to its end: if it is cancelled between the write and the
    /// swap, the mappings in the store do not match the graph until the next compaction.
    pub async fn commit_compaction(&self, compacted: CompactedGraph) -> Result<()> {
        let CompactedGraph { hnsw, mappings } = compacted;
        self.store().rewrite_vector_map(&mappings).await?;

        let id_map = IdMap::from_mappings(&mappings);
        let replaced = {
            let mut graph = self.graph_write();
            *self.id_map_write() = id_map;
            // The new state is not flagged, so a rebuild of the replaced graph discards its
            // result.
            std::mem::replace(&mut *graph, GraphState::current(hnsw))
        };
        // Free the old graph after the write lock is released.
        drop(replaced);
        Ok(())
    }
}
