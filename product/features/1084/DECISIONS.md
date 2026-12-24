# Decision Register — bugfix #1084

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve proposed fix (single INSERT…ON CONFLICT counter upsert on write_pool, drop Step 17 enqueue, StoreError::TopicDeliveryNotFound, architect notes)? | Approved | human | — | Restores #1084 expected behavior |
| D-002 | diagnosis | Backfill existing all-zero topic_deliveries rows? | No backfill; accepted gap (H4) | human | — | No production reader of the table |
| D-003 | diagnosis | File follow-ups for topic_deliveries reader-or-retire and ADR #865 Abandoned-session drift? | File both as separate issues | human | — | Out of #1084 scope |
| D-004 | verification | Classify the vector-search-returns-H test failure (unrelated to #1084, not in quarantine) as flaky/pre-existing? | Accepted as flaky; no repro required; no issue now — open a bug if it still flakes after the CI redesign | human | — | CI redesign in progress |
| D-005 | verification | Does D-004 stand given test_seed_filter_retains_terminal_active_head fails deterministically on T1 for d2735798 but passes on base? | D-004 withdrawn. Investigate root cause with bounded repro (CI-like conditions, this branch vs 6ac5c77f; check whether the test exercises Step 17) before merge | human | D-004 | Failure repeats with fix applied only |
| D-006 | verification | Handle Windows provisioning (unzip missing) and macOS no-runner T1 failures? | Rerun failed jobs once; if Windows provisioning fails again, waive Windows+macOS T1 jobs for this PR (H8). CI bug filed as #1092 | human | — | Infra, not this fix; CI redesign in progress |
