//! Every entry of a 1,000-point graph can be found (bugfix-1099, ADRs #6159 and #6170).
//!
//! One large graph instead of many small ones: `hnsw_rs` 0.3.5 draws levels from a fixed
//! seed, so repeated builds of the same data are one sample. Versions before 0.3.5 fail
//! every vector set. Never exempt an entry to turn a red run green.

use std::collections::HashSet;

use crate::error::Result;
use crate::index::SearchResult;
use crate::test_helpers::{TestVectorIndex, seeded_unit_vectors};

const POINTS: usize = 1_000;
const QUERIES: usize = 10;

fn count_missing(expected: &[u64], hits: Result<Vec<SearchResult>>) -> usize {
    let found: HashSet<u64> = hits.unwrap().iter().map(|hit| hit.entry_id).collect();
    expected.iter().filter(|id| !found.contains(id)).count()
}

/// Search from [`QUERIES`] random vectors for all points, through both search functions.
async fn check_reachability(seed: u64) {
    let tvi = TestVectorIndex::new().await;
    let index = tvi.vi();
    let vectors = seeded_unit_vectors(seed, POINTS + QUERIES, index.config().dimension);
    let (points, queries) = vectors.split_at(POINTS);
    let entries: Vec<u64> = (1..=POINTS as u64).collect();
    for (&entry, vector) in entries.iter().zip(points) {
        index
            .insert_hnsw_only(entry, index.allocate_data_id(), vector)
            .unwrap();
    }

    let (mut searched, mut filtered) = (0, 0);
    for query in queries {
        searched += count_missing(&entries, index.search(query, POINTS, POINTS));
        let hits = index.search_filtered(query, POINTS, POINTS, &entries);
        filtered += count_missing(&entries, hits);
    }
    assert_eq!(
        (searched, filtered),
        (0, 0),
        "vector set {seed}: lookups lost by (search, search_filtered) of {}; see #1099",
        POINTS * QUERIES
    );
}

#[tokio::test]
async fn test_all_1000_points_reachable_vector_set_1() {
    check_reachability(1).await;
}

#[tokio::test]
async fn test_all_1000_points_reachable_vector_set_2() {
    check_reachability(2).await;
}

#[tokio::test]
async fn test_all_1000_points_reachable_vector_set_3() {
    check_reachability(3).await;
}
