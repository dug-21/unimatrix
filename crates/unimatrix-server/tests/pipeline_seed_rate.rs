//! Loss-rate checks for the seed fixtures of 3 or more points, and selftests of the
//! reachability helpers (nan-031 C10, ADR-009 #6170).
//!
//! A failing rate check is a regression in the vector index or its dependency.
//! Do not raise the limit. Baseline with `hnsw_rs` 0.3.5: no loss (#1099).

mod pipeline_common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use pipeline_common::*;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use unimatrix_core::{EmbedService, Store, VectorConfig, VectorIndex};
use unimatrix_server::test_support::{TestHarness, skip_if_no_model};
use unimatrix_store::{PoolConfig, SqlxStore};

async fn open_store(dir: &tempfile::TempDir) -> Arc<Store> {
    let store = SqlxStore::open(&dir.path().join("test.db"), PoolConfig::default()).await;
    Arc::new(store.expect("open store"))
}

/// A fresh index holding `points`, inserted in order.
fn build_index<'a>(
    store: &Arc<Store>,
    points: impl IntoIterator<Item = (u64, &'a [f32])>,
) -> VectorIndex {
    let index =
        VectorIndex::new(Arc::clone(store), VectorConfig::default()).expect("create vector index");
    for (id, embedding) in points {
        index
            .insert_hnsw_only(id, index.allocate_data_id(), embedding)
            .expect("insert into vector index");
    }
    index
}

// ---------------------------------------------------------------------------
// Loss-rate checks: one per fixture of 3 or more points
// ---------------------------------------------------------------------------

/// Most filler points inserted before a fixture.
const MAX_FILLERS: usize = 127;
/// Length of the random noise that makes a filler point out of a fixture point.
const FILLER_NOISE: f32 = 0.2;
/// Entry ID of the first filler; fixture points have the IDs from 1.
const FIRST_FILLER_ID: u64 = 1_000;

fn unit(vector: impl Iterator<Item = f32>) -> Vec<f32> {
    let vector: Vec<f32> = vector.collect();
    let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
    vector.into_iter().map(|x| x / norm).collect()
}

/// A random number of points near the fixture's, different for each `build`.
///
/// `hnsw_rs` 0.3.5 gives the first points of every graph the same levels, and the first 17
/// level 0. Fillers move the fixture along that sequence. Without them every build has the
/// same graph and cannot show a defect that needs a higher level (ADR-009). Fillers must
/// stay close to the fixture: at noise 0.3 the four-point check barely passes its limit in
/// the proof run, and at 0.6 two checks miss it.
fn fillers(build: usize, fixture: &[(u64, Vec<f32>)]) -> Vec<(u64, Vec<f32>)> {
    let mut rng = StdRng::seed_from_u64(build as u64);
    let count = rng.random_range(0..=MAX_FILLERS);
    (FIRST_FILLER_ID..)
        .take(count)
        .map(|id| {
            let base = &fixture[rng.random_range(0..fixture.len())].1;
            let noise = unit((0..base.len()).map(|_| rng.random_range(-1.0..1.0)));
            let near = base.iter().zip(noise).map(|(x, n)| x + FILLER_NOISE * n);
            (id, unit(near))
        })
        .collect()
}

async fn check_loss_rate(fixture: &str, points: &[Point], k: usize) {
    let ci_set = std::env::var_os("CI").is_some();
    let handle = if skip_if_no_model() {
        None
    } else {
        TestHarness::load_embed_handle().await
    };
    match missing_model_action(ci_set, handle.is_some()) {
        ModelAction::Run => {}
        ModelAction::Skip => {
            println!("loss-rate check skipped: no model");
            return;
        }
        ModelAction::Fail => panic!("model missing in CI: the loss-rate check must run"),
    }
    let handle = handle.expect("ModelAction::Run implies a loaded model");

    let adapter = handle.get_adapter().await.expect("embed adapter");
    let embedded: Vec<(u64, Vec<f32>)> = (1..)
        .zip(points)
        .map(|(id, p)| {
            let embedding = adapter.embed_entry(p.title, p.content);
            (id, embedding.expect("embed point"))
        })
        .collect();
    let allowed: Vec<u64> = (1..)
        .zip(points)
        .filter(|(_, p)| p.topic == SEED_TOPIC)
        .map(|(id, _)| id)
        .collect();
    let query = query_embedding(&handle).await;
    let dir = tempfile::tempdir().expect("tempdir");
    let store = open_store(&dir).await;

    let start = Instant::now();
    let losses = count_losses(RATE_BUILDS, |build| {
        let fillers = fillers(build, &embedded);
        let points = fillers.iter().chain(&embedded);
        let index = build_index(&store, points.map(|(id, e)| (*id, e.as_slice())));
        missing_entries(&index, &query, k, &allowed)
    });
    println!(
        "{fixture}: losses={losses} of {RATE_BUILDS}, limit {RATE_LIMIT}, {:.1?}",
        start.elapsed()
    );
    assert!(
        !rate_exceeded(losses, RATE_BUILDS),
        "{fixture}: seed loss rate too high ({losses} of {RATE_BUILDS}, limit {RATE_LIMIT}); \
         see #1099. Do not raise the limit"
    );
}

#[tokio::test]
async fn loss_rate_retains_terminal_active_head() {
    check_loss_rate("retains_terminal_active_head", &HEAD_POINTS, HEAD_K).await;
}

#[tokio::test]
async fn loss_rate_superseded_but_active() {
    check_loss_rate("superseded_but_active", &ACTIVE_POINTS, ACTIVE_K).await;
}

#[tokio::test]
async fn loss_rate_four_point_fixture() {
    check_loss_rate("four_point_fixture", &FOUR_POINTS, FOUR_K).await;
}

// ---------------------------------------------------------------------------
// Selftests (no model needed)
// ---------------------------------------------------------------------------

/// The tokens of Rust `source`, without comments. A string literal is one token
/// (raw strings with up to two `#`, written `\x23` in the pattern).
fn code_tokens(source: &str) -> Vec<&str> {
    let token = regex::Regex::new(concat!(
        r#"(?s)//[^\n]*|/\*|b?r"[^"]*"|b?r\x23\x23".*?"\x23\x23|b?r\x23".*?"\x23|"(?:\\.|[^"\\])*""#,
        r#"|'(?:\\.[^']*|[^'\\])'|'?\w+|\S"#
    ))
    .expect("token pattern");
    let comment_mark = regex::Regex::new(r"/\*|\*/").expect("comment pattern");
    let mut tokens = Vec::new();
    let mut pos = 0;
    let mut depth = 0; // block comments nest
    loop {
        let pattern = if depth > 0 { &comment_mark } else { &token };
        let Some(found) = pattern.find_at(source, pos) else {
            return tokens;
        };
        pos = found.end();
        match found.as_str() {
            "/*" => depth += 1,
            "*/" if depth > 0 => depth -= 1,
            text if text.starts_with("//") => {}
            text => tokens.push(text),
        }
    }
}

#[derive(Debug)]
struct Call {
    caller: String,
    args: Vec<String>,
    /// Every `points: &NAME` in the calling function.
    points: BTreeSet<String>,
}

/// Every call of `callee` in `source`, wherever it stands on its line.
fn calls_of(callee: &str, source: &str) -> Vec<Call> {
    let tokens = code_tokens(source);
    let mut starts: Vec<usize> = (0..tokens.len())
        .filter(|&i| tokens[i] == "fn" && tokens.get(i + 1).is_some_and(|t| *t != "("))
        .collect();
    starts.push(tokens.len());

    let mut calls = Vec::new();
    for bounds in starts.windows(2) {
        let caller = tokens[bounds[0] + 1];
        let body = &tokens[bounds[0] + 2..bounds[1]];
        let points: BTreeSet<String> = body
            .windows(4)
            .filter(|w| w[..3] == ["points", ":", "&"])
            .map(|w| w[3].to_string())
            .collect();
        for i in (0..body.len()).filter(|&i| body[i..].starts_with(&[callee, "("])) {
            calls.push(Call {
                caller: caller.to_string(),
                args: call_args(&body[i + 2..]),
                points: points.clone(),
            });
        }
    }
    calls
}

/// The arguments of a call; `tokens` start after its opening parenthesis.
fn call_args(tokens: &[&str]) -> Vec<String> {
    let mut args = vec![String::new()];
    let mut depth = 0;
    for token in tokens {
        match *token {
            ")" if depth == 0 => break,
            "," if depth == 0 => {
                args.push(String::new());
                continue;
            }
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => depth -= 1,
            _ => {}
        }
        args.last_mut().expect("one argument").push_str(token);
    }
    args
}

/// The point sets in `source` that a reachability check in setup depends on.
fn reachable_points(source: &str) -> BTreeSet<String> {
    let mut points = BTreeSet::new();
    for call in calls_of("build_reachable", source) {
        assert!(!call.points.is_empty(), "no `points: &NAME` in {call:?}");
        points.extend(call.points);
    }
    points
}

/// The size of every `const NAME: [Point; N]` in `source`.
fn point_set_sizes(source: &str) -> BTreeMap<String, usize> {
    code_tokens(source)
        .windows(8)
        .filter(|w| w[0] == "const" && w[2..6] == [":", "[", "Point", ";"] && w[7] == "]")
        .map(|w| (w[1].to_string(), w[6].parse().expect("literal size")))
        .collect()
}

/// The point sets that `source` runs a loss-rate check on.
fn checked_points(source: &str) -> BTreeSet<String> {
    calls_of("check_loss_rate", source)
        .iter()
        .map(|call| call.args[1].trim_start_matches('&').to_string())
        .collect()
}

/// ADR-009: setup sees one graph per fixture, so each fixture of 3 or more points needs a
/// loss-rate check. Deleting the check, its call or its whole test fails here.
#[test]
fn every_reachable_fixture_has_a_rate_check() {
    let mut used = BTreeSet::new();
    let mut sizes = point_set_sizes(include_str!("pipeline_common/mod.rs"));
    let dir = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"));
    for file in dir.expect("read tests directory") {
        let path = file.expect("directory entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let source = std::fs::read_to_string(&path).expect("read test source");
            if source.contains("mod pipeline_common;") {
                used.extend(reachable_points(&source));
                sizes.extend(point_set_sizes(&source));
            }
        }
    }
    let required: BTreeSet<String> = used
        .into_iter()
        .filter(|name| {
            *sizes
                .get(name)
                .unwrap_or_else(|| panic!("no size of {name}"))
                >= 3
        })
        .collect();
    assert!(!required.is_empty(), "no fixture of 3 or more points found");

    let checked = checked_points(include_str!("pipeline_seed_rate.rs"));
    let unchecked: Vec<_> = required.difference(&checked).collect();
    assert!(
        unchecked.is_empty(),
        "fixtures without a loss-rate check: {unchecked:?}"
    );
}

#[test]
fn call_scan_finds_calls_anywhere_but_not_in_comments_or_strings() {
    let source = r##"
        async fn check_loss_rate(points: &[Point]) {}
        fn same_line() { check_loss_rate("a, (b", &ONE, K).await; }
        fn after_let<'a>() { let _ = ('"', check_loss_rate("x", &TWO, K)); }
        fn split() { check_loss_rate
            ("x", &THREE, K); }
        fn commented() {
            // check_loss_rate("x", &NO, K);
            /* don't /* nest */ http://x
            check_loss_rate("x", &NO, K); */
        }
        fn quoted() { let _ = ("\" check_loss_rate(", r#"" check_loss_rate("#); }
        fn setup() { let t = Topology { points: &FOUR }; build_reachable("m", K, &t); }
        fn unchecked() { let t = Topology { points: &NO }; build_fixture(&t, false); }
        pub const FOUR: [Point; 4] = [];
        // const NO: [Point; 3] = [];
    "##;
    let calls = calls_of("check_loss_rate", source);
    let callers: Vec<&str> = calls.iter().map(|c| c.caller.as_str()).collect();
    assert_eq!(callers, ["same_line", "after_let", "split"]);
    let names = |points: &[&str]| points.iter().map(|p| p.to_string()).collect();
    let checked: BTreeSet<String> = names(&["ONE", "TWO", "THREE"]);
    assert_eq!(checked_points(source), checked);
    let reachable: BTreeSet<String> = names(&["FOUR"]);
    assert_eq!(reachable_points(source), reachable);
    assert_eq!(
        point_set_sizes(source),
        BTreeMap::from([("FOUR".to_string(), 4)])
    );
}

/// The name prefix selected by the one nextest override that prints passing output.
fn printed_prefix(config: &str) -> String {
    let config: toml::Value = toml::from_str(config).expect("parse nextest.toml");
    let overrides = config["profile"]["ci"]["overrides"].as_array();
    let filters: Vec<&str> = overrides
        .expect("overrides")
        .iter()
        .filter(|o| o.get("success-output").and_then(|v| v.as_str()) == Some("final"))
        .map(|o| o["filter"].as_str().expect("filter"))
        .collect();
    assert_eq!(filters.len(), 1, "one printing override: {filters:?}");
    let binary = format!(
        "binary_id(={}::{}) & test(/^",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_CRATE_NAME")
    );
    let prefix = filters[0]
        .strip_prefix(binary.as_str())
        .and_then(|rest| rest.strip_suffix("/)"))
        .unwrap_or_else(|| panic!("override does not select this binary: {}", filters[0]));
    assert!(
        !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_lowercase() || c == '_'),
        "prefix must be literal text: {prefix}"
    );
    prefix.to_string()
}

/// nextest hides the output of passing tests. If a loss-rate check is renamed, or the
/// override in `nextest.toml` changes, its loss count would vanish from the log unnoticed.
#[test]
fn every_rate_check_is_selected_by_the_printing_override() {
    let config = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scripts/ci/nextest.toml");
    let prefix = printed_prefix(&std::fs::read_to_string(config).expect("read nextest.toml"));

    let exe = std::env::current_exe().expect("test binary");
    let listed = std::process::Command::new(exe)
        .args(["--list", "--format", "terse"])
        .output()
        .expect("list tests");
    assert!(listed.status.success(), "{listed:?}");
    let selected: BTreeSet<String> = String::from_utf8(listed.stdout)
        .expect("utf-8 test list")
        .lines()
        .filter_map(|line| line.strip_suffix(": test"))
        .filter(|name| name.starts_with(&prefix))
        .map(str::to_string)
        .collect();

    let callers: BTreeSet<String> =
        calls_of("check_loss_rate", include_str!("pipeline_seed_rate.rs"))
            .into_iter()
            .map(|call| call.caller)
            .collect();
    assert!(!callers.is_empty(), "no loss-rate check found");
    assert_eq!(
        callers, selected,
        "left: tests that run a loss-rate check; right: tests whose output nextest prints"
    );
}

/// Two different unit vectors of the index dimension.
fn fixed_vectors() -> (Vec<f32>, Vec<f32>) {
    let dim = VectorConfig::default().dimension;
    let mut seed = vec![0.0; dim];
    seed[0] = 1.0;
    let mut other = vec![0.0; dim];
    other[0] = 0.6;
    other[1] = 0.8;
    (seed, other)
}

#[tokio::test]
async fn reachability_requires_every_seed() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = open_store(&dir).await;
    let (first, second) = fixed_vectors();
    let seeds = [(1, "seed A".to_string()), (2, "seed B".to_string())];

    // Seed B is not in the index.
    let partial = build_index(&store, [(1, first.as_slice()), (3, second.as_slice())]);
    let none_lost = lost_seed_names(&partial, &first, FOUR_K, &seeds[..1]);
    assert!(none_lost.is_empty(), "{none_lost:?}");
    let lost = lost_seed_names(&partial, &first, FOUR_K, &seeds);
    assert_eq!(lost, ["seed B"]);

    // One lost seed out of two fails setup, and only that one is named.
    require_reachable("selftest", &none_lost);
    let failure = std::panic::catch_unwind(|| require_reachable("selftest", &lost))
        .expect_err("must fail")
        .downcast::<String>()
        .expect("formatted panic message");
    assert!(
        failure.contains("seed B") && !failure.contains("seed A") && failure.contains("#1099"),
        "{failure}"
    );
}

#[test]
fn rate_exceeded_boundary() {
    assert!(!rate_exceeded(0, 2_000));
    assert!(!rate_exceeded(9, 2_000));
    assert!(rate_exceeded(10, 2_000));
}

#[test]
fn fillers_differ_between_builds_and_repeat_for_the_same_build() {
    let (first, second) = fixed_vectors();
    let fixture = [(1, first), (2, second)];
    let counts: BTreeSet<usize> = (0..200).map(|i| fillers(i, &fixture).len()).collect();
    assert!(counts.len() > 64 && counts.iter().all(|n| *n <= MAX_FILLERS));
    assert_eq!(fillers(7, &fixture), fillers(7, &fixture));
}

#[tokio::test]
async fn count_losses_detects_five_percent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = open_store(&dir).await;
    let (seed, other) = fixed_vectors();
    let lost_in = |with_seed: bool| {
        let seed_point = with_seed.then_some((1, seed.as_slice()));
        let index = build_index(
            &store,
            seed_point.into_iter().chain([(2, other.as_slice())]),
        );
        missing_entries(&index, &seed, FOUR_K, &[1])
    };

    let losses = count_losses(RATE_BUILDS, |i| lost_in(i % 20 != 0));
    assert_eq!(losses, 100);
    assert!(rate_exceeded(losses, RATE_BUILDS));

    assert_eq!(count_losses(RATE_BUILDS, |_| lost_in(true)), 0);
}

#[test]
fn missing_model_fails_when_ci_set() {
    assert_eq!(missing_model_action(true, true), ModelAction::Run);
    assert_eq!(missing_model_action(false, true), ModelAction::Run);
    assert_eq!(missing_model_action(true, false), ModelAction::Fail);
    assert_eq!(missing_model_action(false, false), ModelAction::Skip);
}
