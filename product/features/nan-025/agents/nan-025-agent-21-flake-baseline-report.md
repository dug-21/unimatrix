# nan-025-agent-21-flake-baseline report

Task: D-048 flake baseline on origin/main (f6901acc) vs feature. Stopped per D-049.
Output: product/features/nan-025/testing/flake-baseline-d048.md

- main isolated x5: test_compact_search_consistency 4 pass / 1 fail; test_ac14_scenario_search_returns_non_empty_ranked_list 4 pass / 1 fail.
- main isolated x5 (bonus): test_self_search_50_entries 5/0; test_ac14_correlated_sweep_non_vacuous 5/0.
- main parallel-crate: 1 run per crate, all four pass. Runs 2-5 and all feature loops not run (D-049).
- No code edits, no issues, no commits. Worktree removed.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #4990 (bugfix-742 de-flake lessons), #6023 (nan-025 quarantine decision).
- Stored: nothing novel to store -- measurement only.
Unimatrix entries consulted: #4990, #6023
