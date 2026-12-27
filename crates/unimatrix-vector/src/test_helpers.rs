//! Reusable test infrastructure for unimatrix-vector and downstream crates.
//!
//! Available within this crate via `#[cfg(test)]` and to downstream crates
//! via the `test-support` feature flag.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use unimatrix_store::SqlxStore;
use unimatrix_store::pool_config::PoolConfig;

use crate::config::VectorConfig;
use crate::index::{SearchResult, VectorIndex};

/// A test VectorIndex backed by a temporary store.
///
/// Creates a fresh database and index on construction. Automatically
/// cleans up the temporary directory when dropped.
pub struct TestVectorIndex {
    _dir: tempfile::TempDir,
    dir_path: PathBuf,
    store: Arc<SqlxStore>,
    index: VectorIndex,
}

impl TestVectorIndex {
    /// Create a new test VectorIndex with default configuration.
    pub async fn new() -> Self {
        Self::with_config(VectorConfig::default()).await
    }

    /// Create a new test VectorIndex with custom configuration.
    pub async fn with_config(config: VectorConfig) -> Self {
        let dir = tempfile::TempDir::new().expect("failed to create temp dir");
        let dir_path = dir.path().to_path_buf();
        let db_path = dir.path().join("test.db");
        let store = Arc::new(
            SqlxStore::open(&db_path, PoolConfig::default())
                .await
                .expect("failed to open test store"),
        );
        let index = VectorIndex::new(store.clone(), config).expect("failed to create test index");

        TestVectorIndex {
            _dir: dir,
            dir_path,
            store,
            index,
        }
    }

    /// Get a reference to the VectorIndex.
    pub fn vi(&self) -> &VectorIndex {
        &self.index
    }

    /// Get the store (for VECTOR_MAP verification and entry insertion).
    pub fn store(&self) -> &Arc<SqlxStore> {
        &self.store
    }

    /// Get the temp directory path (for persistence tests).
    pub fn dir(&self) -> &Path {
        &self.dir_path
    }
}

/// Generate a random L2-normalized embedding of the given dimension.
///
/// Uses a deterministic-enough random source for test reproducibility.
/// The returned vector has unit length (L2 norm ~= 1.0).
pub fn random_normalized_embedding(dim: usize) -> Vec<f32> {
    use rand::Rng;
    let mut rng = rand::rng();

    // Generate random values in [-1, 1]
    let raw: Vec<f32> = (0..dim).map(|_| rng.random_range(-1.0..1.0)).collect();

    // L2-normalize
    let norm = raw.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm < f32::EPSILON {
        // Avoid zero vector: set first element to 1.0
        let mut v = vec![0.0f32; dim];
        if !v.is_empty() {
            v[0] = 1.0;
        }
        return v;
    }

    raw.iter().map(|x| x / norm).collect()
}

/// `count` random unit vectors, the same for the same `seed`.
pub fn seeded_unit_vectors(seed: u64, count: usize, dim: usize) -> Vec<Vec<f32>> {
    use rand::{Rng, SeedableRng};
    let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
    let mut unit_vector = || {
        let raw: Vec<f32> = (0..dim).map(|_| rng.random_range(-1.0..1.0)).collect();
        let norm = raw.iter().map(|x| x * x).sum::<f32>().sqrt();
        raw.iter().map(|x| x / norm).collect()
    };
    (0..count).map(|_| unit_vector()).collect()
}

/// Make a dumped index look as if a version before `hnsw_rs` 0.3.5 wrote it: loading it
/// flags the graph.
pub fn remove_graph_revision(dump_dir: &Path) {
    remove_metadata(dump_dir, &["graph_revision="]);
}

/// Make a dumped index look as if a version without checksums wrote it.
pub fn remove_checksums(dump_dir: &Path) {
    remove_metadata(dump_dir, &["graph_sha256=", "data_sha256="]);
}

fn remove_metadata(dump_dir: &Path, prefixes: &[&str]) {
    let meta = dump_dir.join("unimatrix-vector.meta");
    let content = std::fs::read_to_string(&meta).expect("read metadata");
    let (removed, kept): (Vec<&str>, Vec<&str>) = content
        .lines()
        .partition(|line| prefixes.iter().any(|prefix| line.starts_with(prefix)));
    assert_eq!(
        removed.len(),
        prefixes.len(),
        "{prefixes:?} not in {content}"
    );
    std::fs::write(&meta, kept.join("\n")).expect("write metadata");
}

/// The entries of `expected` that the index holds under the vector of another entry.
///
/// Entries that it does not hold are not listed: maintenance finds those by `contains()`.
pub fn wrong_entries(index: &VectorIndex, expected: &[(u64, Vec<f32>)]) -> Vec<u64> {
    let is_wrong = |(entry, vector): &&(u64, Vec<f32>)| {
        let hits = index.search(vector, 1, 200).expect("search");
        let nearest_is_other = hits
            .first()
            .is_some_and(|hit| hit.similarity > 0.999 && hit.entry_id != *entry);
        let held = index.contains(*entry);
        nearest_is_other || (held && index.get_embedding(*entry).as_ref() != Some(vector))
    };
    expected
        .iter()
        .filter(is_wrong)
        .map(|(entry, _)| *entry)
        .collect()
}

/// Holds back every graph rebuild in this process until it is dropped.
pub struct RebuildGate {
    _guard: std::sync::MutexGuard<'static, ()>,
}

pub fn hold_rebuild_gate() -> RebuildGate {
    RebuildGate {
        _guard: crate::graph_rebuild::lock_gate(),
    }
}

/// Assert that a specific entry_id appears in search results.
pub fn assert_search_contains(results: &[SearchResult], entry_id: u64) {
    assert!(
        results.iter().any(|r| r.entry_id == entry_id),
        "expected entry_id {entry_id} in results: {results:?}"
    );
}

/// Assert that a specific entry_id does NOT appear in search results.
pub fn assert_search_excludes(results: &[SearchResult], entry_id: u64) {
    assert!(
        !results.iter().any(|r| r.entry_id == entry_id),
        "expected entry_id {entry_id} to be ABSENT from results: {results:?}"
    );
}

/// Assert that results are sorted by similarity descending.
pub fn assert_results_sorted(results: &[SearchResult]) {
    for window in results.windows(2) {
        assert!(
            window[0].similarity >= window[1].similarity,
            "results not sorted descending: {} < {}",
            window[0].similarity,
            window[1].similarity
        );
    }
}

/// Insert `count` random normalized vectors into the index, returning entry IDs.
///
/// Creates store entries first (needed for VECTOR_MAP consistency),
/// then inserts random embeddings.
pub async fn seed_vectors(vi: &VectorIndex, store: &SqlxStore, count: usize) -> Vec<u64> {
    let dim = vi.config().dimension;
    let mut ids = Vec::with_capacity(count);

    for i in 0..count {
        let entry = unimatrix_store::NewEntry {
            title: format!("Vector entry {i}"),
            content: format!("Content for vector entry {i}"),
            topic: "test".to_string(),
            category: "vector".to_string(),
            tags: vec![],
            source: "test".to_string(),
            status: unimatrix_store::Status::Active,
            created_by: String::new(),
            feature_cycle: String::new(),
            trust_source: String::new(),
        };
        let entry_id = store
            .insert(entry)
            .await
            .expect("failed to insert store entry");

        let embedding = random_normalized_embedding(dim);
        vi.insert(entry_id, &embedding)
            .await
            .expect("failed to insert vector");

        ids.push(entry_id);
    }

    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_embedding_dimension() {
        for dim in [128, 384, 768] {
            let emb = random_normalized_embedding(dim);
            assert_eq!(emb.len(), dim);
        }
    }

    #[test]
    fn test_random_embedding_l2_normalized() {
        let emb = random_normalized_embedding(384);
        let norm_sq: f32 = emb.iter().map(|x| x * x).sum();
        assert!(
            (norm_sq - 1.0).abs() < 0.001,
            "expected L2 norm ~1.0, got sqrt({norm_sq})"
        );
    }

    #[test]
    fn test_random_embedding_not_all_zeros() {
        let emb = random_normalized_embedding(384);
        assert!(emb.iter().any(|&x| x != 0.0));
    }

    #[test]
    fn test_random_embeddings_different() {
        let emb1 = random_normalized_embedding(384);
        let emb2 = random_normalized_embedding(384);
        assert_ne!(emb1, emb2);
    }
}
