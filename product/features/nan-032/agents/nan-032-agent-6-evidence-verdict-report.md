# nan-032-agent-6-evidence-verdict Report (commit B)

Not committed, not pushed. Components: C3, C4, `full-proof` output of the x64 `negative-proof` job (C1), selftests of C8 (commit B).

## Changed
- `scripts/ci/t1-evidence.js`: limit 15 or 20 from `full_proof`, cache state per build, `?` for a negative time, row width 62
- `scripts/ci/t1-verdict.js`: `cacheStates` (replaces `cacheState`), `fullProof`, manifest fields `cache_builds` and `full_proof`, "consumers skipped" per build, row width 24
- `.github/workflows/t1-jobs.yml`: one output line
- `scripts/ci/test-support/gh-stub.js`: `fullRun()` manifest has the new fields
- `scripts/ci/test/{verdict,evidence-skip,main-status}.test.js`

## Tests
| Check | Result |
|---|---|
| `just ci-selftest`, Node 18.20.8 and 24.18.1 | 409 pass, 0 fail, 0 skipped on each (394 before) |
| `just size-ratchet-gate` | PASS, base 37413850 |
| Nine one-line faults put into the two scripts, one at a time | each fails the selftests |
| E-2, E-4, E-7, RR-08, RR-47 compared with HEAD | unchanged |
| `t1-runs.js`, `t1-main-status.js` | unchanged |

Rewritten: RR-14, V-6, VC-01, VC-15. The old RR-14 inputs (`odd` cache, no manifest, missing time, exactly 15 min) are covered by RR-14 and DL-6 to DL-9.
Added: VA-2 to VA-6, DL-4 to DL-10, EV-1 to EV-3, EV-9 (column only), a `main` run waiting only for `latency`, column alignment, a graph without arm64 jobs.
The arm64 verdict cases use a registry built in the test (x64 jobs plus the 11 arm64 ids), so they hold before and after commit C.

## Issues
- Until commit C a real run prints `cache unknown (build <state>, build-arm64 unknown)`, and `full_proof` is `true` or `null`, as the pseudocode states. No commit B run can count as warm.
- Left for commit C, because they need arm64 cells in the registry and fixtures: EV-5, EV-7, EV-8, the 15-row count of EV-9, SF-1 to SF-6.
- The `full-proof` output was checked only by parsing the YAML; the T1 run of commit B is its first proof.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6111 (reader fixtures depend on HEAD) and #6114 (`abandoned` results) were relevant
- Stored: nothing novel to store -- the rules are in ADR #6229, the fixture technique in #6111

Unimatrix entries consulted: #6020, #6228, #6229
