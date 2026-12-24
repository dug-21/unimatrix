# C10 pipeline-e2e-setup (Rust, tests only)

**Purpose:** seed reachability in setup, loss-rate check, file split (AC-17, ADR-009 #6098, D-036, D-038). No production change; `src/test_support.rs` does not grow.

## Files

| File | Contents |
|---|---|
| `tests/pipeline_e2e.rs` | T-TSL-01, T-E2E-01 to 05, `test_model_absence_skip`, `rebuild_embeddings` |
| `tests/pipeline_seed_filter_e2e.rs` (new) | the crt-053 group, from its header comment (near line 385) to just before `T-E2E-skip` (line 1134). Test names unchanged |
| `tests/pipeline_seed_rate.rs` (new) | loss-rate checks and their selftests |
| `tests/pipeline_common/mod.rs` (new) | shared helpers, below |

`mod pipeline_common;` is compiled into three test crates that each use a part of it: put `#![allow(dead_code)]` at the top of `mod.rs`, or clippy with `-D warnings` fails. Then run `check-rust-file-size.js --tighten`.

## pipeline_common/mod.rs

```
moved as they are: test_entry, CRT053_QUERY, crt053_entry, crt053_seed_topic_filter

const EF_SEARCH: usize = 32;       // mirrors the private const in services/search.rs; keep equal
const REBUILD_LIMIT: usize = 5;    // total builds: first + 4 rebuilds (D-038)
const SINGLE_BUILD: usize = 1;     // 2-point fixtures
const RATE_BUILDS: usize = 10_000;
const RATE_LIMIT: usize = 200;     // 2.0 %. Never raise it to turn a red run green

// Fixture texts live once, so the e2e tests and the rate check embed the same points.
struct Point { title, content, topic }
const FOUR_POINTS  = [A, B, X, Y]          // embed order used today: a, b, x, y
const HEAD_POINTS  = [O, H, Z]             // embed order: o, h, z
const ACTIVE_POINTS = [S, SUCC, W]         // embed order: s, succ, w

fn missing_entries(index: &VectorIndex, query: &[f32], k: usize, allowed: &[u64]) -> Vec<u64>
    hits = index.search_filtered(query, k, EF_SEARCH, allowed).expect(..)
    return allowed ids not in hits

enum ModelAction { Run, Skip, Fail }
fn missing_model_action(ci_set: bool, model_present: bool) -> ModelAction     // pure
    model_present -> Run ; else ci_set -> Fail ; else Skip

async fn query_embedding(handle) -> Vec<f32>
    adapter.embed_entry("", CRT053_QUERY)  // unadapted, as search() embeds it before adaptation
```

### Reachability

```
async fn build_reachable<F, B>(name, max_builds, k, build: B) -> Option<F>
    where build() makes a NEW tempdir, store, harness, entries, embeddings and edges,
          and returns None when the harness is unavailable (model absent)
          F exposes: harness(), allowed_ids() (named seeds)
    handle = TestHarness::load_embed_handle().await?      ; q = query_embedding
    for n in 1..=max_builds:
        f = build().await?
        lost = missing_entries(f.harness().vector_index(), q, k, f.allowed_ids())
        lost empty -> return Some(f)
        if n < max_builds: println "rebuild <n> of <max_builds-1> for <name>: lost <seed names>"
    panic "<name>: seed <names> unreachable after <max_builds> build(s); see #1099"
```

- To make it testable, put the loop in a generic inner function `reach_loop(name, max_builds, build, probe, log)` that takes closures; `probe` returns the lost seed names. The real function passes the closures above.
- `allowed_ids` is what the search will use: `harness.store().query(crt053_seed_topic_filter())`, mapped to IDs. Expected seeds are all of them, also a deprecated A or O: if A is lost, X is absent for the wrong reason.
- `k` is the value the test passes to `search_with_filter` (10, or 12 in `retains_terminal_active_head`).

| Test | Points | max_builds |
|---|---|---|
| `excludes_deprecated_only_neighbor`, its `_control`, `supersession_false_positive_guard`, its `_control` | 4 | 5 |
| `retains_terminal_active_head` | 3 | 5 |
| `superseded_but_active_is_retained` | 3 | 5 |
| `all_seeds_deprecated_no_panic` | 2 | **1** |
| `proposed_seed_excluded`, `off_path_identical_to_baseline` | 2, 4 | no check; they assert only absence |

Each test body becomes: skip guard; `build_reachable(..)`; search; the existing assertions, unchanged.

### Loss rate

```
fn count_losses(builds: usize, build: impl FnMut(usize) -> Vec<u64>) -> usize
    // build(i) makes one fresh index and returns the allowed entries it lost
    count of i in 0..builds with a non-empty result

fn rate_exceeded(losses: usize, builds: usize) -> bool
    losses * RATE_BUILDS >= RATE_LIMIT * builds            // integer form of losses/builds >= 2.0 %
```

## pipeline_seed_rate.rs

One `#[tokio::test]` per rebuilt fixture: `loss_rate_retains_terminal_active_head`, `loss_rate_superseded_but_active`, `loss_rate_four_point_fixture`.

```
ci_set = std::env::var_os("CI").is_some()                // read only here
present = !skip_if_no_model()
handle = if present { load_embed_handle() } else { None }
match missing_model_action(ci_set, handle.is_some()):
    Fail -> panic "model missing in CI: the loss-rate check must run"
    Skip -> println "loss-rate check skipped: no model"; return
    Run  -> continue
embeddings = each point embedded ONCE with adapter.embed_entry(title, content); q = query_embedding
store = one SqlxStore in a tempdir, shared by all builds (never written)
ids = 1..=n ; allowed = ids of points with topic "k8s" ; k as in the e2e test
losses = count_losses(RATE_BUILDS, |_| {
    index = VectorIndex::new(store.clone(), VectorConfig::default())
    for each (id, emb) in embed order: index.insert_hnsw_only(id, index.allocate_data_id(), emb)
    missing_entries(index, q, k, allowed) })
println "<fixture>: losses=<n> of 10000, limit 200, <elapsed>"
assert !rate_exceeded(losses, RATE_BUILDS), "seed loss rate too high; see #1099. Do not raise the limit"
```

Import `VectorIndex` and `VectorConfig` from `unimatrix_core`. Check it is reachable from integration tests as a normal dependency; no new dependency is planned.

## Errors

Setup and store errors panic with context. A failed reachability or rate check fails the test. No retry in nextest.

## Key test scenarios

Selftests, all in `pipeline_seed_rate.rs` and none needing a model. (In `mod.rs` they would run once per test binary.)

| Test | Checks |
|---|---|
| `reachability_lost_seed_fails_after_five_builds` | permanent loss, max 5: exactly 5 builds, 4 rebuild lines, panic names seed and #1099 |
| `reachability_seed_in_fifth_build_passes` | 5 builds; a seed present in build 1 gives 1 build and no rebuild line |
| `reachability_two_point_fixture_never_rebuilds` | max 1, seed lost: 1 build, no rebuild line, panic |
| `reachability_requires_every_seed` | one of two seeds missing: lost, and that one is named |
| `rate_exceeded_boundary` | 0 and 199 of 10,000 false; 200 true |
| `count_losses_detects_five_percent` | real 2-point indexes with fixed vectors, every 20th build without the seed: exactly 500, `rate_exceeded` true; never omitted: 0. Two points, because 3 or more lose seeds at random |
| `missing_model_fails_when_ci_set` | `missing_model_action` for all four inputs |

- `reach_loop` takes its print function as an argument, so tests can count rebuild lines.
- `cargo nextest list` before and after: every old test name exists; additions are only the new checks.
- At least 1,000 repetitions of each affected test, no failure, rebuild count recorded.
