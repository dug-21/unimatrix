# nan-025-agent-17-canaries report

All 16 canaries are done. Evidence is in product/features/nan-025/testing/canary-evidence.md.

- PASS: 1-10, 12, 13, 14, 15, 16 (16 passes on its named gate; negative-proof scope was run=true, not the planned run=false).
- FAIL: 11. The negative-proof controls passed without the model cache (PASS, not ERROR). This needs triage: possible model fallback to a network download, so AC-13 is not shown by this canary.
- Batch 1 halt: feature HEAD 53d8da9c had a red negative-proof (HOME not under os.tmpdir()). That is fixed at 2db3de9b.
- Flakes: unimatrix-vector test_compact_search_consistency; unimatrix-server eval::corpus::fixtures_tests::test_ac14_scenario_search_returns_non_empty_ranked_list. Neither is quarantined.
- 15 branches used, all deleted along with worktrees and the tag. The feature branch was never pushed to.

Unimatrix entries consulted: #6022, #5998, #5915

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-025 ADR-003 (#6022), two-trigger pattern (#5998), CI-evidence lesson (#5915)
- Stored: nothing novel to store -- results are feature-specific; canary-11 defect goes to SM for triage
