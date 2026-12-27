//! Compaction step of the maintenance tick: embed all active entries again, replace the
//! graph, and save the index (GH #1118, #1119).

use std::sync::Arc;

use tokio::sync::Semaphore;
use unimatrix_adapt::AdaptationService;
use unimatrix_core::{EmbedAdapter, EmbedService, VectorIndex};
use unimatrix_store::SqlxStore;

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
    store: Arc<SqlxStore>,
    index: Arc<VectorIndex>,
    adapter: Arc<EmbedAdapter>,
    adapt_service: Arc<AdaptationService>,
    pool: Arc<RayonPool>,
}

impl StatusService {
    /// Rebuild the index from the active entries and save it. Returns whether that happened.
    ///
    /// The work runs in its own task: the tick has a timeout, and a compaction dropped after
    /// it wrote VECTOR_MAP would leave the graph without valid mappings. If the tick ends
    /// first, the task goes on, and later ticks do not start a second one.
    pub(super) async fn compact_index(&self) -> bool {
        let Ok(adapter) = self.embed_service.get_adapter().await else {
            tracing::debug!("graph compaction: embed adapter unavailable, skipping");
            return false;
        };
        let Some(permit) = self.vector_index.start_compaction() else {
            tracing::info!("graph compaction: the previous one is still running");
            return false;
        };
        let job = Job {
            store: Arc::clone(&self.store),
            index: Arc::clone(&self.vector_index),
            adapter,
            adapt_service: Arc::clone(&self.adapt_service),
            pool: Arc::clone(&self.rayon_pool),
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
        // Read only now: a waiting job would keep every text in memory, embed entries that are
        // no longer active, and drop the vectors of those stored meanwhile (GH #1182).
        let active = self
            .store
            .load_active_entries_with_tags()
            .await
            .map_err(|e| format!("reading the active entries failed: {e}"))?;
        // `texts` holds title and content, in the order of `entries`.
        let (entries, texts): (Vec<Input>, Vec<(String, String)>) = active
            .into_iter()
            .map(|entry| {
                let input = Input {
                    id: entry.id,
                    category: entry.category,
                    topic: entry.topic,
                };
                (input, (entry.title, entry.content))
            })
            .unzip();
        let points = entries.len();
        tracing::info!(points, "graph compaction: embedding all active entries");

        let index = Arc::clone(&self.index);
        let pool = Arc::clone(&self.pool);
        let compacted = pool
            .spawn(move || {
                let raw = self
                    .adapter
                    .embed_entries(&texts)
                    .map_err(|e| format!("re-embedding failed: {e}"))?;
                if raw.len() != entries.len() {
                    return Err("re-embedding returned a wrong number of vectors".to_string());
                }
                let embeddings: Vec<(u64, Vec<f32>)> = entries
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
