# Canary Evidence: nan-025 (D-027, D-030, D-034)

Base: feature/nan-025 @ 53d8da9c. Status: **HALTED after batch 1**. Feature HEAD T1 is red for reasons unrelated to canaries (see below), so further canaries would be confounded. Branches used: 4 of 16.

| # | Branch | Change | Run | Expected | Observed | Result | Branch deleted |
|---|--------|--------|-----|----------|----------|--------|----------------|
| 1 | canary/nan-025-01-fmt | unformatted `pub const` in unimatrix-core lib.rs | [46713708820](https://github.com/dug-21/unimatrix/actions/runs/46713708820) | rust-fmt red, verdict red | rust-fmt failure, t1-verdict failure; also rust-test red from unrelated flake `unimatrix-vector index::tests::test_compact_search_consistency` | PASS (flake noted) | yes |
| 2 | canary/nan-025-02-clippy | `x == x` (clippy eq_op) in unimatrix-core | [46713721470](https://github.com/dug-21/unimatrix/actions/runs/46713721470) | rust-clippy red, verdict red | rust-clippy failure, t1-verdict failure | PASS | yes |
| 3 | canary/nan-025-03-hook-client-assert | failing assert appended to `hook-client/benchmark-spawn.test.js` | [46713735755](https://github.com/dug-21/unimatrix/actions/runs/46713735755) | all 12 node-hook-client cells red | all executed cells green | INVALID (canary error: file is in run-hook-client.js DEFAULT_EXCLUDE). Re-run needed on same branch name with a non-excluded file | yes |
| 4 | canary/nan-025-04-unit-test-fail | `assert_eq!(1, 2)` test in unimatrix-core | [46713749706](https://github.com/dug-21/unimatrix/actions/runs/46713749706) | rust-test red | rust-test failure (`unimatrix-core canary_04::canary_04_deliberate_failure`), t1-verdict failure | PASS | yes |
| 5-16 | — | not run | — | — | — | NOT RUN (halted) | n/a |

## Feature HEAD T1 red (unrelated to canaries)

Run [46713309520](https://github.com/dug-21/unimatrix/actions/runs/46713309520) on 53d8da9c: conclusion failure.

1. `t1 / negative-proof` failure: case b control setup ERROR.
   ```
   T1-GATE init-temp-home-setup ERROR home NFR-05: test HOME is not under os.tmpdir()
   case b: control setup did not PASS
   T1-GATE negative-proof ERROR b control setup did not PASS
   ```
   negative-proof.sh creates its work dir under `$RUNNER_TEMP`; init-temp-home.js requires HOME under `os.tmpdir()` (/tmp on runner). Mismatch.
2. macOS cells cancelled with no steps after ~60 min queued (node-package macos 20/22, node-hook-client macos 20, latency macos 22). Same pattern on every canary run: macOS runner capacity / job timeout. Canary 3's "no sibling cancelled" expectation cannot pass while this persists.
