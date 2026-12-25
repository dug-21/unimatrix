//! crt-005: vector compaction tests of `index.rs`, declared there via `#[path]`.

use super::*;
use crate::test_helpers::{TestVectorIndex, random_normalized_embedding, seed_vectors};

// IT-C3-01: Compact eliminates stale nodes
#[tokio::test]
async fn test_compact_eliminates_stale_nodes() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    // Insert 10 entries via normal path (creates store entries + vectors)
    let ids = seed_vectors(tvi.vi(), tvi.store(), 10).await;

    // Create stale nodes: re-embed 3 entries (old data_ids become stale)
    for &id in &ids[0..3] {
        let new_emb = random_normalized_embedding(dim);
        tvi.vi().insert(id, &new_emb).await.unwrap();
    }
    assert!(
        tvi.vi().stale_count() > 0,
        "should have stale nodes after reembedding"
    );

    // Collect current embeddings for all 10 entries
    let embeddings: Vec<(u64, Vec<f32>)> = ids
        .iter()
        .map(|&id| (id, random_normalized_embedding(dim)))
        .collect();

    // Compact
    tvi.vi().compact(embeddings).await.unwrap();

    assert_eq!(
        tvi.vi().stale_count(),
        0,
        "stale_count should be 0 after compact"
    );
    assert_eq!(
        tvi.vi().point_count(),
        10,
        "point_count should equal active entries"
    );
}

// IT-C3-02: Search results consistent before and after compaction.
// Fixed GH#288: increased dataset from 5 → 60 entries. With only 5 points,
// HNSW layer assignments vary enough after compact() to change the result set
// ~1/3 of runs. At 60 points the graph is dense enough that results are stable.
// Assertion relaxed to ≥4/5 recall to absorb any residual approximation drift.
#[tokio::test]
async fn test_compact_search_consistency() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    // Insert 60 entries — large enough for HNSW to give stable results
    let mut embeddings: Vec<(u64, Vec<f32>)> = Vec::new();
    for i in 0..60 {
        let entry = unimatrix_store::NewEntry {
            title: format!("Entry {i}"),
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
        let entry_id = tvi.store().insert(entry).await.unwrap();
        let emb = random_normalized_embedding(dim);
        tvi.vi().insert(entry_id, &emb).await.unwrap();
        embeddings.push((entry_id, emb));
    }

    // Search before compaction (ef=64 for thorough graph traversal)
    let query = embeddings[0].1.clone();
    let results_before = tvi.vi().search(&query, 5, 64).unwrap();
    let ids_before: HashSet<u64> = results_before.iter().map(|r| r.entry_id).collect();

    // Compact with same embeddings
    tvi.vi().compact(embeddings.clone()).await.unwrap();

    // Search after compaction
    let results_after = tvi.vi().search(&query, 5, 64).unwrap();
    let ids_after: HashSet<u64> = results_after.iter().map(|r| r.entry_id).collect();

    // Require ≥4/5 recall: compact() rebuilds the graph from the same
    // embeddings so true nearest neighbours don't change, but HNSW is an
    // approximate index and may occasionally route differently.
    let overlap = ids_before.intersection(&ids_after).count();
    assert!(
        overlap >= 4,
        "expected ≥4/5 results to match after compaction (got {overlap}/5): \
         before={ids_before:?} after={ids_after:?}"
    );
}

// IT-C3-03: VECTOR_MAP updated after compaction
#[tokio::test]
async fn test_compact_vector_map_updated() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    let ids = seed_vectors(tvi.vi(), tvi.store(), 5).await;

    // Compact
    let embeddings: Vec<(u64, Vec<f32>)> = ids
        .iter()
        .map(|&id| (id, random_normalized_embedding(dim)))
        .collect();
    tvi.vi().compact(embeddings).await.unwrap();

    // Verify VECTOR_MAP has sequential data_ids
    for (idx, &entry_id) in ids.iter().enumerate() {
        let data_id = tvi.store().get_vector_mapping(entry_id).await.unwrap();
        assert_eq!(
            data_id,
            Some(idx as u64),
            "data_id should be sequential starting from 0"
        );
    }
}

// IT-C3-04: point_count equals active entries after compaction
#[tokio::test]
async fn test_compact_point_count() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    // Insert 10, create 5 stale
    let ids = seed_vectors(tvi.vi(), tvi.store(), 10).await;
    for &id in &ids[0..5] {
        tvi.vi()
            .insert(id, &random_normalized_embedding(dim))
            .await
            .unwrap();
    }
    // point_count includes stale nodes
    assert!(tvi.vi().point_count() > 10);

    // Compact with 10 active entries
    let embeddings: Vec<(u64, Vec<f32>)> = ids
        .iter()
        .map(|&id| (id, random_normalized_embedding(dim)))
        .collect();
    tvi.vi().compact(embeddings).await.unwrap();

    assert_eq!(tvi.vi().point_count(), 10);
}

// IT-C3-05: Compact failure leaves old index intact
#[tokio::test]
async fn test_compact_failure_preserves_old_index() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    let ids = seed_vectors(tvi.vi(), tvi.store(), 5).await;
    let old_stale = tvi.vi().stale_count();

    // Attempt compact with wrong dimension -- should fail
    let bad_embeddings: Vec<(u64, Vec<f32>)> = ids
        .iter()
        .map(|&id| (id, vec![0.0f32; 128])) // wrong dimension
        .collect();
    let result = tvi.vi().compact(bad_embeddings).await;
    assert!(result.is_err(), "compact with wrong dimension should fail");

    // Old index should still work
    assert_eq!(
        tvi.vi().stale_count(),
        old_stale,
        "stale_count unchanged after failed compact"
    );
    let query = random_normalized_embedding(dim);
    let results = tvi.vi().search(&query, 5, 32).unwrap();
    assert!(
        !results.is_empty(),
        "search should still work after failed compact"
    );
}

// IT-C3-06: Insert after compact works correctly
#[tokio::test]
async fn test_insert_after_compact() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    let ids = seed_vectors(tvi.vi(), tvi.store(), 5).await;

    // Compact
    let embeddings: Vec<(u64, Vec<f32>)> = ids
        .iter()
        .map(|&id| (id, random_normalized_embedding(dim)))
        .collect();
    tvi.vi().compact(embeddings).await.unwrap();

    // Insert 3 new entries
    let new_ids = seed_vectors(tvi.vi(), tvi.store(), 3).await;

    assert_eq!(
        tvi.vi().point_count(),
        8,
        "should have 5 + 3 = 8 after compact then insert"
    );

    // All entries findable
    for &id in &ids {
        assert!(
            tvi.vi().contains(id),
            "original entry {id} should still be present"
        );
    }
    for &id in &new_ids {
        assert!(tvi.vi().contains(id), "new entry {id} should be present");
    }
}

// IT-C3-07: Compact with empty embeddings
#[tokio::test]
async fn test_compact_empty_embeddings() {
    let tvi = TestVectorIndex::new().await;

    seed_vectors(tvi.vi(), tvi.store(), 5).await;

    // Compact with empty vec
    tvi.vi().compact(Vec::new()).await.unwrap();

    assert_eq!(tvi.vi().stale_count(), 0);
    assert_eq!(tvi.vi().point_count(), 0);
}

// IT-C3-08: Compact with zero stale nodes (harmless rebuild)
#[tokio::test]
async fn test_compact_no_stale_nodes() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    // Insert entries with known embeddings
    let mut embeddings: Vec<(u64, Vec<f32>)> = Vec::new();
    for i in 0..5 {
        let entry = unimatrix_store::NewEntry {
            title: format!("Entry {i}"),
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
        let entry_id = tvi.store().insert(entry).await.unwrap();
        let emb = random_normalized_embedding(dim);
        tvi.vi().insert(entry_id, &emb).await.unwrap();
        embeddings.push((entry_id, emb.clone()));
    }

    assert_eq!(tvi.vi().stale_count(), 0, "no stale nodes before compact");

    // Compact with same embeddings
    tvi.vi().compact(embeddings.clone()).await.unwrap();

    assert_eq!(tvi.vi().stale_count(), 0);
    assert_eq!(tvi.vi().point_count(), 5);

    // Search still works
    let results = tvi.vi().search(&embeddings[0].1, 5, 32).unwrap();
    assert!(!results.is_empty());
}

// IT-C3-12: Similarity scores within epsilon after compaction
#[tokio::test]
async fn test_compact_similarity_scores_stable() {
    let tvi = TestVectorIndex::new().await;
    let dim = 384;

    // Insert entries with known embeddings
    let mut embeddings: Vec<(u64, Vec<f32>)> = Vec::new();
    for i in 0..5 {
        let entry = unimatrix_store::NewEntry {
            title: format!("Sim entry {i}"),
            content: format!("Sim content {i}"),
            topic: "test".to_string(),
            category: "vector".to_string(),
            tags: vec![],
            source: "test".to_string(),
            status: unimatrix_store::Status::Active,
            created_by: String::new(),
            feature_cycle: String::new(),
            trust_source: String::new(),
        };
        let entry_id = tvi.store().insert(entry).await.unwrap();
        let emb = random_normalized_embedding(dim);
        tvi.vi().insert(entry_id, &emb).await.unwrap();
        embeddings.push((entry_id, emb));
    }

    // Search before
    let query = embeddings[0].1.clone();
    let results_before = tvi.vi().search(&query, 5, 32).unwrap();

    // Compact with same embeddings
    tvi.vi().compact(embeddings.clone()).await.unwrap();

    // Search after
    let results_after = tvi.vi().search(&query, 5, 32).unwrap();

    // Similarity scores should be very close (HNSW is approximate)
    // Compare top result similarity -- with same embeddings, should be nearly identical
    if !results_before.is_empty() && !results_after.is_empty() {
        let top_before = results_before[0].similarity;
        let top_after = results_after[0].similarity;
        assert!(
            (top_before - top_after).abs() < 0.01,
            "top similarity should be stable: before={top_before}, after={top_after}"
        );
    }
}
