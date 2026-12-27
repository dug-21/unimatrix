//! Tests of `vector_boot.rs`, declared there via `#[path]`. The torn-dump fallback is
//! covered by `http_provision/boot_fallback_tests.rs`.

use std::time::Duration;

use unimatrix_store::PoolConfig;
use unimatrix_vector::test_helpers::{
    hold_rebuild_gate, remove_graph_revision, seeded_unit_vectors,
};

use super::*;

async fn open_store(dir: &Path) -> Arc<SqlxStore> {
    let store = SqlxStore::open(&dir.join("test.db"), PoolConfig::default()).await;
    Arc::new(store.expect("open store"))
}

#[tokio::test]
async fn test_open_vector_index_without_dump_is_empty() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_store(dir.path()).await;
    let vector_dir = dir.path().join("vector");
    for state in ["missing", "empty"] {
        let index = open_vector_index(&store, &vector_dir).await.unwrap();
        assert_eq!(index.point_count(), 0, "{state}");
        assert!(!index.needs_rebuild(), "{state}");
        assert!(!index.reembed_pending(), "{state}");
        std::fs::create_dir_all(&vector_dir).unwrap();
    }
}

/// Graph and data files without the metadata are a damaged index, not a new project. A crash
/// before the last rename of a first save leaves them (GH #1119).
#[tokio::test]
async fn test_open_vector_index_without_metadata_requests_reembed() {
    let dir = tempfile::TempDir::new().unwrap();
    let vector_dir = dir.path().join("vector");
    let store = open_store(dir.path()).await;
    let index = VectorIndex::new(Arc::clone(&store), VectorConfig::default()).unwrap();
    let vectors = seeded_unit_vectors(1, 4, index.config().dimension);
    for (id, vector) in (1..).zip(&vectors) {
        index.insert(id, vector).await.unwrap();
    }
    index.dump(&vector_dir).unwrap();
    std::fs::remove_file(vector_dir.join("unimatrix-vector.meta")).unwrap();

    let index = open_vector_index(&store, &vector_dir).await.unwrap();
    assert_eq!(index.point_count(), 0);
    assert!(index.reembed_pending());
}

/// The start does not wait for the rebuild: here it cannot run until the test allows it.
#[tokio::test]
async fn test_open_vector_index_returns_before_rebuild_ends() {
    let dir = tempfile::TempDir::new().unwrap();
    let vector_dir = dir.path().join("vector");
    let store = open_store(dir.path()).await;
    let index = VectorIndex::new(Arc::clone(&store), VectorConfig::default()).unwrap();
    let vectors = seeded_unit_vectors(1, 20, index.config().dimension);
    for (id, vector) in (1..).zip(&vectors) {
        index.insert(id, vector).await.unwrap();
    }
    index.dump(&vector_dir).unwrap();
    remove_graph_revision(&vector_dir);

    let gate = hold_rebuild_gate();
    let index = open_vector_index(&store, &vector_dir).await.unwrap();
    assert!(index.needs_rebuild(), "served before the rebuild");
    let hits = index.search(&vectors[6], 1, 32).unwrap();
    assert_eq!(hits[0].entry_id, 7);
    drop(gate);

    let rebuilt = async {
        while index.needs_rebuild() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), rebuilt)
        .await
        .expect("the rebuild was started and finishes");
    assert_eq!(index.point_count(), 20);
}
