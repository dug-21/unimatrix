# Decision Register — bugfix #1084

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve proposed fix (single INSERT…ON CONFLICT counter upsert on write_pool, drop Step 17 enqueue, StoreError::TopicDeliveryNotFound, architect notes)? | Approved | human | — | Restores #1084 expected behavior |
| D-002 | diagnosis | Backfill existing all-zero topic_deliveries rows? | No backfill; accepted gap (H4) | human | — | No production reader of the table |
| D-003 | diagnosis | File follow-ups for topic_deliveries reader-or-retire and ADR #865 Abandoned-session drift? | File both as separate issues | human | — | Out of #1084 scope |
| D-004 | verification | Classify the vector-search-returns-H test failure (unrelated to #1084, not in quarantine) as flaky/pre-existing? | Accepted as flaky; no repro required; no issue now — open a bug if it still flakes after the CI redesign | human | — | CI redesign in progress |
| D-005 | verification | Does D-004 stand given test_seed_filter_retains_terminal_active_head fails deterministically on T1 for d2735798 but passes on base? | D-004 withdrawn. Investigate root cause with bounded repro (CI-like conditions, this branch vs 6ac5c77f; check whether the test exercises Step 17) before merge | human | D-004 | Failure repeats with fix applied only |
| D-006 | verification | Handle Windows provisioning (unzip missing) and macOS no-runner T1 failures? | Rerun failed jobs once; if Windows provisioning fails again, waive Windows+macOS T1 jobs for this PR (H8). CI bug filed as #1092 | human | — | Infra, not this fix; CI redesign in progress |
| D-007 | verification | D-005 outcome: does test_seed_filter_retains_terminal_active_head implicate the fix? | No. Fails 3/400 on both base and branch; test never reaches Step 17; root cause hnsw_rs 0.3.3 defect (#1099). 0/400 post-merge with main (fixture rebuild masks it) | uni-zero-bugfix | D-005, #1099 | Equal base/branch rate; no Step 17 path |
| D-008 | review | Track context_cycle_review missing require_cap (pre-existing, H1)? | File issue #1115 | human | — | Out of #1084 scope |
| D-009 | review | Track low security residuals (public upsert_topic_delivery, unretried counter write)? | File issue #1116 | human | — | Non-blocking |
| D-010 | merge | Merge PR #1114? | Merge per /uni-git (rebase) | human | — | H6 |
| D-011 | merge | T1 rust-test failure on docs-only HEAD 1503075e (test_load_graph_undercounts_retained_points_searchable, unimatrix-vector untouched; same code green at 739966ba) — classify pre-existing (H8)? | Rerun failed job once; merge on pass. Evidence added to #1099 | human | #1099 | Known hnsw_rs unreachable-entry defect |
