# nan-031-agent-6-pipeline-e2e-setup Report (C10)

## Files
- `crates/unimatrix-server/tests/pipeline_e2e.rs` (406 lines, was 1,168)
- `crates/unimatrix-server/tests/pipeline_seed_filter_e2e.rs` (new, 481)
- `crates/unimatrix-server/tests/pipeline_seed_rate.rs` (new, 274)
- `crates/unimatrix-server/tests/pipeline_common/mod.rs` (new, 355)
- `scripts/ci/rust-size-baseline.json` (`pipeline_e2e.rs` entry removed by `--tighten`; no other change)
- `scripts/ci/nextest.toml` (output override for `loss_rate_*`)
- `scripts/ci/test/quarantine.test.js` (the committed-overrides test only)

No change under `crates/*/src`.

## Test results
| Check | Result |
|---|---|
| Three `pipeline_*` binaries | 26 passed, 0 failed |
| `just rust-test` | PASS: 7,248 passed, 0 failed, 37 skipped |
| First `just rust-test`, during the stress run | 2 failed, both wall-clock assertions outside C10: `test_select_4mib_under_50ms`, `test_large_report_performance`. Both passed in the rerun after the stress run ended |
| Clippy `-D warnings` on the three test targets | clean (workspace-wide clippy not run) |
| `cargo fmt -p unimatrix-server --check` | clean |
| PE-12 test names | 5,006 before, 5,016 after; none removed; 10 added, all from the test plan |
| PE-13 size gate, enforce | PASS, no raise |
| PE-14 link smoke | exit 0 |
| Missing model (empty HOME) | `CI` set: fails. `CI` unset: skips |

### Loss rate (10,000 builds, limit 200)
| Fixture | Losses | Time |
|---|---|---|
| four points | 35 | 3.5 s |
| retains_terminal_active_head | 70 | 2.3 s |
| superseded_but_active | 30 | 2.3 s |

All inside the ADR-009 baseline ranges.

### PE-15 repetitions (AC-17)
Run once, from a nextest archive, 8 threads, 2,347 s. 7,000 runs, 0 failures, 0 model skips. Every rebuild was a first rebuild; no fixture needed a third build.

| Test | Points | Allowed builds | Repetitions | Failures | Rebuilds |
|---|---|---|---|---|---|
| excludes_deprecated_only_neighbor | 4 | 5 | 1,000 | 0 | 3 |
| excludes_deprecated_only_neighbor_control | 4 | 5 | 1,000 | 0 | 3 |
| supersession_false_positive_guard | 4 | 5 | 1,000 | 0 | 5 |
| supersession_false_positive_guard_control | 4 | 5 | 1,000 | 0 | 6 |
| retains_terminal_active_head | 3 | 5 | 1,000 | 0 | 7 |
| superseded_but_active_is_retained | 3 | 5 | 1,000 | 0 | 7 |
| all_seeds_deprecated_no_panic | 2 | 1 | 1,000 | 0 | 0 (never allowed) |

`proposed_seed_excluded` and `off_path_identical_to_baseline` assert only absence and have no check.

## Issues
1. **Loss counts in the CI log: fixed.** `scripts/ci/nextest.toml` has a `success-output = "final"` override for the three `loss_rate_*` tests. Checked with the `ci` profile and with `just rust-test` (PASS, 7,248 passed): the printed log shows 69, 32 and 35 losses of 10,000. JUnit still omits the counts. The selftest in `quarantine.test.js` that allowed no overrides now requires exactly this one override with only these two keys; adding `retries`, a `test-group` or a second override to a copy made it fail. `quarantine.test.js`: 26 passed. `just ci-selftest`: 358 passed, 1 failed, outside this component (`RR-07c`, evidence tests, being edited concurrently).
2. **Pseudocode table error.** It gives `k` = 12 only for `retains_terminal_active_head`; the existing `superseded_but_active` test also uses 12. The code keeps 12 for the test, its probe and its rate check.

## Differences from the pseudocode
- `build_reachable` takes a declarative `Topology` instead of a generic build closure. `reach_loop` is generic as specified.
- `--no-capture` was replaced by `--success-output immediate` for PE-15, because `--no-capture` runs tests serially.
- The 4-point fixtures are now stored in embed order (A, B, X, Y; was B, A, Y, X), so entry IDs differ. Embed order is unchanged.
- `off_path_identical_to_baseline` uses the shared fixture builder. Assertions of all moved tests are unchanged.

Unimatrix entries consulted: #6098, #6061 (read in full); #5381, #4918, #6044 seen only as references.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6061 (hnsw_rs unreachable points) and #6098 (ADR-009) applied
- Stored: entry #6107 "nextest hides passing tests' println: a "count is printed" evidence requirement is not met in CI logs or JUnit by default" via context_store (category pattern)
