# C6 Node floor: test plan

Risks: R-16, R-17, R-21, R-24. ACs: 13, 14, 17, 20, 21.

## Tests

- `packages/test-package-structure.js`: the renamed test asserts `engines.node === ">=22"` for the root package. Run it directly and show that it fails against `>=18` (one run with the old value). No `just` recipe or workflow names this file, so T1 does not prove it.
- `packages/unimatrix/opencode-plugin/package.json` has `">=22"` too (CHK).
- Files with comment-only edits: their diff has no code line.

## Searches (CHK)

| Search | Expected |
|---|---|
| `t1-jobs.yml`, `t1-macos.yml`, `t1-provision/action.yml`, `t1-registry.json` for Node values | Only 22 and 24; matrices `['22','24']`; `latency` `'22'` (AC-14) |
| `packages/`, `scripts/`, `README.md`, `docs/` for 18 and 20 as Node versions | No text or assertion that calls them supported. Known places: `README.md:31`, `docs/client-setup.md:7` and `:363`, both `engines`, SCOPE Background 6 |
| `.devcontainer/devcontainer.json` | Parses; Node feature version `"24"` (AC-21) |

Remaining hits are listed with a reason (test data for old runs, negative controls such as Node 20 below).

## Packed install (R-17)

For each package: `npm pack`, then `npm install <tarball>` in an empty directory.

| Node | Expected |
|---|---|
| 20 | `EBADENGINE` warning naming `>=22`; exit code recorded |
| 22, 24 | No `EBADENGINE` |

`npm ci` in the repository does not count.

## Commit A run (R-16)

Full T1 on x64, before any arm64 job is in the graph: green, 30 cells, all re-pinned recipes on Node 24. Compare test counts per suite with the base commit. A Node 24 failure in the dry run is classed only after the same recipe ran on x64 with Node 24.

## Breaking-change marker (AC-20)

| When | Check |
|---|---|
| Gate 3c | `git log --format=%s <base>..HEAD`: the commit that changes `engines` is exactly `feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)`; no other subject has `!:`; no body has `BREAKING CHANGE` |
| Gate 3c | The `/uni-release` changelog patterns applied to that subject: Breaking Changes only, not Features |
| Merge recommendation | States `gh pr merge --rebase` |
| After merge | `git log origin/main --format=%s` holds the subject once. This closes AC-20 |

Until then AC-20 reads "inputs verified, closes after merge".

## Not covered

No rebuilt devcontainer is tested (D-026). The evidence says so.
