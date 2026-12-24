//! Shared helpers for the `pipeline_*` integration tests (nan-031 C10, ADR-009 #6098).
//!
//! `hnsw_rs` can leave a point unreachable, even in a graph of 2 points (#6061, #1099).
//! Of 2 points only the one inserted first is always found.
//! Tests that need a specific vector hit build their fixture through [`build_reachable`],
//! which checks every expected seed in setup. `pipeline_seed_rate.rs` measures the loss
//! rate directly, so that rebuilding a fixture cannot hide a regression.

// Compiled into three test crates; each uses only a part of it.
#![allow(dead_code)]

use std::future::Future;

use unimatrix_core::{EmbedService, VectorIndex};
use unimatrix_server::infra::embed_handle::EmbedServiceHandle;
use unimatrix_server::test_support::TestHarness;
use unimatrix_store::{EntryRecord, NewEntry, QueryFilter, Status};

/// Mirrors the private `EF_SEARCH` in `src/services/search.rs`; keep equal.
pub const EF_SEARCH: usize = 32;
/// Total builds for fixtures of 3 or 4 points: the first plus 4 rebuilds (D-038).
pub const REBUILD_LIMIT: usize = 5;
/// Total builds for 2-point fixtures whose only seed is inserted first: that point cannot
/// be lost, so a loss is a regression.
pub const SINGLE_BUILD: usize = 1;
/// Fresh index builds per loss-rate check.
pub const RATE_BUILDS: usize = 10_000;
/// Losses in [`RATE_BUILDS`] at which the check fails (2.0%).
/// Never raise it to turn a red run green.
pub const RATE_LIMIT: usize = 200;

// ---------------------------------------------------------------------------
// Entries and fixture texts
// ---------------------------------------------------------------------------

/// Helper to create a NewEntry for testing.
pub fn test_entry(title: &str, content: &str, category: &str, status: Status) -> NewEntry {
    NewEntry {
        title: title.to_string(),
        content: content.to_string(),
        topic: "test".to_string(),
        category: category.to_string(),
        tags: vec![],
        source: "test".to_string(),
        status,
        created_by: "test".to_string(),
        feature_cycle: "test-cycle".to_string(),
        trust_source: "human".to_string(),
    }
}

pub const CRT053_QUERY: &str = "kubernetes pod autoscaling horizontal scaling metrics";

/// Topic of the HNSW-eligible seeds.
pub const SEED_TOPIC: &str = "k8s";

/// Build a NewEntry with an explicit topic (the HNSW-vs-injection isolation lever).
pub fn crt053_entry(title: &str, content: &str, topic: &str, status: Status) -> NewEntry {
    let mut e = test_entry(title, content, "convention", status);
    e.topic = topic.to_string();
    e
}

/// Topic filter selecting only the HNSW-eligible "k8s" seed set. Neighbors in "ref"
/// are excluded from the HNSW pool and can enter ONLY via Phase 0 graph injection.
pub fn crt053_seed_topic_filter() -> QueryFilter {
    QueryFilter {
        topic: Some(SEED_TOPIC.to_string()),
        category: None,
        tags: None,
        status: None,
        time_range: None,
    }
}

/// One fixture entry. The texts live only here, so that the pipeline tests and the
/// loss-rate checks embed the same points.
#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub title: &'static str,
    pub content: &'static str,
    pub topic: &'static str,
}

/// A, B, X, Y in embed order. A and B are seeds, X and Y their neighbors.
pub const FOUR_POINTS: [Point; 4] = [
    Point {
        title: "kubernetes pod autoscaling",
        content: "kubernetes pod autoscaling horizontal scaling metrics server replica",
        topic: SEED_TOPIC,
    },
    Point {
        title: "horizontal pod autoscaler scaling",
        content: "kubernetes pod autoscaling horizontal scaling metrics threshold replica",
        topic: SEED_TOPIC,
    },
    Point {
        title: "autoscaling neighbor X",
        content: "kubernetes pod autoscaling horizontal scaling metrics neighbor xeniumtoken",
        topic: "ref",
    },
    Point {
        title: "autoscaling neighbor Y",
        content: "kubernetes pod autoscaling horizontal scaling metrics neighbor yttriumtoken",
        topic: "ref",
    },
];
/// `k` of every search over [`FOUR_POINTS`].
pub const FOUR_K: usize = 10;

/// O (superseded original), H (terminal head), Z (neighbor of H) in embed order.
pub const HEAD_POINTS: [Point; 3] = [
    Point {
        title: "original O superseded",
        content: "kubernetes pod autoscaling horizontal scaling metrics originaltoken",
        topic: SEED_TOPIC,
    },
    Point {
        title: "terminal head H",
        content: "kubernetes pod autoscaling horizontal scaling metrics headtoken",
        topic: SEED_TOPIC,
    },
    Point {
        title: "head neighbor Z",
        content: "kubernetes pod autoscaling horizontal scaling metrics neighbor zinctoken",
        topic: "ref",
    },
];
/// `k` of the search over [`HEAD_POINTS`].
pub const HEAD_K: usize = 12;

/// S (superseded but active), its successor, W (neighbor of S) in embed order.
pub const ACTIVE_POINTS: [Point; 3] = [
    Point {
        title: "superseded but active seed",
        content: "kubernetes pod autoscaling horizontal scaling metrics activeseed",
        topic: SEED_TOPIC,
    },
    Point {
        title: "successor of S",
        content: "kubernetes pod autoscaling horizontal scaling metrics successortoken",
        topic: SEED_TOPIC,
    },
    Point {
        title: "S neighbor W",
        content: "kubernetes pod autoscaling horizontal scaling metrics neighbor wolframtoken",
        topic: "ref",
    },
];
/// `k` of the search over [`ACTIVE_POINTS`].
pub const ACTIVE_K: usize = 12;

// ---------------------------------------------------------------------------
// Fixture construction
// ---------------------------------------------------------------------------

/// Entries, lifecycle and edges of one fixture. Numbers are positions in `points`.
#[derive(Debug, Clone, Copy)]
pub struct Topology {
    pub points: &'static [Point],
    /// Entry deprecated after insertion.
    pub deprecated: Option<usize>,
    /// `(old, successor)`: `old` gets `superseded_by = successor`; its status is unchanged.
    pub superseded: Option<(usize, usize)>,
    /// `(source, target)` pairs of `RelatedTo` edges.
    pub edges: &'static [(usize, usize)],
}

/// A built fixture. The tempdir lives as long as the harness that uses it.
pub struct SeedFixture {
    pub harness: TestHarness,
    /// Entry IDs, in the order of `Topology::points`.
    pub ids: Vec<u64>,
    /// ID and title of every entry the test's topic filter lets into the vector search.
    seeds: Vec<(u64, String)>,
    _dir: tempfile::TempDir,
}

/// Build `topology` in a new tempdir, store and index. `None` when the model is absent.
pub async fn build_fixture(topology: &Topology, expander: bool) -> Option<SeedFixture> {
    let dir = tempfile::tempdir().expect("tempdir");
    let harness = TestHarness::new_with_expander(&dir.path().join("test.db"), expander).await?;
    let store = harness.store();

    let mut ids = Vec::with_capacity(topology.points.len());
    for p in topology.points {
        let entry = crt053_entry(p.title, p.content, p.topic, Status::Active);
        let id = store.insert(entry).await;
        ids.push(id.unwrap_or_else(|e| panic!("insert '{}': {e}", p.title)));
    }
    if let Some(i) = topology.deprecated {
        store
            .update_status(ids[i], Status::Deprecated)
            .await
            .expect("deprecate");
    }
    if let Some((old, successor)) = topology.superseded {
        let mut rec: EntryRecord = store.get(ids[old]).await.expect("get superseded entry");
        rec.superseded_by = Some(ids[successor]);
        store.update(rec).await.expect("set superseded_by");
    }

    harness.embed_and_index(&ids).await;
    for &(source, target) in topology.edges {
        harness
            .insert_graph_edge(ids[source], ids[target], "RelatedTo")
            .await;
    }
    harness.rebuild_typed_graph().await;

    // The same query the search runs to get its allow-list.
    let seeds: Vec<(u64, String)> = store
        .query(crt053_seed_topic_filter())
        .await
        .expect("query seeds")
        .into_iter()
        .map(|e| (e.id, e.title))
        .collect();
    let expected = topology.points.iter().filter(|p| p.topic == SEED_TOPIC);
    assert_eq!(seeds.len(), expected.count(), "seed allow-list: {seeds:?}");

    Some(SeedFixture {
        harness,
        ids,
        seeds,
        _dir: dir,
    })
}

// ---------------------------------------------------------------------------
// Reachability
// ---------------------------------------------------------------------------

/// The query embedded as `search()` embeds it, before its near-identity adaptation.
pub async fn query_embedding(handle: &EmbedServiceHandle) -> Vec<f32> {
    let adapter = handle.get_adapter().await.expect("embed adapter");
    adapter.embed_entry("", CRT053_QUERY).expect("embed query")
}

/// The `allowed` entries that the search's own vector-index call does not return.
pub fn missing_entries(index: &VectorIndex, query: &[f32], k: usize, allowed: &[u64]) -> Vec<u64> {
    let hits = index
        .search_filtered(query, k, EF_SEARCH, allowed)
        .expect("search_filtered");
    allowed
        .iter()
        .copied()
        .filter(|id| !hits.iter().any(|h| h.entry_id == *id))
        .collect()
}

/// Titles of the `seeds` that [`missing_entries`] reports.
pub fn lost_seed_names(
    index: &VectorIndex,
    query: &[f32],
    k: usize,
    seeds: &[(u64, String)],
) -> Vec<String> {
    let allowed: Vec<u64> = seeds.iter().map(|(id, _)| *id).collect();
    let lost = missing_entries(index, query, k, &allowed);
    seeds
        .iter()
        .filter(|(id, _)| lost.contains(id))
        .map(|(_, title)| title.clone())
        .collect()
}

/// Build until `probe` reports no lost seed, at most `max_builds` times in total.
///
/// Returns `None` when `build` does (model absent). Panics when the last allowed build
/// also loses a seed. `log` receives one line per rebuild.
pub async fn reach_loop<F, B, Fut, P, L>(
    name: &str,
    max_builds: usize,
    mut build: B,
    mut probe: P,
    mut log: L,
) -> Option<F>
where
    B: FnMut() -> Fut,
    Fut: Future<Output = Option<F>>,
    P: FnMut(&F) -> Vec<String>,
    L: FnMut(String),
{
    let mut n = 1;
    loop {
        let fixture = build().await?;
        let lost = probe(&fixture);
        if lost.is_empty() {
            return Some(fixture);
        }
        let lost = lost.join(", ");
        assert!(
            n < max_builds,
            "{name}: seed {lost} unreachable after {n} build(s); see #1099"
        );
        log(format!(
            "rebuild {n} of {} for {name}: lost {lost}",
            max_builds - 1
        ));
        n += 1;
    }
}

/// Build `topology` (expander ON) with every seed reachable by the test's vector search.
/// `k` must be the value the test passes to `search_with_filter`.
///
/// A new fixture that allows a rebuild needs its own check in `pipeline_seed_rate.rs`.
pub async fn build_reachable(
    name: &str,
    max_builds: usize,
    k: usize,
    topology: &Topology,
) -> Option<SeedFixture> {
    let handle = TestHarness::load_embed_handle().await?;
    let query = query_embedding(&handle).await;
    reach_loop(
        name,
        max_builds,
        || build_fixture(topology, true),
        |f: &SeedFixture| lost_seed_names(f.harness.vector_index(), &query, k, &f.seeds),
        |line| println!("{line}"),
    )
    .await
}

// ---------------------------------------------------------------------------
// Loss rate
// ---------------------------------------------------------------------------

/// Number of `builds` that lost an entry. `build(i)` makes one fresh index and returns
/// the allowed entries it lost.
pub fn count_losses(builds: usize, mut build: impl FnMut(usize) -> Vec<u64>) -> usize {
    (0..builds).filter(|&i| !build(i).is_empty()).count()
}

/// Whether `losses / builds` is at least `RATE_LIMIT / RATE_BUILDS`.
pub fn rate_exceeded(losses: usize, builds: usize) -> bool {
    losses * RATE_BUILDS >= RATE_LIMIT * builds
}

/// What a loss-rate check does, given whether the embedding model is present.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelAction {
    Run,
    Skip,
    Fail,
}

/// With `CI` set, a missing model must fail the check, not skip it.
pub fn missing_model_action(ci_set: bool, model_present: bool) -> ModelAction {
    match (model_present, ci_set) {
        (true, _) => ModelAction::Run,
        (false, true) => ModelAction::Fail,
        (false, false) => ModelAction::Skip,
    }
}
