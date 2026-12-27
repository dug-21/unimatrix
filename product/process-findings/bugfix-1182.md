# Process findings — bugfix-1182

- [ ] `.claude/agents/uni/uni-tester.md:285` — `just ci-pr` listed with no wait method; tester sleep-polled output files (50 sleeps vs mean 8.4) → run `just ci-pr` / `just infra-suite` with `run_in_background` and wait for the exit notification (#6147)
- [ ] `product/test/infra-001/tests/test_eval_offline.py` — no CI job runs it; 4 tests failed unnoticed since nan-010 → extend #1180 to add it to a `just` recipe or the orphan-suite guard (#5787)
- [ ] `context_cycle_review` `coordinator_respawns` — appears to count SendMessage resumes at human checkpoints (8 flagged, unverified) → count only new SM spawns
