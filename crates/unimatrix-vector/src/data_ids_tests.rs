//! Tests of `data_ids.rs`, declared there via `#[path]`: no crash puts an entry under the
//! vector of another (GH #1118). The scenario letters are those of the issue.

use std::path::PathBuf;

use super::*;
use crate::test_helpers::{remove_checksums, seeded_unit_vectors, wrong_entries};

const DIM: usize = 16;
const NONE: Vec<u64> = Vec::new();

fn config() -> VectorConfig {
    VectorConfig {
        dimension: DIM,
        ..VectorConfig::default()
    }
}

struct Project {
    dir: tempfile::TempDir,
    store: Arc<SqlxStore>,
    /// The vector that each entry must have.
    entries: Vec<(u64, Vec<f32>)>,
}

impl Project {
    async fn new(count: usize) -> Self {
        let dir = tempfile::TempDir::new().unwrap();
        let store = SqlxStore::open(&dir.path().join("test.db"), Default::default()).await;
        Project {
            dir,
            store: Arc::new(store.unwrap()),
            entries: (1..).zip(seeded_unit_vectors(31, count, DIM)).collect(),
        }
    }

    fn files(&self) -> PathBuf {
        self.dir.path().join("vector")
    }

    /// What a server start does: load, or start empty.
    async fn start(&self) -> VectorIndex {
        let store = Arc::clone(&self.store);
        match VectorIndex::load(store, config(), &self.files()).await {
            Ok(index) => index,
            Err(_) => self.start_empty().await,
        }
    }

    async fn start_empty(&self) -> VectorIndex {
        VectorIndex::empty_for_store(Arc::clone(&self.store), config(), &self.files())
            .await
            .unwrap()
    }

    async fn insert(&self, index: &VectorIndex, entries: std::ops::Range<usize>) {
        for (id, vector) in &self.entries[entries] {
            index.insert(*id, vector).await.unwrap();
        }
    }

    /// The heal pass, for the first `count` entries. Returns how many it embedded.
    async fn heal(&self, index: &VectorIndex, count: usize) -> usize {
        let mut healed = 0;
        for (id, vector) in &self.entries[..count] {
            if !index.contains(*id) {
                index.insert(*id, vector).await.unwrap();
                healed += 1;
            }
        }
        healed
    }

    /// Everything up to `count` is held under its own vector.
    async fn assert_complete(&self, index: &VectorIndex, count: usize) {
        self.heal(index, count).await;
        assert_eq!(wrong_entries(index, &self.entries), NONE);
        assert!(
            self.entries[..count]
                .iter()
                .all(|(id, _)| index.contains(*id))
        );

        // And also after a graceful restart.
        index.dump(&self.files()).unwrap();
        let index = self.start().await;
        assert_eq!(wrong_entries(&index, &self.entries), NONE);
        assert!(
            self.entries[..count]
                .iter()
                .all(|(id, _)| index.contains(*id))
        );
    }
}

#[tokio::test]
async fn test_a_crash_after_compaction() {
    let project = Project::new(200).await;
    let index = project.start_empty().await;
    project.insert(&index, 0..200).await;
    index.dump(&project.files()).unwrap();
    index.compact(project.entries[50..].to_vec()).await.unwrap();
    drop(index);

    let index = project.start().await;
    assert_eq!(wrong_entries(&index, &project.entries), NONE);
    assert!(project.entries.iter().all(|(id, _)| !index.contains(*id)));
    project.assert_complete(&index, 200).await;
}

#[tokio::test]
async fn test_b_crash_without_compaction() {
    let project = Project::new(140).await;
    let index = project.start_empty().await;
    project.insert(&index, 0..100).await;
    index.dump(&project.files()).unwrap();
    project.insert(&index, 100..120).await;
    drop(index);

    let index = project.start().await;
    project.insert(&index, 120..140).await;
    assert_eq!(wrong_entries(&index, &project.entries), NONE);
    assert_eq!(project.heal(&index, 140).await, 20);
    project.assert_complete(&index, 140).await;
}

#[tokio::test]
async fn test_c_start_with_empty_index() {
    let project = Project::new(120).await;
    let index = project.start_empty().await;
    project.insert(&index, 0..100).await;
    index.dump(&project.files()).unwrap();
    drop(index);
    std::fs::write(project.files().join("unimatrix.hnsw.graph"), b"damaged").unwrap();

    let index = project.start().await;
    assert_eq!(index.point_count(), 0);
    project.insert(&index, 100..120).await;
    assert_eq!(project.heal(&index, 120).await, 100);
    project.assert_complete(&index, 120).await;
}

#[tokio::test]
async fn test_d_crash_between_renames_of_a_dump() {
    for renamed in [&["graph"][..], &["graph", "data"]] {
        let project = Project::new(100).await;
        let index = project.start_empty().await;
        project.insert(&index, 0..100).await;
        index.dump(&project.files()).unwrap();
        // The same number of points in the same order, so that only the IDs differ.
        index.compact(project.entries.clone()).await.unwrap();
        let next = project.dir.path().join("next");
        index.dump(&next).unwrap();
        for file in renamed {
            let file = format!("unimatrix.hnsw.{file}");
            std::fs::rename(next.join(&file), project.files().join(&file)).unwrap();
        }
        drop(index);

        let store = Arc::clone(&project.store);
        let loaded = VectorIndex::load(store, config(), &project.files()).await;
        assert!(loaded.is_err(), "{renamed:?} renamed");
        let index = project.start().await;
        project.assert_complete(&index, 100).await;
    }
}

/// E: the process ends, or the caller is cancelled, after VECTOR_MAP was written and before
/// the graph was swapped.
#[tokio::test]
async fn test_e_compaction_cancelled_after_vector_map() {
    let project = Project::new(150).await;
    let index = project.start_empty().await;
    project.insert(&index, 0..150).await;
    let first = index.allocate_data_id();
    let mappings: Vec<(u64, u64)> = project
        .entries
        .iter()
        .zip(first + 1..)
        .map(|((entry, _), data_id)| (*entry, data_id))
        .collect();
    // `build_compacted` took these IDs, and `commit_compaction` wrote them.
    let compacted = index.build_compacted(&project.entries).unwrap();
    project.store.rewrite_vector_map(&mappings).await.unwrap();
    drop(compacted);
    index.dump(&project.files()).unwrap();
    drop(index);

    let index = project.start().await;
    assert_eq!(wrong_entries(&index, &project.entries), NONE);
    project.assert_complete(&index, 150).await;
}

/// An import numbers its entries while the files of the old index are still there.
#[tokio::test]
async fn test_import_killed_over_an_old_index() {
    let project = Project::new(80).await;
    let index = project.start_empty().await;
    project.insert(&index, 0..60).await;
    index.dump(&project.files()).unwrap();
    drop(index);
    project.store.rewrite_vector_map(&[]).await.unwrap();
    let import = project.start_empty().await;
    // Other entries first, so that reused numbers would mean other vectors.
    project.insert(&import, 40..80).await;
    drop(import);

    let index = project.start().await;
    assert_eq!(wrong_entries(&index, &project.entries), NONE);
    project.assert_complete(&index, 80).await;
}

/// What older versions left behind: two entries with one ID, and one ID with two points.
#[tokio::test]
async fn test_shared_ids_are_dropped_and_healed() {
    let project = Project::new(12).await;
    let index = project.start_empty().await;
    project.insert(&index, 0..10).await;
    // Entry 11 gets the data ID of entry 3; entry 5 gets a second point.
    let shared = project.store.get_vector_mapping(3).await.unwrap().unwrap();
    project.store.put_vector_mapping(11, shared).await.unwrap();
    let twice = project.store.get_vector_mapping(5).await.unwrap().unwrap();
    let other = &project.entries[11].1;
    index.insert_hnsw_only(5, twice, other).unwrap();
    index.dump(&project.files()).unwrap();
    drop(index);
    remove_checksums(&project.files());

    let index = project.start().await;
    assert_eq!(index.point_count(), 11, "the file itself is accepted");
    assert!(index.reembed_pending());
    let absent: Vec<u64> = (1..=11).filter(|id| !index.contains(*id)).collect();
    assert_eq!(absent, [3, 5, 11]);
    assert_eq!(project.heal(&index, 11).await, 3);
    let ids = project.store.iter_vector_mappings().await.unwrap();
    let distinct: std::collections::HashSet<u64> = ids.iter().map(|(_, id)| *id).collect();
    assert_eq!(distinct.len(), 11);
    assert_eq!(wrong_entries(&index, &project.entries[..11]), NONE);
}

/// An edited VECTOR_MAP row cannot make an empty start fail (GH #1182).
#[tokio::test]
async fn test_empty_start_ignores_out_of_range_ids() {
    let next_after = async |used: u64| {
        let project = Project::new(3).await;
        project.store.put_vector_mapping(1, 7).await.unwrap();
        project.store.put_vector_mapping(2, used).await.unwrap();
        let next = project.start_empty().await.next_data_id_value();
        if next < MAX_NEXT_DATA_ID {
            let index = project.start_empty().await;
            project.assert_complete(&index, 3).await;
        }
        next
    };
    assert_eq!(next_after(MAX_NEXT_DATA_ID - 1).await, MAX_NEXT_DATA_ID);
    for ignored in [MAX_NEXT_DATA_ID, MAX_DATA_ID, u64::MAX] {
        assert_eq!(next_after(ignored).await, 8, "{ignored}");
    }
}

#[test]
fn test_next_free_is_above_everything_in_range() {
    let next = |floor, used: &[u64]| next_free(floor, used.iter().copied());
    assert_eq!(next(0, &[]).unwrap(), 0);
    assert_eq!(next(5, &[2]).unwrap(), 5);
    assert_eq!(next(5, &[2, 9]).unwrap(), 10);
    assert_eq!(next(0, &[2, u64::MAX, MAX_DATA_ID + 1]).unwrap(), 3);
    assert_eq!(next(0, &[MAX_NEXT_DATA_ID - 1]).unwrap(), MAX_NEXT_DATA_ID);
    assert_eq!(next(MAX_NEXT_DATA_ID, &[]).unwrap(), MAX_NEXT_DATA_ID);
    assert!(next(0, &[MAX_NEXT_DATA_ID]).is_err());
    assert!(next(0, &[MAX_DATA_ID]).is_err());
}
