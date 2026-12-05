# Flake Baseline (D-048) — FINAL (stopped per D-049)

main = origin/main f6901acc (clean detached worktree, separate CARGO_TARGET_DIR, toolchain 1.89.0). feature = feature/nan-025 HEAD (read-only).

| Test | Tree | Mode | Runs | Pass | Fail |
|------|------|------|------|------|------|
| vector `index::tests::test_compact_search_consistency` | main | isolated (`--exact`) | 5 | 4 | 1 |
| server `eval::corpus::fixtures_tests::test_ac14_scenario_search_returns_non_empty_ranked_list` | main | isolated | 5 | 4 | 1 |
| vector `index::tests::test_self_search_50_entries` (bonus) | main | isolated | 5 | 5 | 0 |
| server `eval::runner::sweep_tests::test_ac14_correlated_sweep_non_vacuous` (bonus) | main | isolated | 5 | 5 | 0 |
| vector tests (both) | main | parallel-crate (`cargo test -p unimatrix-vector`) | 1 | 1 | 0 |
| server tests (both) | main | parallel-crate (`cargo test -p unimatrix-server`, run interrupted after both targets reported) | 1 | 1 | 0 |
| all four | main | parallel-crate runs 2-5 | 0 | not run: stopped per D-049 | - |
| all four | feature | isolated / parallel-crate / nextest ci | 0 | not run: stopped per D-049 | - |

## Failure excerpts (main)

compact_search_consistency, isolated run 4:
```
panicked at crates/unimatrix-vector/src/index.rs:1246:9:
expected ≥4/5 results to match after compaction (got 3/5): before={1, 43, 58, 50, 51} after={51, 1, 52, 29, 43}
```

ac14_scenario_search, isolated run 5:
```
panicked at crates/unimatrix-server/src/eval/corpus/fixtures_tests.rs:248:5:
non-vacuous AC-14: both rank_below anchors must be present in results (dep=1009, act=1008, returned=[1006, 1000, 1014, 1018, 1012, 1016, 1011, 1010, 1013, 1002, 1015, 1003, 1001, 1019, 1017, 1005, 1004, 1007, 1009])
```

## Observation
Both target tests have failed on main with no feature changes present (1/5 each, isolated).

Main parallel-crate: 1 run per crate, all four targets passed. No feature-tree runs (stopped per D-049). Scratchpad worktree removed.
