# nan-032-agent-5-node-floor Report (commit A, Node only)

Not committed, not pushed. Components: C5, C6, `ci-selftest` of C7, x64 matrices and pins of C1, Node default of C2, fixtures and selftests of C8 (commit A).

## Changed
- `.github/workflows/t1-jobs.yml`, `.github/workflows/t1-macos.yml`, `.github/actions/t1-provision/action.yml`
- `scripts/ci/t1-registry.json` (22 ids, 30 cells), `scripts/ci/t1-macos-leg.sh`, `justfile`
- `scripts/ci/test/{macos,macos-leg,registry}.test.js`, `scripts/ci/test/fixtures/gh-run-view-jobs.json` (30 jobs, `synthetic` key)
- `packages/unimatrix/package.json`, `packages/unimatrix/opencode-plugin/package.json`, `packages/test-package-structure.js`
- `README.md` (4 places), `docs/client-setup.md` (2), `.devcontainer/devcontainer.json`
- Comments only: `packages/unimatrix/test/{run-hook-client,check-zero-deps}.js`, `packages/unimatrix/test/hook-client/{run-hook-client,mcp-bridge}.test.js`

## Tests
| Check | Result |
|---|---|
| `just ci-selftest`, Node 18.20.8 / 22.24.0 / 24.24.0 | 394 pass, 0 fail, 0 skipped on each (393 before: 1 removed, 2 added) |
| `just node-hook-client`, Node 22 and 24 | 1036 pass, 0 fail, 1 skipped on each |
| `just node-package`, Node 22 and 24 | 1023 pass, 0 fail, 1 skipped on each |
| `just node-wiring-e2e`, Node 22 and 24 | 42 pass, 0 fail, 0 skipped on each |
| `just node-zero-deps`, `node-size`, `node-audit-suites`, `node-test-count` (Node 24) | pass; stripped 115425/115500, raw 203573/203700 |
| `just size-ratchet-gate` | PASS |
| `node packages/test-package-structure.js` | Node assertion passes, fails against `>=18`; 25 pass, 5 fail, same 5 as before the change |
| LE-2 no matching file / LE-3 failing file | exit 1 / exit 1 |
| LE-4, LE-5 | 18 test files, all directly in the directory, all expanded |
| One-off comparison (parsed YAML) | `needs`, matrices, pins, registry and fixture agree; macOS outputs equal the registry names; macOS steps sum to 16 min |
| Packed install, both packages | Node 20: `EBADENGINE` naming `>=22`, exit 0. Node 22, 24: none |

Removed case: "MW-20 Node 18 and 22 have no wiring suite"; MW-20 now loops over 22 and 24. Added: MA-1 with MA-3, and MA-2.
The skipped tests: `test_root_walk_windows_separators` (hook-client) and the real-binary Codex check, #1053 (package). Two package suites that need a server binary also skipped, because this worktree has no build.

## Issues
- Not run on Node 24: `init-temp-home`, `node-wiring-local`, `parity-layer2`, `negative-proof` (no server binary here). The T1 run of commit A is their first proof.
- Not run: the macOS leg on a real runner. Leg 22 time is still to be recorded; raise the limits only above 200 s.
- `packages/test-package-structure.js`: 5 failures that were there before (version 0.6.2, optional dependencies, skill list). Left alone as the pseudocode says.
- Departure: the `run-hook-client.js` comment says "Node 22 and 24" where the pseudocode says "Node 24"; measured, Node 22.24.0 fails on a directory too.
- Remaining 18/20 mentions, all test data: `evidence-skip.test.js:287` (old run), MA-2 (old record), the fixture's `synthetic` text.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- surfaced #6203 (`node --test <directory>`); #6020, #6203, #6221, #6227, #6232 read in full
- Stored: #6203 corrected to #6244 (Node 20 still walks a directory, Node 22 already fails; `failglob`) via context_correct

Unimatrix entries consulted: #6020, #6203, #6221, #6227, #6232
