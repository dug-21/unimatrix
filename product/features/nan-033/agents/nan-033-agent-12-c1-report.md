# nan-033-agent-12-c1: C1 workflows and recipe

## Files (not committed)
- `.github/workflows/t1-jobs.yml`: `carry` step, `code` and `carry` outputs, permissions of `scope`
- `.github/workflows/t1.yml`, `t1-pr.yml`: job `t1` grants `contents: read`, `actions: read`
- `justfile`: recipe `t1-carry` (`[linux]`)
- `scripts/ci/test/workflow-carry.test.js` (402 lines): WK-01 to WK-06, WK-11
- `scripts/ci/test/verdict-carry.test.js`: VK-12 runs `just t1-carry`; its fixture holds the real `justfile`
- `scripts/ci/test-support/gh-stub.js`: fallback `RECIPE` removed
- `scripts/ci/test-support/git-fixture.js`: `repo()` sets `gc.auto 0` and `maintenance.auto false` before the first commit

## Results
- `just ci-selftest`: 784 pass, 0 fail, twice in a row. The first run had 1 failure: WK-11 assumed more than 31 `run:` lines, but shared step lists count once. The test now compares with the `run: just` lines of the file.
- `just size-ratchet-gate`: PASS. `just one-method-guard`: PASS
- actionlint is not installed; not run. The three files parse with PyYAML and show the intended permissions.
- CHK: `t1-macos.yml`, `t1-scope.sh`, `t1-registry.json` have no difference from `origin/main`.

## Notes
- WK-07 does not exist: the test plan goes from WK-06 to WK-11, with WK-08 to WK-10 in C5.
- Not run: the CHK that compares `just t1-scope` output of `origin/main` and HEAD on fixture commits. `t1-scope.sh` is unchanged; `noncode-paths.txt` and `change-base.sh` are not.
- Unproven until real runs: that a run starts with the new permissions, the artifact download, and the `code` expression (P-1, P-2, P-6, CAN-1); a fork PR start (after merge).
- Do not push C1 without the other components of waves 1 to 3.

## Red proof (NFR-04)
Each change was made alone in a copy of `scripts/ci`, `.github` and `justfile`. The unchanged copy was green, all 21 others red.

| Change | Red tests |
|---|---|
| `actions: read` removed from t1.yml / t1-pr.yml; `contents: read` removed from t1-pr.yml | WK-01, WK-02 |
| `scope`: `actions` removed, `contents` removed, `actions: write` | WK-03 |
| grant added to `build`; `pull_request_target`; `secrets: inherit` | WK-03 |
| `carry`: `if`, `continue-on-error` or time limit removed; token also in `classify`; `guard` without `always()` | WK-04 |
| old `code` expression; no `carry` output; scope limit 9; another condition on one gate | WK-05 |
| `t1-carry` in t1-macos.yml | WK-06 |
| expression in a `run:` | WK-11 |
| recipe removed | CY-01, VK-12 |

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; used #6303, #6311, #6313
- Stored: nothing novel to store -- the fixture race is #6313 and #6324; the rest is the pseudocode as written
