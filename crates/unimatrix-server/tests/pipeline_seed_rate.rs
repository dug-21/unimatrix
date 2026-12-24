//! Loss-rate checks for the seed fixtures that setup may rebuild, and selftests of the
//! reachability helpers (nan-031 C10, ADR-009 #6098, D-036).
//!
//! A failing rate check is a regression in the vector index or its dependency.
//! Do not raise the limit. Baseline: 0.3% to 0.8%, tracked in #1099.

mod pipeline_common;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Instant;

use pipeline_common::*;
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
// Loss-rate checks: one per fixture that setup may rebuild
// ---------------------------------------------------------------------------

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
    let losses = count_losses(RATE_BUILDS, |_| {
        let index = build_index(&store, embedded.iter().map(|(id, e)| (*id, e.as_slice())));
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

/// The point sets in `source` that setup may rebuild: all but `SINGLE_BUILD` fixtures.
fn rebuilt_points(source: &str) -> BTreeSet<String> {
    let mut rebuilt = BTreeSet::new();
    for call in calls_of("build_reachable", source) {
        if call.args[1] != "SINGLE_BUILD" {
            assert!(!call.points.is_empty(), "no `points: &NAME` in {call:?}");
            rebuilt.extend(call.points);
        }
    }
    rebuilt
}

/// The point sets that `source` runs a loss-rate check on.
fn checked_points(source: &str) -> BTreeSet<String> {
    calls_of("check_loss_rate", source)
        .iter()
        .map(|call| call.args[1].trim_start_matches('&').to_string())
        .collect()
}

/// ADR-009: rebuilding can hide a regression, so each fixture that may be rebuilt needs a
/// loss-rate check. Deleting the check, its call or its whole test fails here.
#[test]
fn every_rebuilt_fixture_has_a_rate_check() {
    let mut rebuilt = BTreeSet::new();
    let dir = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests"));
    for file in dir.expect("read tests directory") {
        let path = file.expect("directory entry").path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            let source = std::fs::read_to_string(&path).expect("read test source");
            if source.contains("mod pipeline_common;") {
                rebuilt.extend(rebuilt_points(&source));
            }
        }
    }
    assert!(!rebuilt.is_empty(), "no fixture that may be rebuilt found");

    let checked = checked_points(include_str!("pipeline_seed_rate.rs"));
    let unchecked: Vec<_> = rebuilt.difference(&checked).collect();
    assert!(
        unchecked.is_empty(),
        "may be rebuilt but have no loss-rate check: {unchecked:?}"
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
        fn many() { let t = Topology { points: &FOUR }; build_reachable("m", 5, K, &t); }
        fn single() { let t = Topology { points: &NO }; build_reachable("s", SINGLE_BUILD, K, &t); }
    "##;
    let calls = calls_of("check_loss_rate", source);
    let callers: Vec<&str> = calls.iter().map(|c| c.caller.as_str()).collect();
    assert_eq!(callers, ["same_line", "after_let", "split"]);
    let names = |points: &[&str]| points.iter().map(|p| p.to_string()).collect();
    let checked: BTreeSet<String> = names(&["ONE", "TWO", "THREE"]);
    assert_eq!(checked_points(source), checked);
    let rebuilt: BTreeSet<String> = names(&["FOUR"]);
    assert_eq!(rebuilt_points(source), rebuilt);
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

#[derive(Debug)]
struct LoopRun {
    builds: usize,
    log: Vec<String>,
    /// The panic message, if the loop failed.
    failure: Option<String>,
}

/// Run `reach_loop` with builds numbered from 1; `lost(n)` names the seeds build `n` loses.
fn run_loop(max_builds: usize, lost: impl Fn(usize) -> Vec<String>) -> LoopRun {
    let builds = Cell::new(0);
    let log = RefCell::new(Vec::new());
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        runtime.block_on(reach_loop(
            "selftest",
            max_builds,
            || {
                builds.set(builds.get() + 1);
                std::future::ready(Some(builds.get()))
            },
            |n| lost(*n),
            |line| log.borrow_mut().push(line),
        ))
    }));
    let failure = match outcome {
        Ok(fixture) => {
            assert_eq!(fixture, Some(builds.get()), "must return the last build");
            None
        }
        Err(payload) => Some(
            *payload
                .downcast::<String>()
                .expect("formatted panic message"),
        ),
    };
    LoopRun {
        builds: builds.get(),
        log: log.into_inner(),
        failure,
    }
}

#[test]
fn reachability_lost_seed_fails_after_five_builds() {
    let run = run_loop(REBUILD_LIMIT, |_| vec!["seed H".to_string()]);
    assert_eq!(run.builds, 5);
    assert_eq!(run.log.len(), 4, "{:?}", run.log);
    assert_eq!(run.log[0], "rebuild 1 of 4 for selftest: lost seed H");
    assert_eq!(run.log[3], "rebuild 4 of 4 for selftest: lost seed H");
    let failure = run.failure.expect("must fail");
    assert!(
        failure.contains("seed H") && failure.contains("#1099"),
        "{failure}"
    );
}

#[test]
fn reachability_seed_in_fifth_build_passes() {
    let lost_before = |first_good: usize| {
        move |n: usize| {
            if n < first_good {
                vec!["seed H".to_string()]
            } else {
                vec![]
            }
        }
    };

    let fifth = run_loop(REBUILD_LIMIT, lost_before(5));
    assert_eq!((fifth.builds, fifth.log.len()), (5, 4));
    assert_eq!(fifth.failure, None);

    let first = run_loop(REBUILD_LIMIT, lost_before(1));
    assert_eq!((first.builds, first.log.len()), (1, 0));
    assert_eq!(first.failure, None);
}

#[test]
fn reachability_two_point_fixture_never_rebuilds() {
    let run = run_loop(SINGLE_BUILD, |_| vec!["seed D".to_string()]);
    assert_eq!(run.builds, 1);
    assert!(run.log.is_empty(), "{:?}", run.log);
    let failure = run.failure.expect("must fail");
    assert!(failure.contains("seed D"), "{failure}");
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

    // Only the point inserted first is always found (ADR-009). The second is lost in about 6% of
    // builds, so seed B is left out here and nothing expects a second point to be found.
    let partial = build_index(&store, [(1, first.as_slice()), (3, second.as_slice())]);
    let none_lost = lost_seed_names(&partial, &first, FOUR_K, &seeds[..1]);
    assert!(none_lost.is_empty(), "{none_lost:?}");
    let lost = lost_seed_names(&partial, &first, FOUR_K, &seeds);
    assert_eq!(lost, ["seed B"]);

    // One lost seed out of two is a loss for the loop, and only that one is named.
    let failure = tokio::task::spawn_blocking(move || run_loop(SINGLE_BUILD, |_| lost.clone()))
        .await
        .expect("loop run")
        .failure
        .expect("must fail");
    assert!(
        failure.contains("seed B") && !failure.contains("seed A"),
        "{failure}"
    );
}

#[test]
fn rate_exceeded_boundary() {
    assert!(!rate_exceeded(0, 10_000));
    assert!(!rate_exceeded(199, 10_000));
    assert!(rate_exceeded(200, 10_000));
}

/// Two points, seed inserted first: only the first of two points is always found (#6061).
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
    assert_eq!(losses, 500);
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
