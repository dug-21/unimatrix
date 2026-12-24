# Agent Report: nan-031-agent-12-tester-final

Phase: Test Execution (Stage 3c), finishing an interrupted session. Results: `testing/RISK-COVERAGE-REPORT.md`.

Unimatrix entries consulted: #6115, #6113, #6105, #2758

## Done by this agent
- `just ci-pr` on `42c1ba05`: first run exit 2 (`pytest` missing locally); after `just py-deps` in a scratch virtual environment, exit 0, 25 PASS and 3 WARN.
- Workspace link smoke exit 0. UC-12: 600 file runs, 0 failures. `reachability_requires_every_seed`: 3,000 runs, 0 failures.
- `just t1-evidence` PASS on `1f9ed1e0` (run 51596362440) and `8453fc05` (run 51598662483). macOS was `pending` on both, which is not a pass.
- Checked cited runs, timings, loss counts, image version, PR #1100, #1051 and the #1068 comment against GitHub. Not every figure was rechecked, for example the per-suite Node counts.
- Gate 3c rework 1: R-16 test-name comparison run and attached. 5,006 names before, 5,017 after (with the W-3 guard), none lost.
- D-051, Gate 3b W-3: guard test `every_rate_check_is_selected_by_the_printing_override` added to `crates/unimatrix-server/tests/pipeline_seed_rate.rs`. It fails on a renamed test, a wrongly named new check and three override changes; every mutation was reverted. `rust-test` PASS, 7,249 passed. Nothing under `scripts/ci`, `.github` or `justfile` changed.

The canaries, the stand-in steps and the one-time checks were run by the interrupted session, not by this agent.

## Corrected in the evidence files
- Seed-test repetitions: two conflicting figures without a record (1,500 and 2,614) replaced by the 3,000 observed runs.
- Loss counts of run 51502558225 added; duration range corrected to 1.2 to 4.6 s.
- Local `parity-layer2` p95 replaced by the observed value (9.60 ms sync, 1.81 ms fnf).

## Open
- Gaps and limits: see the coverage report. W-3 is closed by this agent and W-4 by uni-js-dev (D-051). Checked here: `node-test-count` PASS, 67 suites, 1,470 tests, with `platform-modes.test.js` (11) also added. By my own count 33 suites older than nan-031 stay unlisted, and 13 listed suites exceed their baseline by 171 cases in total.
- UC-07 assertion messages were not added to the exposed test bodies (agent-5 report; noted by Gate 3c).
- The D-051 change needs a full `ci-pr` and a T1 run on its commit.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 16 entries; #2758 applied (check claims against evidence before accepting PASS). ADRs #6115, #6113 and #6105 read with context_get.
- Stored: nothing novel to store -- the only new problem was a missing local dependency, and the gate already names its fix.
