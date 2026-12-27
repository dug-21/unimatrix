//! Tests of `persistence.rs`, declared there via `#[path]`.

use super::*;
use crate::test_helpers::{
    TestVectorIndex, random_normalized_embedding, remove_checksums, remove_graph_revision,
    seed_vectors, seeded_unit_vectors,
};

// -- AC-09: Dump Produces Index Files --

#[tokio::test]
async fn test_dump_creates_files() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 50).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    assert!(dump_dir.join("unimatrix.hnsw.graph").exists());
    assert!(dump_dir.join("unimatrix.hnsw.data").exists());
    assert!(dump_dir.join("unimatrix-vector.meta").exists());
}

#[tokio::test]
async fn test_dump_metadata_content() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    let meta = std::fs::read_to_string(dump_dir.join("unimatrix-vector.meta")).unwrap();
    assert!(meta.contains("basename=unimatrix"));
    assert!(meta.contains("point_count=10"));
    assert!(meta.contains("dimension=384"));
    assert!(meta.contains("next_data_id=10"));
}

#[tokio::test]
async fn test_dump_empty_index() {
    let tvi = TestVectorIndex::new().await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();
    assert!(dump_dir.join("unimatrix-vector.meta").exists());
}

#[tokio::test]
async fn test_load_after_empty_dump() {
    let tvi = TestVectorIndex::new().await;
    let dump_dir = tvi.dir().join("index");

    // Dump an empty index (writes .meta but no graph/data files)
    tvi.vi().dump(&dump_dir).unwrap();
    assert!(dump_dir.join("unimatrix-vector.meta").exists());
    assert!(!dump_dir.join("unimatrix.hnsw.graph").exists());
    assert!(!dump_dir.join("unimatrix.hnsw.data").exists());

    // Load should succeed — returns a fresh empty index
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();
    assert_eq!(loaded.point_count(), 0);
}

// -- GH-824: Atomic dump crash-safety --

/// After a normal non-empty dump, the published set uses the EXACT final
/// filenames and leaves no sibling `.tmp` artifacts — the published dir is
/// internally self-consistent (meta + graph + data, no stragglers).
#[tokio::test]
async fn test_dump_atomic_no_temp_artifacts() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 20).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    // Exact final names present.
    assert!(dump_dir.join("unimatrix.hnsw.graph").exists());
    assert!(dump_dir.join("unimatrix.hnsw.data").exists());
    assert!(dump_dir.join("unimatrix-vector.meta").exists());

    // No leftover temp siblings.
    for entry in std::fs::read_dir(&dump_dir).unwrap() {
        let name = entry.unwrap().file_name();
        let name = name.to_string_lossy();
        assert!(
            !name.ends_with(".tmp"),
            "atomic dump left a temp artifact: {name}"
        );
    }
}

/// An empty (meta-only) dump that follows a prior NON-EMPTY dump must remove
/// the stale `.hnsw.graph` / `.hnsw.data` so a `point_count=0` meta never
/// sits beside an orphan graph (F3). The published set must always be
/// self-consistent: a non-zero meta implies present graph+data; a zero meta
/// implies neither.
#[tokio::test]
async fn test_empty_dump_removes_stale_graph_data() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 15).await;
    let dump_dir = tvi.dir().join("index");

    // First: a non-empty dump leaves graph + data on disk.
    tvi.vi().dump(&dump_dir).unwrap();
    assert!(dump_dir.join("unimatrix.hnsw.graph").exists());
    assert!(dump_dir.join("unimatrix.hnsw.data").exists());

    // Now dump a fresh EMPTY index into the same dir.
    let empty = VectorIndex::new(tvi.store().clone(), VectorConfig::default()).unwrap();
    empty.dump(&dump_dir).unwrap();

    // Meta now claims zero points...
    let meta = std::fs::read_to_string(dump_dir.join("unimatrix-vector.meta")).unwrap();
    assert!(meta.contains("point_count=0"));
    // ...and the stale graph/data are gone — no orphan beside the empty meta.
    assert!(!dump_dir.join("unimatrix.hnsw.graph").exists());
    assert!(!dump_dir.join("unimatrix.hnsw.data").exists());

    // Self-consistency: load must succeed and return an empty index, not Err.
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();
    assert_eq!(loaded.point_count(), 0);
}

/// Crash-safety contract: an interrupted dump (we simulate the failure
/// window by aborting BEFORE the meta is published) never leaves a meta
/// overclaiming a missing/torn graph. With temp+rename the meta is the LAST
/// thing published, so a crash before it leaves the prior good meta in place
/// — the on-disk set load() observes is always self-consistent.
#[tokio::test]
async fn test_interrupted_dump_keeps_prior_consistent_set() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 12).await;
    let dump_dir = tvi.dir().join("index");

    // A first, complete dump — the "prior good" published set.
    tvi.vi().dump(&dump_dir).unwrap();
    let prior_meta = std::fs::read_to_string(dump_dir.join("unimatrix-vector.meta")).unwrap();
    assert!(prior_meta.contains("point_count=12"));

    // Simulate a crash mid-dump: a NEW staged graph temp exists but the meta
    // was never republished. The published meta still describes the prior set.
    std::fs::write(dump_dir.join(".unimatrix.hnsw.graph.tmp"), b"torn").unwrap();

    // load() reads only the PUBLISHED names and must see the prior consistent
    // set — it must NOT pick up the torn temp, and must NOT Err.
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();
    assert_eq!(loaded.point_count(), 12);

    // The published meta still matches the prior good dump.
    let meta_now = std::fs::read_to_string(dump_dir.join("unimatrix-vector.meta")).unwrap();
    assert_eq!(meta_now, prior_meta);
}

// -- AC-10: Load Restores Index --

#[tokio::test]
async fn test_load_round_trip() {
    let tvi = TestVectorIndex::new().await;
    let _ids = seed_vectors(tvi.vi(), tvi.store(), 50).await;

    // Record search results
    let queries: Vec<Vec<f32>> = (0..5).map(|_| random_normalized_embedding(384)).collect();
    let original_results: Vec<Vec<_>> = queries
        .iter()
        .map(|q| tvi.vi().search(q, 10, 32).unwrap())
        .collect();

    // Dump
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    // Load
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    // Verify same results
    for (query, original) in queries.iter().zip(original_results.iter()) {
        let loaded_results = loaded.search(query, 10, 32).unwrap();
        assert_eq!(loaded_results.len(), original.len());
        for (o, l) in original.iter().zip(loaded_results.iter()) {
            assert_eq!(o.entry_id, l.entry_id);
            assert!(
                (o.similarity - l.similarity).abs() < 0.01,
                "similarity mismatch: {} vs {}",
                o.similarity,
                l.similarity
            );
        }
    }
}

#[tokio::test]
async fn test_load_point_count_matches() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 100).await;
    let original_count = tvi.vi().point_count();

    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();
    assert_eq!(loaded.point_count(), original_count);
}

#[tokio::test]
async fn test_load_idmap_consistent() {
    let tvi = TestVectorIndex::new().await;
    let ids = seed_vectors(tvi.vi(), tvi.store(), 100).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    for id in &ids {
        assert!(loaded.contains(*id));
        assert!(tvi.store().get_vector_mapping(*id).await.unwrap().is_some());
    }
}

// -- R-04: Additional Persistence Scenarios --

#[tokio::test]
async fn test_load_missing_meta_file() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    std::fs::remove_file(dump_dir.join("unimatrix-vector.meta")).unwrap();

    let result = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert!(matches!(result, Err(VectorError::Persistence(_))));
}

#[tokio::test]
async fn test_load_missing_graph_file() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    std::fs::remove_file(dump_dir.join("unimatrix.hnsw.graph")).unwrap();

    let result = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert!(matches!(result, Err(VectorError::Persistence(_))));
}

#[tokio::test]
async fn test_load_missing_data_file() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    std::fs::remove_file(dump_dir.join("unimatrix.hnsw.data")).unwrap();

    let result = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert!(matches!(result, Err(VectorError::Persistence(_))));
}

#[tokio::test]
async fn test_load_nonexistent_directory() {
    let tvi = TestVectorIndex::new().await;
    let dump_dir = tvi.dir().join("does_not_exist");

    let result = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert!(matches!(result, Err(VectorError::Persistence(_))));
}

#[tokio::test]
async fn test_load_empty_directory() {
    let tvi = TestVectorIndex::new().await;
    let dump_dir = tvi.dir().join("empty_index");
    std::fs::create_dir_all(&dump_dir).unwrap();

    let result = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert!(matches!(result, Err(VectorError::Persistence(_))));
}

#[tokio::test]
async fn test_load_dimension_mismatch() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 5).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    let wrong_config = VectorConfig {
        dimension: 768,
        ..VectorConfig::default()
    };
    let result = VectorIndex::load(tvi.store().clone(), wrong_config, &dump_dir).await;
    assert!(matches!(result, Err(VectorError::Persistence(_))));
}

#[tokio::test]
async fn test_multi_cycle_dump_load() {
    let tvi = TestVectorIndex::new().await;
    // Cycle 1: insert + dump + load
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    // Cycle 2: insert more + dump + load
    for i in 0..10 {
        let entry = unimatrix_store::NewEntry {
            title: format!("Cycle2 {i}"),
            content: format!("Content {i}"),
            topic: "test".to_string(),
            category: "cycle2".to_string(),
            tags: vec![],
            source: "test".to_string(),
            status: unimatrix_store::Status::Active,
            created_by: String::new(),
            feature_cycle: String::new(),
            trust_source: String::new(),
        };
        let eid = tvi.store().insert(entry).await.unwrap();
        loaded
            .insert(eid, &random_normalized_embedding(384))
            .await
            .unwrap();
    }

    loaded.dump(&dump_dir).unwrap();
    let loaded2 = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    assert_eq!(loaded2.point_count(), 20);
}

// -- AC-18: IdMap Consistent After Full Lifecycle --

#[tokio::test]
async fn test_idmap_consistency_full_lifecycle() {
    let tvi = TestVectorIndex::new().await;
    let ids = seed_vectors(tvi.vi(), tvi.store(), 100).await;

    // Verify before dump
    for id in &ids {
        assert!(tvi.vi().contains(*id));
        assert!(tvi.store().get_vector_mapping(*id).await.unwrap().is_some());
    }

    // Dump and load
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    // Verify after load
    for id in &ids {
        assert!(loaded.contains(*id));
    }

    // Re-embed 10 entries
    for &id in ids.iter().take(10) {
        loaded
            .insert(id, &random_normalized_embedding(384))
            .await
            .unwrap();
    }

    // Verify after re-embed
    for id in &ids {
        assert!(loaded.contains(*id));
    }
}

// -- GH#972: Graph under-counts VECTOR_MAP (DB-only copy) --

/// A DB-only copy (unimatrix.db without the HNSW index dir) leaves `vector_map`
/// recording more mappings than the loaded graph holds. `load` must filter the
/// rebuilt IdMap to graph-present data_ids so `contains()` is truthful: FALSE for
/// graph-absent entries (letting the capped self-heal repopulate them) and TRUE
/// for retained ones. This is the missing "graph-under-counts-DB" test.
///
/// N1 GUARD: 200 seeded points make it near-certain (~1-(15/16)^200) that several
/// land at level >= 1. Those points live ONLY in points_by_layer[L], not layer 0.
/// Asserting ALL 200 are retained proves the load enumeration walks every layer —
/// a layer-0-only scan would drop the level>=1 points and wrongly report them absent.
#[tokio::test]
async fn test_load_graph_undercounts_vector_map_filters_absent_entries() {
    let tvi = TestVectorIndex::new().await;

    // Seed 200 vectors: writes HNSW points (data_ids 0..199) AND vector_map rows.
    let present_ids = seed_vectors(tvi.vi(), tvi.store(), 200).await;

    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    // Simulate the DB-only copy: vector_map gains rows whose data_ids were never
    // written to the dumped graph (graph holds only the 200 seeded points).
    // point_count in meta is 200 (>= 1) — NOT the empty-first-boot short-circuit.
    let absent_ids: Vec<u64> = (10_001..=10_005).collect();
    for (i, &eid) in absent_ids.iter().enumerate() {
        // data_ids 1000+ are guaranteed absent from the 0..199 graph.
        tvi.store()
            .put_vector_mapping(eid, 1000 + i as u64)
            .await
            .unwrap();
    }

    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    // Graph-present entries (including any assigned level >= 1) are RETAINED.
    for &id in &present_ids {
        assert!(
            loaded.contains(id),
            "graph-present entry {id} must be retained (N1: layer-0-only scan would drop level>=1 points)"
        );
    }

    // Graph-absent entries are DROPPED — contains() is now truthfully false, so
    // the capped self-heal (status.rs Sub-case B, keyed off !contains) can repopulate.
    for &id in &absent_ids {
        assert!(
            !loaded.contains(id),
            "graph-absent entry {id} must be dropped so contains() no longer lies"
        );
    }
}

/// Retained (graph-present) points stay searchable after a load that dropped
/// graph-absent mappings, and a graph-absent entry can never surface in search.
#[tokio::test]
async fn test_load_graph_undercounts_retained_points_searchable() {
    let tvi = TestVectorIndex::new().await;

    // Manual seed so embeddings are retained for self-search verification.
    let mut embeddings: Vec<Vec<f32>> = Vec::new();
    let mut present_ids: Vec<u64> = Vec::new();
    for i in 0..50 {
        let entry = unimatrix_store::NewEntry {
            title: format!("Undercount entry {i}"),
            content: format!("Content {i}"),
            topic: "test".to_string(),
            category: "vector".to_string(),
            tags: vec![],
            source: "test".to_string(),
            status: unimatrix_store::Status::Active,
            created_by: String::new(),
            feature_cycle: String::new(),
            trust_source: String::new(),
        };
        let eid = tvi.store().insert(entry).await.unwrap();
        let emb = random_normalized_embedding(384);
        tvi.vi().insert(eid, &emb).await.unwrap();
        embeddings.push(emb);
        present_ids.push(eid);
    }

    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();

    // Inject a graph-absent mapping (DB-only-copy divergence).
    let absent_id = 20_000u64;
    tvi.store()
        .put_vector_mapping(absent_id, 5000)
        .await
        .unwrap();

    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir)
        .await
        .unwrap();

    // Every retained point is still searchable — self-search returns its entry,
    // and the graph-absent entry never surfaces (it has no graph point).
    for (emb, &id) in embeddings.iter().zip(present_ids.iter()) {
        let results = loaded.search(emb, 1, 32).unwrap();
        assert_eq!(
            results[0].entry_id, id,
            "retained entry {id} must remain searchable after load"
        );
        assert!(
            results.iter().all(|r| r.entry_id != absent_id),
            "graph-absent entry {absent_id} must never surface in search"
        );
    }

    assert!(!loaded.contains(absent_id));
}

// -- IR-03: New Index with Existing VECTOR_MAP --

#[tokio::test]
async fn test_new_index_with_existing_vector_map() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;

    // Create fresh index with same store
    let new_vi = VectorIndex::new(tvi.store().clone(), VectorConfig::default()).unwrap();
    assert_eq!(new_vi.point_count(), 0);
    assert!(!new_vi.contains(1));

    // VECTOR_MAP still has old entries
    assert!(tvi.store().get_vector_mapping(1).await.unwrap().is_some());
}

// -- GH #1119: re-embedding of files that cannot be trusted --

/// The flag of an older file outlives a shutdown before the first maintenance tick, which
/// writes checksums, and a graph rebuild. Only a compaction clears it.
#[tokio::test]
async fn test_reembed_pending_survives_dump_until_compaction() {
    let tvi = TestVectorIndex::new().await;
    let vectors = seeded_unit_vectors(41, 20, 384);
    let entries: Vec<(u64, Vec<f32>)> = (1..).zip(vectors).collect();
    for (id, vector) in &entries {
        tvi.vi().insert(*id, vector).await.unwrap();
    }
    let dump_dir = tvi.dir().join("index");
    let load = async || {
        let store = tvi.store().clone();
        let index = VectorIndex::load(store, VectorConfig::default(), &dump_dir).await;
        Arc::new(index.unwrap())
    };
    tvi.vi().dump(&dump_dir).unwrap();
    assert!(!load().await.reembed_pending(), "written with checksums");
    remove_checksums(&dump_dir);
    remove_graph_revision(&dump_dir);

    for _ in 0..2 {
        let index = load().await;
        assert!(index.reembed_pending());
        index.rebuild_blocking();
        assert!(!index.needs_rebuild());
        index.dump(&dump_dir).unwrap();
        let meta = std::fs::read_to_string(dump_dir.join("unimatrix-vector.meta")).unwrap();
        assert!(meta.contains("graph_sha256="), "{meta}");
    }

    let index = load().await;
    index.compact(entries).await.unwrap();
    assert!(!index.reembed_pending());
    index.dump(&dump_dir).unwrap();
    assert!(!load().await.reembed_pending());
}

/// The same for an index that started empty because its files were rejected.
#[tokio::test]
async fn test_reembed_pending_survives_empty_dump() {
    let tvi = TestVectorIndex::new().await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().request_reembed();
    tvi.vi().dump(&dump_dir).unwrap();

    let load = || VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir);
    let index = load().await.unwrap();
    assert!(index.reembed_pending());
    // Some entries are healed before the next shutdown.
    index
        .insert(1, &random_normalized_embedding(384))
        .await
        .unwrap();
    index.dump(&dump_dir).unwrap();
    assert!(load().await.unwrap().reembed_pending());
}

/// Maintenance saves after a compaction while a shutdown saves too.
#[tokio::test]
async fn test_concurrent_dumps_publish_a_complete_set() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 30).await;
    let dump_dir = tvi.dir().join("index");
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..5 {
                    tvi.vi().dump(&dump_dir).unwrap();
                }
            });
        }
    });
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert_eq!(loaded.unwrap().point_count(), 30);
    assert_eq!(std::fs::read_dir(&dump_dir).unwrap().count(), 3);
}

#[tokio::test]
async fn test_rejected_dump_keeps_previous_files() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();
    // `insert` would reject this vector.
    let too_long = vec![1.0f32; 384];
    let graph = crate::index::new_graph(tvi.vi().config());
    graph.insert_slice((&too_long, 0));
    tvi.vi().graph_write().hnsw = graph;

    assert!(tvi.vi().dump(&dump_dir).is_err());

    assert_eq!(std::fs::read_dir(&dump_dir).unwrap().count(), 3);
    let loaded = VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir).await;
    assert_eq!(loaded.unwrap().point_count(), 10);
}

/// Saves before GH #826 could add a number to the file names.
#[tokio::test]
async fn test_load_numbered_basename() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();
    for file in ["graph", "data"] {
        std::fs::rename(
            dump_dir.join(format!("unimatrix.hnsw.{file}")),
            dump_dir.join(format!("unimatrix-1234.hnsw.{file}")),
        )
        .unwrap();
    }
    let meta_path = dump_dir.join("unimatrix-vector.meta");
    let meta = std::fs::read_to_string(&meta_path).unwrap();
    let load = || VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir);

    let numbered = meta.replace("basename=unimatrix", "basename=unimatrix-1234");
    std::fs::write(&meta_path, numbered).unwrap();
    assert_eq!(load().await.unwrap().point_count(), 10);
    let outside = meta.replace("basename=unimatrix", "basename=../index/unimatrix-1234");
    std::fs::write(&meta_path, outside).unwrap();
    assert!(load().await.is_err());
}

// -- GH #1182: failed saves --

fn file_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

const PUBLISHED: [&str; 3] = [
    "unimatrix-vector.meta",
    "unimatrix.hnsw.data",
    "unimatrix.hnsw.graph",
];

/// `hnsw_rs` never overwrites the files of a loaded index: it picks a new name each time.
#[tokio::test]
async fn test_failed_dumps_leave_no_temp_files() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 10).await;
    let dump_dir = tvi.dir().join("index");
    tvi.vi().dump(&dump_dir).unwrap();
    let load = || VectorIndex::load(tvi.store().clone(), VectorConfig::default(), &dump_dir);
    let loaded = load().await.unwrap();

    // A directory in the place of a staged file makes the first rename fail.
    let obstacle = dump_dir.join(".unimatrix.hnsw.graph.tmp");
    std::fs::create_dir(&obstacle).unwrap();
    for index in [tvi.vi(), &loaded] {
        for _ in 0..3 {
            assert!(index.dump(&dump_dir).is_err());
            let mut expected = vec![".unimatrix.hnsw.graph.tmp"];
            expected.extend(PUBLISHED);
            assert_eq!(file_names(&dump_dir), expected);
        }
    }
    assert_eq!(load().await.unwrap().point_count(), 10);

    std::fs::remove_dir(&obstacle).unwrap();
    loaded.dump(&dump_dir).unwrap();
    assert_eq!(file_names(&dump_dir), PUBLISHED);
}

/// Leftovers of a killed save are removed by the next one, also by an empty one. Everything
/// else stays, whether the save succeeds or fails.
#[tokio::test]
async fn test_dump_removes_only_exact_temp_names() {
    let leftovers = [
        ".unimatrix.hnsw.graph.tmp",
        ".unimatrix.hnsw.data.tmp",
        ".unimatrix-vector.meta.tmp",
        ".unimatrix.tmp.hnsw.graph",
        ".unimatrix.tmp.hnsw.data",
        ".unimatrix.tmp-42.hnsw.graph",
        ".unimatrix.tmp-42.hnsw.data",
    ];
    let unrelated = [
        ".unimatrix.tmp",
        ".unimatrix.tmp-.hnsw.data",
        ".unimatrix.tmp-4x.hnsw.data",
        ".unimatrix.tmp-42.hnsw.data.bak",
        ".unimatrix.tmp2.hnsw.graph",
        "unimatrix-7.hnsw.data",
        "unimatrix-7.hnsw.graph",
    ];
    let tvi = TestVectorIndex::new().await;
    let dump_dir = tvi.dir().join("index");
    let empty = VectorIndex::new(tvi.store().clone(), VectorConfig::default()).unwrap();
    let write = |names: &[&str]| {
        for name in names {
            std::fs::write(dump_dir.join(name), name).unwrap();
        }
    };
    let assert_unrelated = || {
        for name in unrelated {
            let content = std::fs::read_to_string(dump_dir.join(name)).unwrap();
            assert_eq!(content, name);
        }
    };
    std::fs::create_dir(&dump_dir).unwrap();
    write(&unrelated);

    write(&leftovers);
    empty.dump(&dump_dir).unwrap();
    assert_unrelated();
    assert_eq!(file_names(&dump_dir).len(), unrelated.len() + 1);

    seed_vectors(tvi.vi(), tvi.store(), 5).await;
    write(&leftovers);
    tvi.vi().dump(&dump_dir).unwrap();
    assert_unrelated();
    assert_eq!(file_names(&dump_dir).len(), unrelated.len() + 3);

    let published = || PUBLISHED.map(|name| std::fs::read(dump_dir.join(name)).unwrap());
    let before = published();
    write(&leftovers[1..]);
    std::fs::create_dir(dump_dir.join(leftovers[0])).unwrap();
    assert!(tvi.vi().dump(&dump_dir).is_err());
    assert_unrelated();
    assert!(published() == before, "published files changed");
    assert_eq!(file_names(&dump_dir).len(), unrelated.len() + 4);
}

/// `hnsw_rs` panics when it cannot open a file. A directory in its place has that effect for
/// every user, root included.
#[tokio::test]
async fn test_dump_returns_err_when_files_cannot_be_opened() {
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 5).await;
    let dump_dir = tvi.dir().join("index");
    for (obstacle, reason) in [
        (".unimatrix-vector.meta.tmp", "metadata temp"),
        (".unimatrix.tmp.hnsw.graph", "panicked"),
    ] {
        let obstacle = dump_dir.join(obstacle);
        std::fs::create_dir_all(&obstacle).unwrap();
        let error = tvi.vi().dump(&dump_dir).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
        assert_eq!(file_names(&dump_dir).len(), 1);
        std::fs::remove_dir(&obstacle).unwrap();
    }
    tvi.vi().dump(&dump_dir).unwrap();
    assert_eq!(file_names(&dump_dir), PUBLISHED);
}

#[cfg(unix)]
#[tokio::test]
async fn test_dump_into_unwritable_directory_returns_err() {
    use std::os::unix::fs::PermissionsExt;
    let tvi = TestVectorIndex::new().await;
    seed_vectors(tvi.vi(), tvi.store(), 5).await;
    let dump_dir = tvi.dir().join("index");
    std::fs::create_dir(&dump_dir).unwrap();
    let set_mode = |mode| {
        std::fs::set_permissions(&dump_dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o555);
    // Root may write anyway; then the save has to work.
    let probe = dump_dir.join("probe");
    let writable = std::fs::write(&probe, b"").is_ok();
    if writable {
        std::fs::remove_file(&probe).unwrap();
    }
    let result = tvi.vi().dump(&dump_dir);
    set_mode(0o755);

    assert_eq!(result.is_ok(), writable, "{result:?}");
    let expected: &[&str] = if writable { &PUBLISHED } else { &[] };
    assert_eq!(file_names(&dump_dir), expected);
}
