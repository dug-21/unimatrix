# C1 — Workflows and recipe

Files: `.github/workflows/t1-jobs.yml`, `t1.yml`, `t1-pr.yml`, `justfile`. ADR-001 #6303, #6311.

## Purpose

Run the lookup in the `scope` job, publish its result, and grant the read permission it needs. No job is added; the 31 gate conditions and the verdict's `needs` do not change.

## `t1-jobs.yml`, job `scope`

```yaml
scope:
  # name, runs-on, timeout-minutes: 5   unchanged
  permissions:                 # job level replaces the workflow level, so list both
    contents: read
    actions: read              # t1-carry reads earlier runs and their t1-gates (D-013)
  outputs:
    code: ${{ steps.carry.outputs.carry != '' && 'carried' || steps.classify.outputs.code }}
    base: ${{ steps.classify.outputs.base }}
    reason: ${{ steps.classify.outputs.reason }}
    carry: ${{ steps.carry.outputs.carry }}
    guard: ${{ steps.guard.outputs.guard }}
  steps:
    # checkout (fetch-depth: 0, persist-credentials: false), t1-provision, classify: unchanged
    - id: carry
      if: steps.classify.outputs.code == 'true' && github.event_name == 'push'
      continue-on-error: true
      timeout-minutes: 3
      env:
        GH_TOKEN: ${{ github.token }}
        T1_EVENT: ${{ github.event_name }}
        T1_REF: ${{ github.ref }}
        T1_BASE: ${{ steps.classify.outputs.base }}
      run: just t1-carry
    # guard: unchanged, if: always(), after carry
```

- A skipped or failed `carry` step has an empty output, so `code` falls back to the classifier's value.
- `GH_TOKEN` appears in this step only.
- Update the job comment: gates run only on `code == 'true'`; `carried` and `false` skip them.

## `t1.yml` and `t1-pr.yml`, job `t1`

```yaml
t1:
  # t1-pr.yml keeps its `if:`
  permissions:
    contents: read
    actions: read              # a called workflow cannot hold more than its caller grants
  uses: ./.github/workflows/t1-jobs.yml
```

The workflow level stays `contents: read`. Do not touch the `concurrency` blocks (pinned by `main-pin.test.js`).

## `justfile`

```
# Look for an earlier full run that already proves this code (T1 scope job only)
[linux]
t1-carry:
    bash scripts/ci/t1-carry.sh
```

## Error handling

| Case | Result |
|---|---|
| Step fails, is cancelled by its 3 minute barrier, or never runs | `carry` empty, `code` from `classify`, gates run |
| A caller does not grant `actions: read` | The run does not start: caught by `workflow-carry.test.js` before a push |

## Key test scenarios

- Both callers grant exactly the two read scopes; only `scope` asks for `actions: read`; removing any one grant makes the test red.
- No `secrets`, `pull_request_target` or write scope in the three files; no `${{` inside `run:`.
- Step condition, `continue-on-error`, `timeout-minutes: 3` and the `code` expression are present as written.
- `GH_TOKEN` or `github.token` occurs only in the `carry` step.
- The YAML expression itself is proven only by a real run (C12).
