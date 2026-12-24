# C10 pipeline-e2e-setup — Test Plan

Covers R-15, R-16; AC-17. Files: `tests/pipeline_e2e.rs`, `tests/pipeline_seed_filter_e2e.rs`, `tests/pipeline_common/mod.rs`, `tests/pipeline_seed_rate.rs`. All run in `just rust-test`.

## Reachability check (seam: `reach_loop(name, max_builds, build, probe, log)`)

PE-01 to PE-04 and PE-09 to PE-11 call the pure or generic functions, live in `pipeline_seed_rate.rs` and need no model. `log` is a closure, so rebuild lines are counted, not scraped. PE-01 and PE-03 also show that no build follows the last allowed one.

- PE-01 `reachability_lost_seed_fails_after_five_builds`: a build that never yields the seed, 5 allowed: exactly **5** build calls, 4 rebuild lines, failure names the seed and #1099.
- PE-02 `reachability_seed_in_fifth_build_passes`: present only in build 5: passes after 5 calls. Present in build 1: one call and no rebuild line.
- PE-03 `reachability_two_point_fixture_never_rebuilds`: 1 allowed, seed lost: fails after **one** call, prints no rebuild line, names the seed.
- PE-04 `reachability_requires_every_seed`: two seeds expected, one missing: treated as lost, and that one is named.
- PE-05 (REV): each test's allowed builds match ARCHITECTURE section 8: 5 for the four A, B, X, Y tests, `retains_terminal_active_head` and `superseded_but_active_is_retained`; 1 for `all_seeds_deprecated_no_panic`. The probe uses the same index call, `ef` and allowed IDs as the test's search. `proposed_seed_excluded` and `off_path_identical_to_baseline` assert only absence and are listed as such.

## Loss-rate check

- PE-06 `loss_rate_retains_terminal_active_head`, PE-07 `loss_rate_superseded_but_active`, PE-08 `loss_rate_four_point_fixture`: 10,000 fresh builds each, fewer than 200 losses, count printed. Embeddings, `ef` and allowed IDs come from the same shared code as the tests, not copies.
- PE-09 `rate_exceeded_boundary`: 199 of 10,000 false; 200 true; 0 false.
- PE-10 `count_losses_detects_five_percent`: the build function makes **real 2-point indexes** from fixed vectors and uses `missing_entries`. Omitting the seed from every 20th build gives exactly 500 of 10,000, and `rate_exceeded` is true. Never omitting it gives exactly 0. Both numbers need 2 points: an index of 3 or more loses seeds at random (#6061).
- PE-11 `missing_model_fails_when_ci_set`: `missing_model_action(ci_set, model_present)` over all four inputs: model present gives `Run` with and without `CI`; absent gives `Fail` with `CI` and `Skip` without. No test changes the process environment. REV: the three rate tests take their decision only from this function.

In CI these tests must have run, not returned early: the printed loss counts appear in the log (R).

## Split

- PE-12 (CHK): `cargo nextest list -p unimatrix-server` before and after: the set of test names, ignoring the binary name, is a superset. Additions are only those above. Attach the diff to the coverage report. Assertions of moved tests are unchanged (`git diff --color-moved`).
- PE-13: `just size-ratchet-gate` passes with a tightened `pipeline_e2e.rs` baseline; no raise approved. New files are under 1,000 lines.
- PE-14: `bash product/test/infra-002/check-workspace-link-smoke.sh` exits 0 with the two extra test binaries.

## Repetitions (CHK, once)

- PE-15: `cargo nextest run -p unimatrix-server --test pipeline_seed_filter_e2e --stress-count 1000 --no-capture -E '<affected tests>'`: 0 failures in at least 1,000 runs **per test**. Report per test: fixture, points, allowed builds, repetitions, failures, rebuild count. About 0.7% rebuilds is expected on 3 points; zero rebuilds in 1,000 runs means the probe is not measuring and must be explained.

## Real

- R-15 s7: on the feature branch the three rate checks ran in `rust-test`, were neither skipped nor quarantined, with durations from JUnit. `quarantine.json` gains no entry for these tests.
- REV: no change under `crates/*/src` for this component; the limit is 200 and is not configurable.
