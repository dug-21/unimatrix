//! crt-053 seed-filter tests via SearchService.
//!
//! These tests require the ONNX model to be available. They skip gracefully
//! when the model is absent (ADR-005).
//!
//! Tests that need a specific vector hit check in setup that every seed is reachable
//! (nan-031, ADR-009 #6098). `proposed_seed_excluded` and `off_path_identical_to_baseline`
//! assert only absence, so a lost seed cannot turn them red and they have no check.

mod pipeline_common;

use pipeline_common::*;
use unimatrix_server::test_support::{TestHarness, skip_if_no_model};
use unimatrix_store::Status;

// ===========================================================================
// crt-053 (#717): Active-only PPR Phase 0 expansion seeds.
//
// Production delta under test: `.filter(|(e, _)| e.status == Status::Active)`
// on the `seed_ids` build inside `if self.ppr_expander_enabled` (search.rs).
//
// Test discipline (binding, per test-plan/search-seed-filter.md):
//   - Behavior-based ID-level assertions only; never penalty constants (C-04).
//   - No eval-harness metric gate (SR-01 / GATE-04).
//   - Every absence arm is paired with a differential control arm (R-04).
//   - NEVER assert a deprecated entry is absent from Flexible results (ANTI-AC-01).
//
// Isolation technique (why these tests are deterministic at production PPR config):
//   The crt-053 filter narrows the Phase 0 `graph_expand` BFS seed set. A graph
//   neighbor is observable as "injected" only if it is NOT already in the HNSW
//   candidate pool. We achieve that with a TOPIC FILTER: seeds (A, B, ...) live in
//   topic "k8s" (matched by the filter → HNSW-eligible); neighbors (X, Y, ...) live
//   in topic "ref" (excluded from the HNSW pool by the filter) yet carry verbatim
//   query terms so that, once graph-injected and scored, they rank into `k`.
//   The filter does NOT re-filter Phase 0 graph-injected entries (fetched by ID),
//   so a neighbor's presence is attributable solely to whether its seed survived
//   the active-only `seed_ids` filter. All PPR knobs stay at production defaults.
// ===========================================================================

/// D (the only seed) and its neighbor X in embed order. The first of two points
/// inserted cannot be lost (ADR-009), so this fixture is never rebuilt and has no loss-rate check.
const DEPRECATED_POINTS: [Point; 2] = [
    Point {
        title: "deprecated only seed",
        content: "kubernetes pod autoscaling horizontal scaling metrics deprecatedseed",
        topic: SEED_TOPIC,
    },
    Point {
        title: "deprecated neighbor X",
        content: "kubernetes pod autoscaling horizontal scaling metrics neighbor xeniumtoken",
        topic: "ref",
    },
];
const DEPRECATED_K: usize = 10;

// ---------------------------------------------------------------------------
// AC-01: seed filter excludes the deprecated-only neighbor (+ R-04 control arm)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_seed_filter_excludes_deprecated_only_neighbor() {
    if skip_if_no_model() {
        return;
    }
    // Topology: B(Active)--RelatedTo-->Y ; A(Deprecated)--RelatedTo-->X.
    // Y reachable only via active seed B; X reachable only via deprecated seed A.
    let topology = Topology {
        points: &FOUR_POINTS,
        deprecated: Some(0),
        superseded: None,
        edges: &[(1, 3), (0, 2)],
    };
    let Some(fixture) = build_reachable(
        "seed_filter_excludes_deprecated_only_neighbor",
        REBUILD_LIMIT,
        FOUR_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, _, x, y] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, FOUR_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    // R-02 positive retention: active seed B's neighbor Y IS injected.
    assert!(
        ids.contains(&y),
        "Y (active seed B's RelatedTo neighbor) must be injected; got {ids:?}"
    );
    // Filter effect: deprecated seed A's neighbor X is NOT injected.
    assert!(
        !ids.contains(&x),
        "X (deprecated seed A's neighbor) must NOT be injected; got {ids:?}"
    );
    // ANTI-AC-01: we make NO assertion that A itself is absent. A may appear via HNSW.
}

#[tokio::test]
async fn test_seed_filter_excludes_deprecated_only_neighbor_control() {
    // R-04 control arm (REQUIRED). Control-arm form: force the deprecated seed A
    // ACTIVE (no second code path). X must REAPPEAR once A is an eligible active seed,
    // proving X's absence in the real arm is caused by the active-only seed filter,
    // not by X being unreachable (#4902 vacuous-pass guard).
    if skip_if_no_model() {
        return;
    }
    // Identical fixture and edges to the real arm, but A stays ACTIVE (control flip).
    let topology = Topology {
        points: &FOUR_POINTS,
        deprecated: None,
        superseded: None,
        edges: &[(1, 3), (0, 2)],
    };
    let Some(fixture) = build_reachable(
        "seed_filter_excludes_deprecated_only_neighbor_control",
        REBUILD_LIMIT,
        FOUR_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, _, x, y] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, FOUR_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    // With A active and seeding the BFS, its neighbor X reappears (and Y too).
    assert!(
        ids.contains(&x),
        "control: X must reappear once A is an active seed; got {ids:?}"
    );
    assert!(
        ids.contains(&y),
        "control: Y must still be present; got {ids:?}"
    );
}

// ---------------------------------------------------------------------------
// AC-05: supersession false-positive guard (+ R-04 control arm)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_supersession_false_positive_guard() {
    if skip_if_no_model() {
        return;
    }
    // Deprecated A `superseded_by` Active B; both carry a positive out-edge.
    let topology = Topology {
        points: &FOUR_POINTS,
        deprecated: Some(0),
        superseded: Some((0, 1)),
        edges: &[(1, 3), (0, 2)],
    };
    let Some(fixture) = build_reachable(
        "supersession_false_positive_guard",
        REBUILD_LIMIT,
        FOUR_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, _, x, y] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, FOUR_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    assert!(
        ids.contains(&y),
        "Y (active successor B's neighbor) must be injected; got {ids:?}"
    );
    assert!(
        !ids.contains(&x),
        "X (deprecated A's neighbor) must NOT be injected via A; got {ids:?}"
    );
}

#[tokio::test]
async fn test_supersession_false_positive_guard_control() {
    // R-04 control arm. Same supersession topology, but A forced ACTIVE (lifecycle
    // status flips; supersession relation stays). X must reappear → its absence in the
    // real arm is filter-caused (#4902).
    if skip_if_no_model() {
        return;
    }
    // superseded_by stays set, but A is ACTIVE (the superseded_active.toml conflict case).
    let topology = Topology {
        points: &FOUR_POINTS,
        deprecated: None,
        superseded: Some((0, 1)),
        edges: &[(1, 3), (0, 2)],
    };
    let Some(fixture) = build_reachable(
        "supersession_false_positive_guard_control",
        REBUILD_LIMIT,
        FOUR_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, _, x, y] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, FOUR_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    assert!(
        ids.contains(&x),
        "control: X must reappear once A is an active seed; got {ids:?}"
    );
    assert!(
        ids.contains(&y),
        "control: Y must still be present; got {ids:?}"
    );
}

// ---------------------------------------------------------------------------
// AC-04: terminal-active heads survive the filter (R-02 positive retention)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_seed_filter_retains_terminal_active_head() {
    if skip_if_no_model() {
        return;
    }
    // Deprecated O `superseded_by` Active terminal head H; H--RelatedTo-->Z.
    // H is an active seed; its neighbor Z (ref topic, injection-only) must be injected,
    // proving the filter RETAINS the active terminal head as an expansion anchor.
    let topology = Topology {
        points: &HEAD_POINTS,
        deprecated: Some(0),
        superseded: Some((0, 1)),
        edges: &[(1, 2)],
    };
    let Some(fixture) = build_reachable(
        "seed_filter_retains_terminal_active_head",
        REBUILD_LIMIT,
        HEAD_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, h, z] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, HEAD_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    assert!(
        ids.contains(&h),
        "active terminal head H must survive the filter and be present; got {ids:?}"
    );
    assert!(
        ids.contains(&z),
        "H must anchor expansion → its neighbor Z must be injected; got {ids:?}"
    );
}

// ---------------------------------------------------------------------------
// AC-02: off-path identical (expander OFF → no Phase 0 injection)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_off_path_identical_to_baseline() {
    // With the expander OFF (production default), the entire Phase 0 block — including
    // the crt-053 filter — is never entered, so NO graph neighbor is injected. The same
    // fixture/edges as AC-01 must yield neither X nor Y (they are graph-injection-only).
    if skip_if_no_model() {
        return;
    }
    let topology = Topology {
        points: &FOUR_POINTS,
        deprecated: Some(0),
        superseded: None,
        edges: &[(1, 3), (0, 2)],
    };
    let Some(fixture) = build_fixture(&topology, false).await else {
        return;
    };
    let [_, _, x, y] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, FOUR_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    assert!(
        !ids.contains(&x) && !ids.contains(&y),
        "expander OFF: no Phase 0 injection — neither X nor Y may appear; got {ids:?}"
    );
}

// ---------------------------------------------------------------------------
// Edge: a Proposed seed is excluded (predicate is `== Active`, not `!= Deprecated`)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_proposed_seed_excluded() {
    if skip_if_no_model() {
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("test.db");
    let harness = match TestHarness::new_with_expander(&path, true).await {
        Some(h) => h,
        None => return,
    };

    // P is Proposed (non-Active, non-Deprecated). P--RelatedTo-->V.
    let p = harness
        .store()
        .insert(crt053_entry(
            "proposed seed P",
            "kubernetes pod autoscaling horizontal scaling metrics proposalseed",
            "k8s",
            Status::Proposed,
        ))
        .await
        .expect("insert P");
    let v = harness
        .store()
        .insert(crt053_entry(
            "proposed neighbor V",
            "kubernetes pod autoscaling horizontal scaling metrics neighbor vanadiumtoken",
            "ref",
            Status::Active,
        ))
        .await
        .expect("insert V");

    harness.embed_and_index(&[p, v]).await;
    harness.insert_graph_edge(p, v, "RelatedTo").await;
    harness.rebuild_typed_graph().await;

    let results = harness
        .search_with_filter(CRT053_QUERY, 10, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    // V is reachable only via the Proposed seed P → excluded because the predicate is
    // `== Active`, not `!= Deprecated`. (P itself may appear via HNSW; that is fine.)
    assert!(
        !ids.contains(&v),
        "neighbor of a Proposed seed must NOT be injected (predicate is == Active); got {ids:?}"
    );
}

// ---------------------------------------------------------------------------
// Edge: all seeds deprecated → empty seed set → no panic, no injection
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_all_seeds_deprecated_no_panic() {
    if skip_if_no_model() {
        return;
    }
    // Single deprecated seed D in the filtered pool, with D--RelatedTo-->X.
    let topology = Topology {
        points: &DEPRECATED_POINTS,
        deprecated: Some(0),
        superseded: None,
        edges: &[(0, 1)],
    };
    let Some(fixture) = build_reachable(
        "all_seeds_deprecated_no_panic",
        SINGLE_BUILD,
        DEPRECATED_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, x] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    // Must not panic; empty seed_ids ⇒ no BFS injection ⇒ X absent. HNSW pool (D) still returns.
    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, DEPRECATED_K, crt053_seed_topic_filter())
        .await
        .expect("search must not panic on all-deprecated seeds");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    assert!(
        !results.is_empty(),
        "HNSW + 6b results must still be returned on all-deprecated seeds"
    );
    assert!(
        !ids.contains(&x),
        "no neighbor may be injected when all seeds are deprecated; got {ids:?}"
    );
}

// ---------------------------------------------------------------------------
// Edge: a superseded-but-still-Active entry is retained as a seed
// (discriminator is `status`, not the `superseded_by` field)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn test_superseded_but_active_is_retained() {
    if skip_if_no_model() {
        return;
    }
    // S is Active but has superseded_by set (data inconsistency). S--RelatedTo-->W.
    let topology = Topology {
        points: &ACTIVE_POINTS,
        deprecated: None,
        superseded: Some((0, 1)),
        edges: &[(0, 2)],
    };
    let Some(fixture) = build_reachable(
        "superseded_but_active_is_retained",
        REBUILD_LIMIT,
        ACTIVE_K,
        &topology,
    )
    .await
    else {
        return;
    };
    let [_, _, w] = fixture.ids[..] else {
        panic!("unexpected fixture size: {:?}", fixture.ids);
    };

    let results = fixture
        .harness
        .search_with_filter(CRT053_QUERY, ACTIVE_K, crt053_seed_topic_filter())
        .await
        .expect("search");
    let ids: Vec<u64> = results.iter().map(|r| r.entry.id).collect();

    assert!(
        ids.contains(&w),
        "Active-but-superseded S must still anchor expansion (discriminator is status); got {ids:?}"
    );
}
