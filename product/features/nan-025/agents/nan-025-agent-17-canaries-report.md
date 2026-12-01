# nan-025-agent-17-canaries report

Halted after batch 1 (canaries 1-4) per instruction to report feature-HEAD T1 red immediately. Evidence: product/features/nan-025/testing/canary-evidence.md.

- Canaries 1, 2, 4: PASS. Canary 3: INVALID (my target file is excluded by run-hook-client.js); redo on the same branch name.
- Feature HEAD run 46713309520 red: negative-proof case b control ERROR (HOME not under os.tmpdir(); RUNNER_TEMP vs /tmp), and macOS cells cancelled after ~60 min queued.
- Unrelated flake seen: unimatrix-vector test_compact_search_consistency (canary 1 run), not quarantined.
- All 4 branches and worktrees deleted. Feature branch untouched.

Unimatrix entries consulted: #6022, #5998, #5915

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-025 ADR-003 trigger split (#6022), two-trigger pattern (#5998), CI evidence lesson (#5915)
- Stored: nothing novel to store -- run halted before canaries completed; findings are feature-specific defects
