# nan-031-agent-8-scope-classifier Report (build-order step 2: t1-runs.js, C1, C6 prune)

## Changed
- New: `scripts/ci/t1-runs.js`, `change-base.sh`, `t1-scope.sh`, `noncode-paths.txt`, `noncode-prune.sh`
- New: `scripts/ci/test-support/{git-fixture,esc-names}.js`, `scripts/ci/test/prune.test.js`
- Modified: `scripts/ci/{t1-evidence.js,negative-proof-scope.sh,ci-pr.sh}`, `scripts/ci/test/scope.test.js`, `justfile` (`t1-scope`, `t1-prune-noncode`), `.github/actions/t1-provision/action.yml` (`prune-noncode` input and step)

## Tests
- `just ci-selftest`: 247 pass, 0 fail (157 before).
- `t1-runs.js`: moved lines identical to the old ones in `t1-evidence.js`, ignoring blank lines.
- Scope and prune selftests on bash 3.2.57 (Alpine container, GNU sed): 111 pass, 0 fail. With BusyBox sed: 109 pass, 2 fail (NP-S8, SC-32), see Issues.
- Broken on purpose, then caught: `--ignore-submodules=none`, `ALWAYS_CODE`, the pathspec `unset`, the prune's code-root check, `esc_path` in `t1-scope`.
- Removing `--no-renames` is not caught: with git's exclude pathspecs, a move out of `crates/` still shows as a deletion there. The flag stays, as the ADR asks.
- Hook-client size gate: not run, no `lib/hook-client` change. No dependency change.

## Not covered yet
- SC-32, JS side: `escName` is C3. `test-support/esc-names.js` holds the shared table for it.
- SC-25, `t1-range.sh` part: the script is C4, step 4.
- The test pinning the four `main` places: step 3. Until then a test checks that the bash and JS `T1_MAIN` agree.
- PR-14 to PR-18, and the prune on Windows and macOS: real runs only.

## Issues
- **Do not push before step 3.** The prune step is live by default, and `one-method-guard` still runs in `ci-selftest`.
- `ci-pr` prints a pointer to `just t1-macos-status`, which does not exist until step 3 (C5).
- `gh_escape` uses a GNU-only sed escape. Without GNU sed the `::` is still broken, but the text differs from the JS side. Seen with BusyBox; expected on macOS. Left unchanged (SC-32a).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- binding ADRs #6101, #6099, #6105 read and applied
- Stored: entry #6109 "Printing untrusted file names in scripts/ci bash gates: escape before gh_escape; gh_escape output differs without GNU sed" via context_store

Unimatrix entries consulted: #6101, #6099, #6105
