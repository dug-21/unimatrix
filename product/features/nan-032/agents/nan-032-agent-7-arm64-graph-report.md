# nan-032-agent-7-arm64-graph Report (commit C)

Not committed, not pushed. Components: C1, C2, C7 (`ci-pr.sh`), C8 (commit C part, and the selftests left over from commit B).

## Changed
- `.github/workflows/t1-jobs.yml`: 11 `-arm64` jobs with `steps: *<id>-steps`, arm64 `latency` cell, verdict `needs`, artifact names by `runner.arch`, `T1_GRAPH`
- `.github/actions/t1-provision/action.yml`: Python 3.11 before `ort-install` on ARM64, `save-if` (ADR-003 #6234), artifact by `runner.arch`
- `scripts/ci/tools-check.js`: runner-architecture and `openssl` checks
- `scripts/ci/t1-registry.json`: 33 ids, 45 cells
- `scripts/ci/ci-pr.sh`: names the Linux architecture not run locally
- `scripts/ci/test/fixtures/{gh-run-view-jobs,scope-skip-run}.json`: 45 and 33 jobs, both with a top-level `synthetic` text. Added jobs have ids from 900000000001. The skip manifest also has the new fields and the 11 gates
- `scripts/ci/test/tools-check.test.js` (new); `{registry,evidence,evidence-skip,scope}.test.js`

## Tests
| Check | Result |
|---|---|
| `just ci-selftest`, Node 18.20.8, this worktree | 432 pass, 0 fail, 0 skipped (409 before) |
| `just ci-selftest`, Node 24.18.1, clone holding HEAD plus only this change, twice | 432 pass, 0 fail, 0 skipped each time |
| `just ci-selftest`, Node 24.18.1, this worktree | 431 pass, **1 fail: CP-2** (see Issues) |
| `just size-ratchet-gate`, `just one-method-guard` | PASS |
| `CI=true GITHUB_JOB=rust-test T1_GRAPH=true just tools-check` | PASS, 1.3 s; with `rust-test-arm64`: exit 2 `wrong-arch` |
| 12 one-line faults in `tools-check.js`, `ci-pr.sh`, registry, one at a time | each fails the selftests |
| Workflow parsed and compared (one-off script, not kept) | see below |

The one-off script confirmed: registry ids, cells, matrices and verdict `needs` agree; each arm64 job shares its own x64 job's step list and has the same condition, timeout, strategy keys and outputs; `needs` are as in the pseudocode table; `persist-credentials: false` in every checkout; no `${{` in any `run:`; no merge key; no job-level `env` or `permissions`. x64 jobs that changed: build, rust-test, infra-smoke (artifact names), latency (cell), t1-verdict (`needs`).

W-3: T-6 runs by process for every checked id this machine's architecture can run; the other ids are covered by `opensslApplies`.

Changed existing tests: RR-09 now matches job ids exactly (its prefix match also caught `node-package-arm64`) and covers the arm64 Node jobs; SC-36 has a stub `uname`; EV-9 counts 15 arm64 rows; WG-03 reports client jobs missing from the registry; E-1 title only. E-2, E-4, E-7, RR-08, RR-47 are unchanged.

## Issues
- **Another agent edited this worktree at the same time**: `ci-cache.js`, `gh-stub.js`, `ci-cache.test.js` (14:52Z) are not part of commit C. I did not touch them.
- CP-2 (`ci-cache.test.js`) failed once on Node 24 in the run during which those files were edited. The missing output fits the pipe truncation that edit describes, but I did not prove the cause. The combined tree has not had a clean full run on either Node version: run `just ci-selftest` once more when both changes are final.
- EV-7 checks all 14 arm64 gates through `classifyJobs`; the whole command runs for two of them per fault, to keep the suite short.
- Proven only by the T1 run of commit C: `save-if`, the Python step order, artifact names, output wiring, the runner line on real arm64 machines.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADRs #6221, #6232, #6209, #6228 were relevant
- Stored: nothing novel to store -- the rules are in the ADRs above

Unimatrix entries consulted: #6020, #6209, #6221, #6228, #6232, #6234
