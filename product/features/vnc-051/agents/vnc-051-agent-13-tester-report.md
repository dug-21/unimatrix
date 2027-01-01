# vnc-051-agent-13-tester Report: Stage 3c

Full results: `product/features/vnc-051/testing/RISK-COVERAGE-REPORT.md`. Tested commit: `11cf017d`.

## Work done
- `product/test/infra-001/suites/test_lifecycle.py`: `test_snapshot_slug_round_trip_eval_run` (smoke), `test_snapshot_slug_eval_run_after_index_warning`, and helpers.
- All runs of Stage 3c, and the review of AC-16 and AC-22 to AC-26.

## Results (rerun on `11cf017d` after D-110)

| Run | Result |
|---|---|
| `just rust-test` | 7709 passed, 0 failed; 3 quarantined tests not run |
| `just infra-smoke` | 57 passed |
| `just infra-suite "lifecycle edge_cases volume"` | 156 passed, 7 xfailed, 1 xpassed (all markers older than the branch) |
| `just ci-pr` | exit 1: `node-package` failed, all other gates PASS or WARN |
| `just t1-evidence` | PASS, run 53061763024; macOS PASS, run 53061762878; CI machinery changed (5 files) |
| `just docker-smoke` | `ALL GATES PASSED`, clean worktree |
| Negative control (D-086) | 38 passed, 0 failed |

The first full run was on `93e3f285`, with the same result for every gate.

## For the scrum master
1. `ci-pr` is not green in this container: `test_wire_codex_not_detected_yields_skipped_leg` finds the installed `codex` on `PATH`. With the human.
2. AC-19 needs a decision: SQLite deletes existing `<out>-journal` and `<out>-wal` files in local mode (Gate 3b W1). Nothing up to D-113 covers it.
3. No test reaches the refusal "cannot determine the space needed", in either mode.
4. D-106: the sweep test is quarantined, so no green gate covers it. All 9 `bridge::tests` passed.
5. AC-26: check the closing words when the PR is opened.
6. `query_log` rows can be lost at a graceful stop. Outside this feature; no issue filed.

No GitHub issue was filed, and no test was marked, skipped or deleted.

## Unimatrix entries consulted
#6542, #6526, #6527, #6536 (read in full, after the first run, to check the evidence against them), #6552 (before the rerun results).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries, mostly retrospectives, none applied; context_search for harness patterns -- no match
- Stored: entry #6551 "infra-001 tests with their own HOME: use a short path, set the model cache, and wait for query_log before stopping" via context_store
