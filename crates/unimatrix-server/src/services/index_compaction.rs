//! Compaction step of the maintenance tick: embed all active entries again, replace the
//! graph, and save the index (GH #1118, #1119).

use std::sync::Arc;

use tokio::sync::Semaphore;
use unimatrix_adapt::AdaptationService;
use unimatrix_core::{EmbedAdapter, EmbedService, VectorIndex};
use unimatrix_store::EntryRecord;

use super::StatusService;
use crate::infra::rayon_pool::RayonPool;

/// One compaction at a time per process, so that extra memory and embedding load are set by
/// the largest project and not by their number. After an upgrade every project needs one.
static COMPACTION_SLOT: Semaphore = Semaphore::const_new(1);

/// What is needed of an entry to embed it.
struct Input {
    id: u64,
    category: String,
    topic: String,
}

struct Job {
    index: Arc<VectorIndex>,
    adapter: Arc<EmbedAdapter>,
    adapt_service: Arc<AdaptationService>,
    pool: Arc<RayonPool>,
    entries: Vec<Input>,
    /// Title and content, in the order of `entries`.
    texts: Vec<(String, String)>,
}

impl StatusService {
    /// Rebuild the index from `active_entries` and save it. Returns whether that happened.
    ///
    /// The work runs in its own task: the tick has a timeout, and a compaction dropped after
    /// it wrote VECTOR_MAP would leave the graph without valid mappings. If the tick ends
    /// first, the task goes on, and later ticks do not start a second one.
    pub(super) async fn compact_index(&self, active_entries: &[EntryRecord]) -> bool {
        let Ok(adapter) = self.embed_service.get_adapter().await else {
            tracing::debug!("graph compaction: embed adapter unavailable, skipping");
            return false;
        };
        let Some(permit) = self.vector_index.start_compaction() else {
            tracing::info!("graph compaction: the previous one is still running");
            return false;
        };
        let job = Job {
            index: Arc::clone(&self.vector_index),
            adapter,
            adapt_service: Arc::clone(&self.adapt_service),
            pool: Arc::clone(&self.rayon_pool),
            entries: active_entries
                .iter()
                .map(|entry| Input {
                    id: entry.id,
                    category: entry.category.clone(),
                    topic: entry.topic.clone(),
                })
                .collect(),
            texts: active_entries
                .iter()
                .map(|entry| (entry.title.clone(), entry.content.clone()))
                .collect(),
        };
        let task = tokio::spawn(async move {
            let _permit = permit;
            let result = job.run().await;
            if let Err(error) = &result {
                tracing::warn!(error, "graph compaction failed");
            }
            result.is_ok()
        });
        task.await.unwrap_or_else(|error| {
            tracing::warn!(%error, "graph compaction task ended early");
            false
        })
    }
}

impl Job {
    async fn run(self) -> Result<(), String> {
        let _slot = COMPACTION_SLOT.acquire().await.map_err(|e| e.to_string())?;
        let start = std::time::Instant::now();
        let points = self.entries.len();
        tracing::info!(points, "graph compaction: embedding all active entries");

        let index = Arc::clone(&self.index);
        let pool = Arc::clone(&self.pool);
        let compacted = pool
            .spawn(move || {
                let raw = self
                    .adapter
                    .embed_entries(&self.texts)
                    .map_err(|e| format!("re-embedding failed: {e}"))?;
                if raw.len() != self.entries.len() {
                    return Err("re-embedding returned a wrong number of vectors".to_string());
                }
                let embeddings: Vec<(u64, Vec<f32>)> = self
                    .entries
                    .iter()
                    .zip(raw)
                    .map(|(entry, raw)| {
                        let adapted = self.adapt_service.adapt_embedding(
                            &raw,
                            Some(&entry.category),
                            Some(&entry.topic),
                        );
                        (entry.id, unimatrix_embed::l2_normalized(&adapted))
                    })
                    .collect();
                self.index
                    .build_compacted(&embeddings)
                    .map_err(|e| e.to_string())
            })
            .await
            .map_err(|e| e.to_string())??;
        index
            .commit_compaction(compacted)
            .await
            .map_err(|e| e.to_string())?;

        // Until this is done, a crash would leave old files whose IDs are all outdated. The
        // compaction itself has succeeded: a failure here is repaired by the next save.
        match pool.spawn(move || index.save()).await {
            Ok(Ok(())) => {}
            Ok(Err(error)) => tracing::warn!(%error, "compacted index not saved"),
            Err(error) => tracing::warn!(%error, "compacted index not saved"),
        }
        tracing::info!(points, elapsed = ?start.elapsed(), "graph compaction complete");
        Ok(())
    }
}

#[cfg(test)]
#[path = "index_compaction_tests.rs"]
mod tests;
