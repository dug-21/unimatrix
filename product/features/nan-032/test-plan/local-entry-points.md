# C7 Local entry points: test plan

Files: `justfile` (`ci-selftest`), `scripts/ci/ci-pr.sh`. Risks: R-16, R-22. AC: 15.

## `ci-selftest`

| ID | Case | Expected |
|---|---|---|
| LE-1 | `just ci-selftest` on Node 18.20.8 (current container) and on Node 24 (T1) | Pass; same `# tests` count; at least the higher of 362 and the count at the delivery base |
| LE-2 | The recipe in a copy whose pattern matches no file | Non-zero exit, observed by running it (CHK) |
| LE-3 | The recipe in a copy with one failing `*.test.js` | Non-zero exit (CHK) |
| LE-4 | Recursive search for `*.test.js` under `scripts/ci/test/` on the delivery HEAD | All directly in that directory; their number equals the number of files the recipe expands to |
| LE-5 | Every `.js` file directly in `scripts/ci/test/` | Ends in `.test.js`, so the switch from the directory to the pattern drops nothing |

LE-2 and LE-3 use a temporary repository with the real `justfile`. They must not run inside `ci-selftest`, which would call itself. The count on Node 24 comes from the T1 log.

Removed legs 18/20 delete some cases while other cases are added. If the count falls below the floor, name each removed case.

## `ci-pr.sh`

| ID | Case | Expected |
|---|---|---|
| LE-6 | `uname -m` is `x86_64` | The list `NOT RUN LOCALLY` contains `every linux-arm64 job`, not linux-x64 |
| LE-7 | `uname -m` stubbed to `aarch64` | Contains `every linux-x64 job`, not linux-arm64 |

Selftest with stub `just` and `uname` on `PATH` in a fixture repository, so no gate runs. The exit code still follows the worst gate: one stubbed gate with exit 1 gives 1.

LE-6 is read once more from the real `just ci-pr` output at Stage 3c. In the current container that run uses Node 18, below the new floor; T1 is the proof for Node 22 and 24.

## Cache recipes

`ci-cache-usage`, `ci-cache-purge [apply]` and `ci-cache-pr-close` pass the script's exit code through `just`: see cache-cleanup.
