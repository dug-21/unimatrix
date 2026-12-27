# C1 Workflows and `t1-carry` recipe

Files: `t1-jobs.yml`, `t1.yml`, `t1-pr.yml`, `justfile`. Tests: `workflow-carry.test.js`. Risks R-05, R-08 s5, R-19, R-21. AC-01, 08, 21.

The repository has no YAML parser for these files, so the tests match text blocks, as `main-pin.test.js` does. Each check is a function of the file text, so the control cases can call it with a changed text.

## Fixture tests

| ID | Arrange, act | Assert |
|---|---|---|
| WK-01 | Read the caller job `t1` in `t1.yml` and `t1-pr.yml` | Its `permissions` are exactly `contents: read` and `actions: read`; the workflow level is exactly `contents: read` |
| WK-02 | Control: remove `actions: read`, then `contents: read`, in each caller; move the grant to the workflow level | The WK-01 check fails for each changed text and names the file |
| WK-03 | Read `t1-jobs.yml` | `actions: read` occurs once, inside `scope`; no other job has a `permissions` key. In all three files: no `: write`, `write-all`, `secrets.`, `secrets:` or `pull_request_target`. Control: the same grant added to `build` fails |
| WK-04 | Read the `carry` step | Order `classify`, `carry`, `guard`. `if` is exactly `steps.classify.outputs.code == 'true' && github.event_name == 'push'`. `continue-on-error: true`, `timeout-minutes: 3`, `run: just t1-carry`. `github.token` occurs once in the file, in this step. `guard` still has `if: always()` |
| WK-05 | Read the job outputs and gate conditions | `code` is exactly the ADR-001 expression and `carry` is `${{ steps.carry.outputs.carry }}`. Exactly 31 jobs have `if: needs.scope.outputs.code == 'true'`, equal to the registry without `scope` and `t1-verdict`. `scope` keeps `timeout-minutes: 5` |
| WK-06 | Read `t1-macos.yml`, `t1-scope.sh`, `ci-pr.sh` | None contains `t1-carry` (FR-10) |
| WK-11 | Every `run:` in the three workflows | No `${{` inside |

WK-08 to WK-10 (cache list) are in c5-path-questions. The recipe itself is covered because every `CY-` end-to-end case runs `just t1-carry`.

## Checks

- CHK: `git diff --stat origin/main...HEAD -- .github/workflows/t1-macos.yml scripts/ci/t1-scope.sh scripts/ci/t1-registry.json` is empty.
- CHK: `just t1-scope` of `origin/main` and of HEAD, run on the same fixture commits (code, docs, mixed, findings only, findings plus code), print the same output, except `code` for findings only (D-017).

## Only real runs prove

| Claim | Step |
|---|---|
| The permission block lets a run start and allows the `t1-gates` download (UA-1) | P-1, P-2 |
| The `code` expression yields `carried` on a hit | P-2 |
| A failed `carry` step leaves `code=true` and the check green | CAN-1 |
| A dispatch starts | P-6 |
| A fork PR starts (UA-3) | POST. WK-01 never counts as proof |
