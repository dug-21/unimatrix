# nan-032-agent-3-cache-cleanup Report (C10, commit P)

Not committed, not pushed. `just ci-cache-purge apply` was not run.

## Changed
- New: `scripts/ci/ci-cache.js` (173 lines), `scripts/ci/test/ci-cache.test.js`, `.github/workflows/pr-cache-clean.yml`
- `justfile`: `ci-cache-usage`, `ci-cache-purge [apply]`, `ci-cache-pr-close`
- `scripts/ci/test-support/gh-stub.js`: paged caches, open PRs, check request, repository, deletes, failures; `runReader` takes `args`
- `scripts/ci/test-support/git-fixture.js`: `GITHUB_JOB` scrubbed

## Tests
- `just ci-selftest`: 393 pass, 0 fail, 0 skipped (362 before; 31 new). Node 18.20.8 only.
- `just size-ratchet-gate`: PASS (no Rust file changed). `just one-method-guard`: PASS.
- 12 deliberate breaks of `ci-cache.js`, each caught: ref comparison, URL encoding, completeness check, `--paginate`, main-branch / other-repository / shared-branch rules, fork protection, default branch, entry left, `apply`, open PR merge refs.
- Hook-client size gate: not run, no change there. No dependency change.

## Real repository, read only (2026-12-26)
- `just ci-cache-usage`: 42 entries, 11551251207 bytes; the API's `total_count` is also 42.
- `just ci-cache-purge`: keep 7 (2023416984 bytes, all on `main`), delete 35 (9527834223 bytes, 11 branches). Open PRs #1141 and #1052; neither has caches.
- `just ci-cache-purge aply`: exit 2.

## Departures from the pseudocode
- Extra arguments (`usage x`, `pr-close 12`, `purge apply x`) are exit 2.
- Stub additions: `failOn: 'relist'` and `raw`, for a failed second list and malformed rows.

## Issues
- Not proven here: `pr-cache-clean.yml` and a real `DELETE`. The YAML parses and was read against FR-40; the live proof is AC-26. The first real `DELETE` is the purge.
- The stub does not evaluate `--jq`. The three jq programs ran correctly on real data; their `not a list` branch was only checked with a similar expression.
- Remaining race: with more than 100 open PRs, a PR closing between two page requests could hide another open PR and the completeness check would not see it. The design has the same limit; there are 2 open PRs now.
- ARCH 9.5 states 43 entries and one open PR; the numbers have moved, as it expects. Use the list made at purge time.

## Rework: CP-2 failed once on T1 (run 51961967308)
- Cause: `ci-cache.js`, not the test helper or the stub. Node writes to a pipe without blocking; when the reader falls behind, the rest is queued and `process.exit` in `gate-lib.js` drops it. The test's pipe holds 171 (Node 24) to 278 (Node 18) such lines; CP-2 prints more.
- Real output was affected too: a piped list could lose its end and the marker, with an unchanged exit code. Deletions were not affected.
- Fix: `ci-cache.js` sets stdout to blocking before its first output. `_handle.setBlocking` is not a documented Node API; the new test fails if it stops working.
- New test: 3000 entries, pipe unread for two seconds (`lateReader` in `gh-stub.js`). Fails without the fix, passes with it.
- `ci-cache.test.js`: 32 pass on Node 18 and Node 24.24.0; 20 of 20 runs green on Node 18, four at a time with 32 busy loops on 16 cores.
- `just ci-selftest`: 433 pass, 0 fail, with the uncommitted commit C work in the tree.
- Not changed: other gates that use `gate-lib.js` have the same weakness if they print long lists; a fix in `gate-lib.js` would cover them all.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- surfaced #6233 and the scripts/ci testing pattern #6111; #6233, #6234, #6020 read in full
- Stored: entry #6242 "scripts/ci gh calls that delete: prove the list complete, and do not rely on the gh stub for --jq" via context_store
- Stored: entry #6247 "Node gate scripts lose piped stdout, marker included, when process.exit runs before a slow reader catches up" via context_store

Unimatrix entries consulted: #6233, #6234, #6020
