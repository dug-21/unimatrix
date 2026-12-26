# nan-032-agent-9-canaries Report (C9: K1, K2, K4, K5, AC-26)

Finished 2026-12-26T16:47:10Z. Not committed. Full record: `testing/canaries.md`.

| Canary | T1 run | Result |
|---|---|---|
| Base d85ab137 | 51971875914 | green |
| K1 | 51973601374 | as expected |
| K2 | 51973604827 | as expected |
| K4 queued, cancelled | 51973608307 | red and blocking as required; deviations D-042, D-043 |
| K5 stand-in | 51973612528 | green |
| K5 docs-only | 51973616330 | as expected, evidence exit 3 |
| AC-26 | pr-cache-clean 51977483425 | `PASS pr=1149 deleted=2`, nothing else deleted |

- AC-07, AC-10, AC-24, AC-26: shown.
- The first base 42ac974d (run 51967738142) was red on `rust-test-arm64` (#1143, D-041), so nothing was pushed from it.
- K5 capture: `scope-skip-run.json` from run 51973616330, committed by the leader in ed0d1fcd.
- Clean-up done: no `canary/*` branch on the remote, no canary cache, PR #1149 closed unmerged, worktrees removed.
- Left alone: the stale local tracking ref `origin/canary/nan-032-dryrun` of the dry run.

## Files
- `product/features/nan-032/testing/canaries.md`
- `product/features/nan-032/agents/nan-032-agent-9-canaries-report.md`

## Tests
- `just ci-selftest`, Node 18 local: 433 of 433 on K4, on the stand-in, and on the docs-only checkout with the capture in place.
- Size gate not run: `lib/hook-client/` untouched.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6105, #6128, #6233 applied
- Stored: entry #6249 "Cancelling a GitHub Actions run gives the dependents of an unfinished job the result cancelled, not skipped"

Unimatrix entries consulted: #6105, #6128, #6233
