//! Tests of `graph_rebuild.rs`, declared there via `#[path]`.

use std::path::{Path, PathBuf};

use unimatrix_store::SqlxStore;
use unimatrix_store::pool_config::PoolConfig;

use super::*;
use crate::config::VectorConfig;
use crate::test_helpers::{hold_rebuild_gate, remove_graph_revision, seeded_unit_vectors};

const DIM: usize = 16;
const META: &str = "unimatrix-vector.meta";

fn config() -> VectorConfig {
    VectorConfig {
        dimension: DIM,
        ..VectorConfig::default()
    }
}

async fn open_store(dir: &Path) -> Arc<SqlxStore> {
    let store = SqlxStore::open(&dir.join("test.db"), PoolConfig::default()).await;
    Arc::new(store.expect("open store"))
}

/// A loaded index of `vectors` (entry `i` holds vector `i`) that is flagged as old.
struct Flagged {
    index: Arc<VectorIndex>,
    dir: tempfile::TempDir,
}

impl Flagged {
    async fn new(vectors: &[Vec<f32>]) -> Self {
        let dir = tempfile::TempDir::new().unwrap();
        let store = open_store(dir.path()).await;
        let index = VectorIndex::new(Arc::clone(&store), config()).unwrap();
        for (id, vector) in (0..).zip(vectors) {
            index.insert(id, vector).await.unwrap();
        }
        let dump = dir.path().join("vector");
        index.dump(&dump).unwrap();
        remove_graph_revision(&dump);
        let index = VectorIndex::load(store, config(), &dump).await.unwrap();
        assert!(index.needs_rebuild());
        Flagged {
            index: Arc::new(index),
            dir,
        }
    }

    fn dump(&self, name: &str) -> PathBuf {
        let dir = self.dir.path().join(name);
        self.index.dump(&dir).unwrap();
        dir
    }
}

fn has_marker(dump: &Path) -> bool {
    let meta = std::fs::read_to_string(dump.join(META)).unwrap();
    meta.lines().any(|line| line == "graph_revision=1")
}

/// The entries of `expected` that a search over the whole index does not return.
fn missing(index: &VectorIndex, query: &[f32], expected: &[u64]) -> Vec<u64> {
    let n = index.point_count();
    let hits = index.search(query, n, n).unwrap();
    let found: HashSet<u64> = hits.iter().map(|hit| hit.entry_id).collect();
    let lost = expected.iter().filter(|id| !found.contains(id));
    lost.copied().collect()
}

/// The first half of a rebuild: everything up to the swap.
fn build_replacement(index: &VectorIndex) -> (HnswGraph, HashSet<PointId>) {
    let copied = index.copy_graph().unwrap().expect("flagged");
    let rebuilt = new_graph(index.config());
    for (data_id, vector) in &copied.points {
        rebuilt.insert_slice((vector, *data_id));
    }
    (rebuilt, copied.seen)
}

/// `tests/fixtures/graph-hnsw-0.3.3` was written by `hnsw_rs` 0.3.3: 40 points of 16
/// dimensions with data IDs 10 to 49. Searches from 38 of the 40 points miss data ID 47 even
/// when they ask for every point. 0.3.5 cannot make such a file. The generator inserted
/// random unit vectors into a graph with the default parameters, and repeated that until
/// one point was lost.
#[tokio::test]
async fn test_rebuild_finds_entry_lost_by_hnsw_033() {
    const LOST_ENTRY: u64 = 147;
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/graph-hnsw-0.3.3"
    );
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_store(dir.path()).await;
    let entries: Vec<u64> = (110..150).collect();
    for &entry in &entries {
        store.put_vector_mapping(entry, entry - 100).await.unwrap();
    }
    let index = VectorIndex::load(Arc::clone(&store), config(), Path::new(fixture))
        .await
        .unwrap();
    let index = Arc::new(index);

    let vectors: Vec<Vec<f32>> = entries
        .iter()
        .map(|&entry| index.get_embedding(entry).unwrap())
        .collect();
    assert!(index.needs_rebuild());
    let losing: Vec<Vec<u64>> = vectors
        .iter()
        .map(|query| missing(&index, query, &entries))
        .filter(|lost| !lost.is_empty())
        .collect();
    assert_eq!(losing, vec![vec![LOST_ENTRY]; 38]);

    index.rebuild_blocking();

    assert!(!index.needs_rebuild());
    for query in &vectors {
        assert_eq!(missing(&index, query, &entries), Vec::<u64>::new());
        let filtered = index.search_filtered(query, 40, 40, &entries).unwrap();
        assert_eq!(filtered.len(), 40);
    }
    // Same IDs, same vectors, same mapping in memory and in the database.
    assert_eq!(index.point_count(), 40);
    assert_eq!(index.stale_count(), 0);
    assert_eq!(index.next_data_id_value(), 60);
    for (&entry, vector) in entries.iter().zip(&vectors) {
        assert_eq!(index.get_embedding(entry).as_ref(), Some(vector));
        let mapped = store.get_vector_mapping(entry).await.unwrap();
        assert_eq!(mapped, Some(entry - 100));
    }

    // The repaired graph is saved with the marker, so the next start does not rebuild it.
    let dump = dir.path().join("vector");
    index.dump(&dump).unwrap();
    let reloaded = VectorIndex::load(store, config(), &dump).await.unwrap();
    assert!(!reloaded.needs_rebuild());
    assert_eq!(missing(&reloaded, &vectors[0], &entries), Vec::<u64>::new());
}

#[tokio::test]
async fn test_unreadable_revision_is_flagged_and_current_is_not() {
    let vectors = seeded_unit_vectors(1, 5, DIM);
    let old = Flagged::new(&vectors).await;
    old.index.rebuild_blocking();
    let dump = old.dump("current");
    let store = open_store(old.dir.path()).await;
    let load = async || {
        let index = VectorIndex::load(Arc::clone(&store), config(), &dump).await;
        index.unwrap().needs_rebuild()
    };
    assert!(!load().await);

    let meta = std::fs::read_to_string(dump.join(META)).unwrap();
    for (value, flagged) in [("0", true), ("x", true), ("", true), ("2", false)] {
        let changed = meta.replace("graph_revision=1", &format!("graph_revision={value}"));
        std::fs::write(dump.join(META), changed).unwrap();
        assert_eq!(load().await, flagged, "graph_revision={value}");
    }
}

#[tokio::test]
async fn test_insert_during_rebuild_survives() {
    let vectors = seeded_unit_vectors(2, 33, DIM);
    let flagged = Flagged::new(&vectors[..30]).await;
    let index = &flagged.index;

    let (rebuilt, seen) = build_replacement(index);
    index.insert(30, &vectors[30]).await.unwrap();
    // A re-embedded entry: its old point must stay invisible.
    index.insert(3, &vectors[31]).await.unwrap();
    // Halfway through an insert, the point is in the graph but not yet in the ID map.
    let data_id = index.allocate_data_id();
    index
        .graph_write()
        .hnsw
        .insert_slice((&vectors[32], data_id as usize));

    assert_eq!(index.swap_graph(rebuilt, seen).unwrap(), Outcome::Swapped);

    assert!(!index.needs_rebuild());
    assert_eq!(index.point_count(), 33);
    assert_eq!(index.get_embedding(3).unwrap(), vectors[31]);
    let all: Vec<u64> = (0..31).collect();
    for query in &vectors {
        assert_eq!(missing(index, query, &all), Vec::<u64>::new());
    }
    let graph = index.graph_read();
    let ids = graph.hnsw.get_point_indexation().into_iter();
    assert!(
        ids.map(|p| p.get_origin_id() as u64)
            .any(|id| id == data_id)
    );
}

#[tokio::test]
async fn test_compaction_during_rebuild_wins() {
    let vectors = seeded_unit_vectors(3, 30, DIM);
    let flagged = Flagged::new(&vectors).await;
    let index = &flagged.index;

    let (rebuilt, seen) = build_replacement(index);
    let kept: Vec<(u64, Vec<f32>)> = (20..).zip(vectors[20..].iter().cloned()).collect();
    index.compact(kept.clone()).await.unwrap();
    assert!(!index.needs_rebuild(), "compaction builds a new graph");

    assert_eq!(index.swap_graph(rebuilt, seen).unwrap(), Outcome::NotNeeded);

    assert_eq!(index.point_count(), 10);
    for (entry, vector) in &kept {
        let hits = index.search(vector, 1, 32).unwrap();
        assert_eq!(hits[0].entry_id, *entry);
    }
}

#[tokio::test]
async fn test_dump_writes_marker_only_after_swap() {
    let flagged = Flagged::new(&seeded_unit_vectors(4, 20, DIM)).await;

    let (rebuilt, seen) = build_replacement(&flagged.index);
    assert!(!has_marker(&flagged.dump("during")));

    flagged
        .index
        .set_rebuild_error("earlier failure".to_string());
    flagged.index.swap_graph(rebuilt, seen).unwrap();
    assert_eq!(flagged.index.rebuild_status(), (false, None));
    assert!(has_marker(&flagged.dump("after")));
}

#[tokio::test]
async fn test_bad_vector_keeps_old_graph() {
    let vectors = seeded_unit_vectors(5, 20, DIM);
    let mut not_finite = vectors[0].clone();
    not_finite[3] = f32::NAN;
    for bad in [not_finite, vectors[0][..DIM - 1].to_vec()] {
        let flagged = Flagged::new(&vectors).await;
        let index = &flagged.index;
        {
            // `insert` would reject this vector.
            let graph = new_graph(index.config());
            graph.insert_slice((&bad, 0));
            index.graph_write().hnsw = graph;
        }
        assert_eq!(index.rebuild_status(), (true, None));

        assert_eq!(
            rebuild_gated(&Arc::downgrade(index)),
            Outcome::Failed,
            "{} values",
            bad.len()
        );

        assert_eq!(index.point_count(), 1);
        let (pending, error) = index.rebuild_status();
        assert!(pending);
        let error = error.expect("the failure is visible (GH #1134)");
        assert!(
            error.contains("NaN at index 3") || error.contains("expected 16, got 15"),
            "{error}"
        );
        // Such a graph would not load, so it is not saved (GH #1119).
        assert!(index.dump(&flagged.dir.path().join("after")).is_err());

        index.compact(vec![(0, vectors[0].clone())]).await.unwrap();
        assert_eq!(index.rebuild_status(), (false, None));
    }
}

#[tokio::test]
async fn test_incomplete_replacement_keeps_old_graph() {
    let vectors = seeded_unit_vectors(6, 20, DIM);
    let flagged = Flagged::new(&vectors).await;
    let index = &flagged.index;

    let (_, seen) = build_replacement(index);
    let incomplete = new_graph(index.config());
    assert!(index.swap_graph(incomplete, seen).is_err());

    assert!(index.needs_rebuild());
    let all: Vec<u64> = (0..20).collect();
    assert_eq!(missing(index, &vectors[0], &all), Vec::<u64>::new());
}

#[tokio::test]
async fn test_panic_in_rebuild_keeps_old_graph() {
    let vectors = seeded_unit_vectors(7, 20, DIM);
    let Flagged { index, dir } = Flagged::new(&vectors).await;
    drop(index);
    // Loading does not build a graph, so this capacity panics only in the rebuild, and on
    // every architecture.
    let broken = VectorConfig {
        max_elements: usize::MAX,
        ..config()
    };
    assert!(
        catch_unwind(|| drop(new_graph(&broken))).is_err(),
        "precondition: building a graph panics"
    );
    let store = open_store(dir.path()).await;
    let loaded = VectorIndex::load(store, broken, &dir.path().join("vector")).await;
    let index = Arc::new(loaded.unwrap());

    assert_eq!(rebuild_gated(&Arc::downgrade(&index)), Outcome::Failed);
    let expected = "the rebuild panicked; see the server log".to_string();
    assert_eq!(index.rebuild_status(), (true, Some(expected)));
    let all: Vec<u64> = (0..20).collect();
    assert_eq!(missing(&index, &vectors[0], &all), Vec::<u64>::new());
}

/// Two flagged indexes wait for the gate without delaying their caller, and both finish.
#[tokio::test]
async fn test_rebuilds_wait_for_the_gate() {
    let vectors = seeded_unit_vectors(8, 20, DIM);
    let flagged = [Flagged::new(&vectors).await, Flagged::new(&vectors).await];

    let gate = hold_rebuild_gate();
    // Returning here at all shows that the caller does not wait for the rebuild.
    let threads: Vec<_> = flagged
        .iter()
        .map(|f| f.index.spawn_rebuild().expect("flagged"))
        .collect();
    std::thread::sleep(std::time::Duration::from_millis(200));
    for (f, thread) in flagged.iter().zip(&threads) {
        assert!(f.index.needs_rebuild() && !thread.is_finished());
        assert_eq!(
            Arc::strong_count(&f.index),
            1,
            "waits with a weak reference"
        );
        // The old graph serves searches meanwhile.
        assert_eq!(f.index.search(&vectors[4], 1, 32).unwrap()[0].entry_id, 4);
    }
    drop(gate);

    for (f, thread) in flagged.iter().zip(threads) {
        assert_eq!(thread.join().unwrap(), Outcome::Swapped);
        assert!(!f.index.needs_rebuild());
    }
}

#[tokio::test]
async fn test_waiting_rebuild_stops_when_index_is_dropped_or_compacted() {
    let vectors = seeded_unit_vectors(9, 20, DIM);
    let dropped = Flagged::new(&vectors).await;
    let compacted = Flagged::new(&vectors).await;

    let gate = hold_rebuild_gate();
    let dropped_thread = dropped.index.spawn_rebuild().expect("flagged");
    let compacted_thread = compacted.index.spawn_rebuild().expect("flagged");
    drop(dropped);
    let kept = vec![(0, vectors[0].clone())];
    compacted.index.compact(kept).await.unwrap();
    drop(gate);

    assert_eq!(dropped_thread.join().unwrap(), Outcome::IndexGone);
    assert_eq!(compacted_thread.join().unwrap(), Outcome::NotNeeded);
    assert_eq!(compacted.index.point_count(), 1);
}

#[tokio::test]
async fn test_poisoned_gate_does_not_block_rebuilds() {
    let poisoned = std::thread::spawn(|| {
        let _gate = hold_rebuild_gate();
        panic!("poison the gate");
    });
    assert!(poisoned.join().is_err());

    let flagged = Flagged::new(&seeded_unit_vectors(10, 5, DIM)).await;
    flagged.index.rebuild_blocking();
    assert!(!flagged.index.needs_rebuild());
}

#[tokio::test]
async fn test_current_graph_starts_no_rebuild() {
    let dir = tempfile::TempDir::new().unwrap();
    let store = open_store(dir.path()).await;
    let index = Arc::new(VectorIndex::new(store, config()).unwrap());
    assert!(index.spawn_rebuild().is_none());
}
