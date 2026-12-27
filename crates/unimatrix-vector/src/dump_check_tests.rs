//! Tests of `dump_check.rs`, declared there via `#[path]`. The damage corpus, which runs
//! through the server's boot function, is in `unimatrix-server/tests/vector_index_damage.rs`.

use std::path::PathBuf;
use std::sync::Arc;

use unimatrix_store::SqlxStore;

use super::*;
use crate::index::VectorIndex;
use crate::test_helpers::{remove_checksums, seeded_unit_vectors};

const DIM: usize = 16;

fn config() -> VectorConfig {
    VectorConfig {
        dimension: DIM,
        ..VectorConfig::default()
    }
}

fn check(dir: &Path, recompute: bool) -> Result<Checksums> {
    let config = config();
    let expected = Expected {
        config: &config,
        point_count: None,
        recompute,
    };
    check_files(
        &dir.join("unimatrix.hnsw.graph"),
        &dir.join("unimatrix.hnsw.data"),
        expected,
    )
}

struct Saved {
    dir: tempfile::TempDir,
    store: Arc<SqlxStore>,
    index: VectorIndex,
}

impl Saved {
    async fn new(count: usize) -> Self {
        let dir = tempfile::TempDir::new().unwrap();
        let store = SqlxStore::open(&dir.path().join("test.db"), Default::default()).await;
        let store = Arc::new(store.unwrap());
        let index = VectorIndex::new(Arc::clone(&store), config()).unwrap();
        for (id, vector) in (1..).zip(seeded_unit_vectors(1, count, DIM)) {
            index.insert(id, &vector).await.unwrap();
        }
        let saved = Saved { dir, store, index };
        saved.index.dump(&saved.files()).unwrap();
        saved
    }

    fn files(&self) -> PathBuf {
        self.dir.path().join("vector")
    }

    async fn load(&self) -> Result<VectorIndex> {
        VectorIndex::load(Arc::clone(&self.store), config(), &self.files()).await
    }

    /// Change the data file and expect an error that contains `reason`.
    fn assert_rejected(
        &self,
        file: &str,
        recompute: bool,
        reason: &str,
        change: impl Fn(&mut Vec<u8>),
    ) {
        let path = self.files().join(file);
        let original = std::fs::read(&path).unwrap();
        let mut bytes = original.clone();
        change(&mut bytes);
        std::fs::write(&path, bytes).unwrap();
        let error = check(&self.files(), recompute)
            .expect_err(reason)
            .to_string();
        assert!(error.contains(reason), "{error}");
        std::fs::write(&path, original).unwrap();
    }
}

#[tokio::test]
async fn test_good_dumps_are_accepted() {
    for count in [1, 2, 300] {
        let mut saved = Saved::new(count).await;
        for round in 0..3 {
            check(&saved.files(), true).unwrap_or_else(|e| panic!("{count}/{round}: {e}"));
            saved.index = saved.load().await.unwrap();
            assert_eq!(saved.index.point_count(), count);
            saved.index.dump(&saved.files()).unwrap();
        }
        let vectors = (1..).zip(seeded_unit_vectors(1, count, DIM)).collect();
        saved.index.compact(vectors).await.unwrap();
        saved.index.dump(&saved.files()).unwrap();
        check(&saved.files(), true).unwrap();
        saved.load().await.unwrap();
    }
}

#[test]
fn test_file_written_by_hnsw_033_is_accepted() {
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/graph-hnsw-0.3.3"
    );
    check(Path::new(fixture), true).unwrap();
}

/// Older versions saved such graphs; rejecting them would empty those indexes (GH #1118).
#[tokio::test]
async fn test_shared_point_ids_are_accepted() {
    let saved = Saved::new(5).await;
    let vector = &seeded_unit_vectors(2, 1, DIM)[0];
    saved.index.insert_hnsw_only(9, 2, vector).unwrap();
    saved.index.dump(&saved.files()).unwrap();
    check(&saved.files(), true).unwrap();
}

#[tokio::test]
async fn test_checksums_are_sha256_of_the_files() {
    let saved = Saved::new(5).await;
    let sums = check(&saved.files(), false).unwrap();
    for (file, sum) in [("graph", &sums.graph), ("data", &sums.data)] {
        let bytes = std::fs::read(saved.files().join(format!("unimatrix.hnsw.{file}"))).unwrap();
        assert_eq!(*sum, format!("{:x}", Sha256::digest(bytes)));
        let meta = std::fs::read_to_string(saved.files().join("unimatrix-vector.meta")).unwrap();
        assert!(meta.contains(&format!("{file}_sha256={sum}\n")), "{meta}");
    }
}

#[tokio::test]
async fn test_damage_is_rejected() {
    const GRAPH: &str = "unimatrix.hnsw.graph";
    const DATA: &str = "unimatrix.hnsw.data";
    // Offsets in the graph file: magic 4, mode 1, M 1, scale 8, layers 1, ef 8, points 8.
    const POINT_COUNT: usize = 23;
    let first_value = (DATA_HEADER_BYTES + VECTOR_HEADER_BYTES) as usize;
    let saved = Saved::new(20).await;
    let value = |x: f32| {
        move |bytes: &mut Vec<u8>| {
            bytes[first_value..first_value + 4].copy_from_slice(&x.to_ne_bytes());
        }
    };

    saved.assert_rejected(GRAPH, false, "format marker", |b| b[0] ^= 1);
    saved.assert_rejected(GRAPH, false, "truncated", |b| b.truncate(b.len() - 1));
    saved.assert_rejected(GRAPH, false, "truncated", Vec::clear);
    saved.assert_rejected(GRAPH, false, "after the end", |b| b.push(0));
    // A huge count must not be used to allocate.
    saved.assert_rejected(DATA, false, "size", |b| b.truncate(b.len() - 1));
    saved.assert_rejected(GRAPH, false, "size", |b| b[POINT_COUNT + 6] = 0x7f);
    saved.assert_rejected(DATA, false, "size", |b| b.push(0));
    saved.assert_rejected(DATA, false, "vector values", value(f32::NAN));
    saved.assert_rejected(DATA, false, "vector values", value(f32::INFINITY));
    saved.assert_rejected(DATA, false, "vector values", value(1.1));
    // Well formed, so that only the contents give it away: one flipped sign.
    saved.assert_rejected(DATA, true, "link distance", |b| b[first_value + 3] ^= 0x80);
    saved.assert_rejected(DATA, true, "vector values", |b| {
        b[first_value..first_value + 4 * DIM].fill(0);
    });
}

/// `hnsw_rs` would lose all points above layer 0 without an error.
#[tokio::test]
async fn test_entry_point_below_top_layer_is_rejected() {
    let saved = Saved::new(300).await;
    // The entry point ends the file: origin ID 8, layer 1, rank 4. Zeros name the first
    // point that was inserted, which has ID 0; it must be in layer 0 for this test.
    let graph = std::fs::read(saved.files().join("unimatrix.hnsw.graph")).unwrap();
    assert_ne!(graph[graph.len() - 5], 0, "precondition: several layers");
    for recompute in [false, true] {
        saved.assert_rejected(
            "unimatrix.hnsw.graph",
            recompute,
            "entry point layer",
            |b| {
                let start = b.len() - 13;
                b[start..].fill(0);
            },
        );
    }
}

#[tokio::test]
async fn test_load_compares_checksums() {
    let saved = Saved::new(20).await;
    let path = saved.files().join("unimatrix.hnsw.data");
    let mut bytes = std::fs::read(&path).unwrap();
    // The lowest bit of a vector value: only the checksum can reveal it.
    let position = (DATA_HEADER_BYTES + VECTOR_HEADER_BYTES) as usize;
    bytes[position] ^= 1;
    std::fs::write(&path, bytes).unwrap();
    check(&saved.files(), true).unwrap();

    let error = saved.load().await.err().expect("rejected").to_string();
    assert!(error.contains("do not match their checksums"), "{error}");
    remove_checksums(&saved.files());
    assert!(saved.load().await.unwrap().reembed_pending());
}

#[tokio::test]
async fn test_directory_in_place_of_a_file_is_rejected() {
    let saved = Saved::new(3).await;
    let path = saved.files().join("unimatrix.hnsw.graph");
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let error = check(&saved.files(), false).unwrap_err().to_string();
    assert!(error.contains("not a regular file"), "{error}");
}
