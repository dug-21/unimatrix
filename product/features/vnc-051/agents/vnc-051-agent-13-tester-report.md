# vnc-051-agent-13-tester Report: Stage 3c

Full results: `product/features/vnc-051/testing/RISK-COVERAGE-REPORT.md`. Tested commit: `93e3f285`.

## Work done
- `product/test/infra-001/suites/test_lifecycle.py`: `test_snapshot_slug_round_trip_eval_run` (smoke), `test_snapshot_slug_eval_run_after_index_warning`, and helpers.
- All runs of Stage 3c, and the review of AC-16 and AC-22 to AC-26.

## Results

| Run | Result |
|---|---|
| `just rust-test` | 7702 passed, 0 failed; 3 quarantined tests not run |
| `just infra-smoke` | 57 passed |
| `just infra-suite "lifecycle edge_cases volume"` | 156 passed, 7 xfailed, 1 xpassed (all markers older than the branch) |
| `just ci-pr` | exit 1: `node-package` failed, all other gates PASS or WARN |
| `just t1-evidence` | PASS, run 53047071484; macOS PASS, run 53047071311; CI machinery changed (5 files) |
| `just docker-smoke` | `ALL GATES PASSED`, clean tree |
| Negative control (D-086) | 38 passed, 0 failed |

## For the scrum master
1. `ci-pr` is not green in this container: `test_wire_codex_not_detected_yields_skipped_leg` finds the installed `codex` on `PATH`. It passes with `codex` hidden, and in T1. Disposition needed.
2. AC-19 needs a decision: SQLite deletes existing `<out>-journal` and `<out>-wal` files in local mode (Gate 3b W1).
3. D-106: the sweep test is quarantined, so no green gate covers it.
4. AC-26: check the closing words when the PR is opened.
5. `query_log` rows can be lost at a graceful stop. Outside this feature; no issue filed.

No GitHub issue was filed, and no test was marked, skipped or deleted.

## Unimatrix entries consulted
#6542, #6526, #6527, #6536 (read in full, after the runs, to check the evidence against them).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries, mostly retrospectives, none applied; context_search for harness patterns -- no match
- Stored: entry #6551 "infra-001 tests with their own HOME: use a short path, set the model cache, and wait for query_log before stopping" via context_store
