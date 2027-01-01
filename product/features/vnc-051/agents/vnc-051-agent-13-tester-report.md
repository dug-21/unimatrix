# vnc-051-agent-13-tester Report: Stage 3c

Full results: `product/features/vnc-051/testing/RISK-COVERAGE-REPORT.md`. Tested commit: `14887a6f`; the local gates after the release build ran on `50feec99`, which adds only `STALLS.md`.

## Work done
- `product/test/infra-001/suites/test_lifecycle.py`: `test_snapshot_slug_round_trip_eval_run` (smoke), `test_snapshot_slug_eval_run_after_index_warning`, and helpers.
- All runs of Stage 3c, and the review of AC-16 and AC-22 to AC-26.

## Results (final rerun, D-110 to D-119 included)

| Run | Result |
|---|---|
| `just ci-pr`, `codex` off `PATH` (D-119) | exit 0, all gates PASS or WARN |
| `just rust-test` | 7713 passed, 0 failed; 3 quarantined tests not run |
| `just infra-smoke` | 57 passed |
| `just infra-suite "lifecycle edge_cases volume"` | 156 passed, 7 xfailed, 1 xpassed (all markers older than the branch) |
| `just t1-evidence` | PASS, run 53070637864; macOS PASS, run 53070637836; CI machinery changed (6 files) |
| `just docker-smoke` | `ALL GATES PASSED`, clean worktree |
| Negative control (D-086) | 38 passed, 0 failed |

Earlier full runs: `93e3f285` and `11cf017d`. In both, `ci-pr` ended with exit 1, only because of `codex` on `PATH` (#1158).

## For the scrum master
1. Small gap: no end-to-end test that an existing `<out>-shm` survives a failure during the SQLite write (`cli-dispatch.md` asks for it).
2. Two test-plan texts differ from the tests: `slug-mode.md` (`test_needed_space_unknown`) and `cli-dispatch.md` (`test_failed_database_copy_is_cleaned_up`).
3. AC-26: check the closing words when the PR is opened.
4. The `strace` change in `release.yml` (D-099) runs only at a tag.
5. `query_log` rows can be lost at a graceful stop. Outside this feature; no issue filed.

This agent filed no GitHub issue, and marked, skipped or deleted no test.

## Unimatrix entries consulted
#6542, #6526, #6527, #6536 (read in full, after the first run, to check the evidence against them), #6552 (before the second run), #6554 (before the results of the final run).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries, mostly retrospectives, none applied; context_search for harness patterns -- no match
- Stored: entry #6551 "infra-001 tests with their own HOME: use a short path, set the model cache, and wait for query_log before stopping" via context_store
