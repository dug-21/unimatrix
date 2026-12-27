//! Tests of `index_compaction.rs`, declared there via `#[path]`: an index is started with
//! `open_vector_index` and repaired by the maintenance tick (GH #1118, #1119).

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use unimatrix_core::{NewEntry, Status, Store};
use unimatrix_embed::EmbeddingProvider;
use unimatrix_vector::test_helpers::{
    remove_checksums, remove_graph_revision, seeded_unit_vectors, wrong_entries,
};

use super::*;
use crate::infra::embed_handle::EmbedServiceHandle;
use crate::infra::vector_boot::open_vector_index;
use crate::services::status::bugfix_444_tests::{
    make_inference_config_batch, make_status_service_with_embed, open_store, run_maintenance_simple,
};

/// A different unit vector for every text. Waits while the test has set `blocked`, and tells
/// with `waiting` that it does.
#[derive(Default)]
struct HashProvider {
    blocked: AtomicBool,
    waiting: AtomicBool,
}

impl EmbeddingProvider for HashProvider {
    fn embed(&self, text: &str) -> unimatrix_embed::Result<Vec<f32>> {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        Ok(seeded_unit_vectors(hasher.finish(), 1, 384).remove(0))
    }

    fn embed_batch(&self, texts: &[&str]) -> unimatrix_embed::Result<Vec<Vec<f32>>> {
        while self.blocked.load(Ordering::Acquire) {
            self.waiting.store(true, Ordering::Release);
            std::thread::sleep(Duration::from_millis(1));
        }
        texts.iter().map(|text| self.embed(text)).collect()
    }

    fn dimension(&self) -> usize {
        384
    }

    fn name(&self) -> &str {
        "hash"
    }
}

struct Project {
    dir: tempfile::TempDir,
    store: Arc<Store>,
    provider: Arc<HashProvider>,
}

impl Project {
    /// A project with `count` embedded entries and a saved index.
    async fn new(count: usize) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir).await;
        let project = Project {
            dir,
            store,
            provider: Arc::default(),
        };
        let index = project.start().await;
        project.store_entries(&index, count).await;
        index.dump(&project.files()).unwrap();
        project
    }

    fn files(&self) -> PathBuf {
        self.dir.path().join("vector")
    }

    fn metadata(&self) -> String {
        std::fs::read_to_string(self.files().join("unimatrix-vector.meta")).unwrap()
    }

    async fn start(&self) -> Arc<VectorIndex> {
        open_vector_index(&self.store, &self.files()).await.unwrap()
    }

    /// The vectors that the active entries must have.
    async fn expected(&self) -> Vec<(u64, Vec<f32>)> {
        let mut expected = Vec::new();
        for entry in self.store.load_active_entries_with_tags().await.unwrap() {
            expected.push((entry.id, self.expected_vector(entry.id).await));
        }
        expected
    }

    async fn store_entries(&self, index: &VectorIndex, count: usize) {
        for _ in 0..count {
            let n = self
                .store
                .load_active_entries_with_tags()
                .await
                .unwrap()
                .len();
            let entry = NewEntry {
                title: format!("entry {n}"),
                content: format!("content {n}"),
                topic: "test".to_string(),
                category: "convention".to_string(),
                tags: vec![],
                source: "test".to_string(),
                status: Status::Active,
                created_by: "test".to_string(),
                feature_cycle: "bugfix-1119".to_string(),
                trust_source: "agent".to_string(),
            };
            let id = self.store.insert(entry).await.unwrap();
            let expected = self.expected_vector(id).await;
            index.insert(id, &expected).await.unwrap();
            self.store.update_embedding_dim(id, 384).await.unwrap();
        }
    }

    async fn expected_vector(&self, id: u64) -> Vec<f32> {
        let entry = self.store.get(id).await.unwrap();
        let text = format!("{}: {}", entry.title, entry.content);
        let raw = self.provider.embed(&text).unwrap();
        let adapt = AdaptationService::new(unimatrix_adapt::AdaptConfig::default());
        let adapted = adapt.adapt_embedding(&raw, Some(&entry.category), Some(&entry.topic));
        unimatrix_embed::l2_normalized(&adapted)
    }

    async fn service(&self, index: &Arc<VectorIndex>) -> StatusService {
        let embed = EmbedServiceHandle::new();
        embed.set_ready_with_provider(self.provider.clone()).await;
        make_status_service_with_embed(&self.store, Arc::clone(index), embed)
    }

    async fn tick(&self, index: &Arc<VectorIndex>) {
        let service = self.service(index).await;
        run_maintenance_simple(&service, &self.store, &make_inference_config_batch(20)).await;
    }

    async fn assert_complete(&self, index: &VectorIndex, count: usize) {
        let expected = self.expected().await;
        assert_eq!(expected.len(), count);
        assert_eq!(wrong_entries(index, &expected), Vec::<u64>::new());
        assert!(expected.iter().all(|(id, _)| index.contains(*id)));
    }
}

/// The first tick restores a rejected index completely, not 20 entries, also if the server
/// was stopped before that tick. The result is on disk without a shutdown.
#[tokio::test]
async fn test_rejected_index_is_complete_after_first_tick() {
    for restart_first in [false, true] {
        let project = Project::new(50).await;
        let graph = project.files().join("unimatrix.hnsw.graph");
        let mut bytes = std::fs::read(&graph).unwrap();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        std::fs::write(&graph, bytes).unwrap();

        let mut index = project.start().await;
        assert_eq!(index.point_count(), 0);
        assert!(index.reembed_pending());
        if restart_first {
            index.save().unwrap();
            index = project.start().await;
            assert!(index.reembed_pending(), "saved with the empty index");
        }
        project.tick(&index).await;

        project.assert_complete(&index, 50).await;
        assert!(!index.reembed_pending());
        // The process is killed here.
        let index = project.start().await;
        project.assert_complete(&index, 50).await;
        assert!(!index.reembed_pending());
    }
}

/// An index that got wrong IDs from an older version (GH #1118 scenario A) looks valid. The
/// one re-embedding after the upgrade repairs it, also after an early shutdown.
#[tokio::test]
async fn test_older_index_is_reembedded_once() {
    let project = Project::new(30).await;
    // Shift every ID by one entry, which nothing in the files reveals.
    let mut mappings = project.store.iter_vector_mappings().await.unwrap();
    let ids: Vec<u64> = mappings.iter().map(|(_, id)| *id).collect();
    for (at, mapping) in mappings.iter_mut().enumerate() {
        mapping.1 = ids[(at + 1) % ids.len()];
    }
    project.store.rewrite_vector_map(&mappings).await.unwrap();
    remove_checksums(&project.files());

    let index = project.start().await;
    let expected = project.expected().await;
    assert_eq!(wrong_entries(&index, &expected).len(), 30);
    index.save().unwrap();
    assert!(project.metadata().contains("graph_sha256="));

    let index = project.start().await;
    project.tick(&index).await;
    project.assert_complete(&index, 30).await;
    let saved = project.metadata();
    assert!(!saved.contains("reembed_pending"), "{saved}");

    // Not again: the next tick leaves the files alone.
    project.tick(&project.start().await).await;
    assert_eq!(project.metadata(), saved);
}

/// The timeout of the tick must not cancel the compaction (GH #1118 scenario E).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_compaction_survives_cancelled_tick() {
    let project = Project::new(30).await;
    remove_checksums(&project.files());
    let index = project.start().await;

    project.provider.blocked.store(true, Ordering::Release);
    let service = project.service(&index).await;
    let tick = tokio::time::timeout(Duration::from_millis(300), service.compact_index());
    assert!(tick.await.is_err(), "still embedding");
    assert!(
        !service.compact_index().await,
        "no second compaction beside the first"
    );
    assert!(index.reembed_pending());
    project.provider.blocked.store(false, Ordering::Release);

    // The save is the last step.
    let saved = async {
        while !project.metadata().contains("graph_sha256=") {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), saved)
        .await
        .expect("the compaction goes on");
    assert!(!index.reembed_pending());
    project.assert_complete(&index, 30).await;
    project.assert_complete(&*project.start().await, 30).await;
}

/// A failed embedding changes nothing, and the next tick tries again.
#[tokio::test]
async fn test_unavailable_model_keeps_index_and_flag() {
    let project = Project::new(10).await;
    remove_checksums(&project.files());
    let index = project.start().await;
    let service = make_status_service_with_embed(
        &project.store,
        Arc::clone(&index),
        EmbedServiceHandle::new(),
    );
    run_maintenance_simple(&service, &project.store, &make_inference_config_batch(20)).await;
    assert!(index.reembed_pending());
    project.assert_complete(&index, 10).await;

    project.tick(&index).await;
    assert!(!index.reembed_pending());
    project.assert_complete(&index, 10).await;
}

/// Healing an entry whose recorded data ID also belongs to another entry takes a new ID.
#[tokio::test]
async fn test_heal_takes_new_data_ids() {
    let project = Project::new(10).await;
    let shared = project.store.get_vector_mapping(1).await.unwrap().unwrap();
    project.store.put_vector_mapping(2, shared).await.unwrap();
    let index = project.start().await;
    assert!(!index.contains(1) && !index.contains(2));
    assert!(!index.reembed_pending(), "only the heal pass runs");

    project.tick(&index).await;

    project.assert_complete(&index, 10).await;
    let mappings = project.store.iter_vector_mappings().await.unwrap();
    let distinct: HashSet<u64> = mappings.iter().map(|(_, id)| *id).collect();
    assert_eq!(distinct.len(), 10);
}

/// `context_status` shows an outdated graph (GH #1134).
#[tokio::test]
async fn test_status_report_shows_pending_rebuild() {
    let project = Project::new(5).await;
    remove_graph_revision(&project.files());
    let files = project.files();
    // Loading alone starts no rebuild.
    let load = VectorIndex::load(
        Arc::clone(&project.store),
        unimatrix_core::VectorConfig::default(),
        &files,
    );
    let index = Arc::new(load.await.unwrap());
    let service = project.service(&index).await;
    let rebuild = async || {
        let report = service.compute_report(None, None, false).await.unwrap();
        report.0.graph_rebuild
    };
    assert_eq!(rebuild().await, (true, None).into());
    index.rebuild_blocking();
    assert_eq!(rebuild().await, (false, None).into());
}

/// `context_status` shows why a rebuild failed (GH #1134).
#[tokio::test]
async fn test_status_report_shows_failed_rebuild() {
    let project = Project::new(5).await;
    let files = project.files();
    remove_graph_revision(&files);
    // Loading builds no graph, so this capacity panics only in the rebuild.
    let config = unimatrix_core::VectorConfig {
        max_elements: usize::MAX,
        ..Default::default()
    };
    let load = VectorIndex::load(Arc::clone(&project.store), config, &files);
    let index = Arc::new(load.await.unwrap());
    index.rebuild_blocking();

    let service = project.service(&index).await;
    let report = service.compute_report(None, None, false).await.unwrap().0;
    let error = "the rebuild panicked; see the server log".to_string();
    assert_eq!(report.graph_rebuild, (true, Some(error)).into());
}

/// A compaction that waits for the one of another project uses the entries that are active
/// when its turn comes (GH #1182).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn test_waiting_compaction_reads_current_entries() {
    let (first, second) = (Project::new(5).await, Project::new(10).await);
    remove_checksums(&second.files());
    let (first_index, second_index) = (first.start().await, second.start().await);

    first.provider.blocked.store(true, Ordering::Release);
    let first_service = first.service(&first_index).await;
    let running = tokio::spawn(async move { first_service.compact_index().await });
    let in_slot = async {
        while !first.provider.waiting.load(Ordering::Acquire) {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), in_slot)
        .await
        .expect("the first project is embedding");

    let second_service = second.service(&second_index).await;
    let mut waiting = tokio::spawn(async move { second_service.compact_index().await });
    let wait = tokio::time::timeout(Duration::from_millis(300), &mut waiting);
    assert!(wait.await.is_err(), "waits for the first project");
    second.store_entries(&second_index, 1).await;
    let quarantined = 3;
    second
        .store
        .update_status(quarantined, Status::Quarantined)
        .await
        .unwrap();

    first.provider.blocked.store(false, Ordering::Release);
    assert!(running.await.unwrap());
    assert!(waiting.await.unwrap());

    first.assert_complete(&first_index, 5).await;
    for index in [second_index, second.start().await] {
        second.assert_complete(&index, 10).await;
        assert!(!index.contains(quarantined));
        assert_eq!(index.point_count(), 10);
        assert!(!index.reembed_pending());
    }
}

/// If the entries cannot be read, the index stays as it is and is still marked.
#[tokio::test]
async fn test_unreadable_entries_fail_the_compaction() {
    let project = Project::new(5).await;
    remove_checksums(&project.files());
    let index = project.start().await;
    let service = project.service(&index).await;
    let rename = async |from: &str, to: &str| {
        sqlx::query(&format!("ALTER TABLE {from} RENAME TO {to}"))
            .execute(project.store.write_pool_server())
            .await
            .unwrap();
    };

    rename("entries", "entries_away").await;
    assert!(!service.compact_index().await);
    assert!(index.reembed_pending());
    assert_eq!(index.point_count(), 5);

    rename("entries_away", "entries").await;
    assert!(service.compact_index().await);
    assert!(!index.reembed_pending());
    project.assert_complete(&index, 5).await;
}
