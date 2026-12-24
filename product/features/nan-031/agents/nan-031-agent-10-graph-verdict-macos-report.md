# nan-031-agent-10-graph-verdict-macos Report (C2 + C3 + C5, build-order step 3)

Not committed, not pushed (as instructed).

## Changed
- Workflows: `.github/workflows/{t1,t1-pr,t1-jobs}.yml`; new `t1-macos.yml`
- `justfile`: `t1-macos-leg`, `t1-macos-report`, `t1-macos-status`
- `scripts/ci/`: `t1-registry.json` (v2), `t1-verdict.js`, `gate-lib.js`, `gate-lib.sh` (comment), `one-method-guard.js`; new `t1-macos.js`, `t1-macos-leg.sh`
- `scripts/ci/test/`: `verdict`, `guard`, `evidence`, `scope` tests; new `gate-lib`, `registry`, `main-pin`, `macos`, `macos-leg` tests
- `scripts/ci/test/fixtures/gh-run-view-jobs.json`: macOS jobs removed, `t1 / scope` added, top-level `synthetic` note

## Tests
- `just ci-selftest`: 306 pass, 0 fail (Node 18). The changed and new test files, without `scope.test.js`: 109 pass, 0 fail on Node 18 and 24.
- `t1-macos-leg.sh` run by hand on bash 3.2.57 (container, stub `just` and `node`): pass, failed suite, failed certificate, wrong version, missing argument and deadline all give the expected exit code.
- Deliberate breaks caught: verdict skip row, empty skip base or reason, reader skip condition, guard escaping, leg outputs, one `main` use in `t1-macos.yml`.
- `just one-method-guard`: PASS.
- One-time YAML check, not committed: `needs` and matrix cells equal the registry; every gate has the scope condition; timeouts equal ARCH 8; no `${{` in `run:`; macOS step limits add up to 28; macOS outputs equal the registry legs. Stage 3c still has to run WG-10 and MW-26 on the merge candidate and paste the output (D-046).
- Hook-client size gate: not run, no `lib/hook-client` change. No dependency change.

## Departures from the design
1. The `main` pin test is in new `scripts/ci/test/main-pin.test.js`, not `scope.test.js` (WG-05), which already has 717 lines against the 500 limit. The stand-in's fifth substituted file is therefore `main-pin.test.js`. The older check that the bash and JS `T1_MAIN` agree was removed from `scope.test.js`; the pin test covers it.
2. `t1-macos-status` exits 3 only for the exact "not required" record. The pseudocode tests `scope non-code` alone, which would turn row 9 (non-code but the job ran) into a skip; ARCH 2 and MW-09 want `missing`, exit 1.
3. `t1-main-status` recipe not added: its script is C4, step 4. The verdict already prints `just t1-main-status` on a skipped `main` push.
4. `gate-lib.js` also exports `codeText` and `appendSummary`, shared by the verdict and the macOS reporter.

## Issues
- `scope.test.js` was over 500 lines before this change and still is (722 to 717).
- `t1-jobs.yml` grew from 470 to 560 lines, over the 500 limit. The design keeps the whole job graph in this one file, so it was not split.
- `t1-evidence` does not yet require the `scope` job to be success, or registry version 2. Both are step 4.
- Not provable locally: GitHub's handling of the workflow files, step limits and outputs of a killed step. No workflow has run.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- surfaced binding ADRs #6078 and #6094; the others came from the ADR indexes
- Stored: entry #6110 "Reader of a skip record must match the exact skip row, not just scope=non-code" via context_store

Unimatrix entries consulted: #6094, #6101, #6099, #6086, #6077, #6105, #6071, #6082, #6078, #6103
