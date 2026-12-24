# nan-031-agent-16-prune-guard

Unimatrix entries consulted: #6099, #6105

## Changed (D-057, not committed)
- `scripts/ci/noncode-prune.sh`: refuses (exit 2, nothing deleted) unless both `CI=true` and `GITHUB_ACTIONS=true`.
- `scripts/ci/test-support/git-fixture.js`: `cleanEnv()` also drops `GITHUB_ACTIONS`, so a test on a runner controls it.
- `scripts/ci/test/prune.test.js`: PR-02 covers each variable unset, empty, `false` and `1` while the other is `true`, and both unset. Each case checks that nothing was deleted or marked.

## Tests
- Old guard, new tests: 22 pass, 1 fail ("GITHUB_ACTIONS is exactly true, with CI=true": exit 0, `pruned=8` in the temp repo).
- New guard: 23/23, in a plain shell and with both variables exported.
- `just ci-selftest`: 362/362.
- `just ci-pr` not run in full; `ci-pr.sh` does not call the prune.
- The prune ran only in temporary repositories.

## Callers
- Only `just t1-prune-noncode`, called only by `t1-provision/action.yml`. Every use of that action is in `t1-jobs.yml` or `t1-macos.yml`. GitHub sets both variables on every runner OS; no workflow or CI script overrides them.
- `ci-pr.sh` and the negative-proof scripts do not call it.
- Not seen on a real runner yet; the next T1 run shows it.

## Issues
- The change is in `scripts/ci/**`, so DD-9 (ADR-010 #6105) requires the stand-in rebuild and repeated steps.
- `RISK-TEST-STRATEGY.md`, `test-plan/provisioning.md`, `test-plan/OVERVIEW.md` still say `CI=true` only. Not edited.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR-003 #6099 and ADR-010 #6105 apply
- Stored: nothing novel to store -- the guard belongs to ADR-003, and scrubbing runner variables in fixtures is already in the test plan
