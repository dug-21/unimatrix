# C2 workflow-graph (YAML, JSON, just)

**Purpose:** `scope` job, gate conditions, timeouts, SHA grouping, macOS out of T1. Lands with C3 and C5 as one change.

## t1.yml

```
concurrency:
  group: t1-${{ github.ref == 'refs/heads/main' && github.sha || github.ref }}
  cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}
```

Triggers unchanged. No `paths-ignore`. `t1-pr.yml`: comment update only; its `branches: [main]` trigger stays literal.

## t1-jobs.yml

```
scope:
  name: scope
  runs-on: ubuntu-latest
  timeout-minutes: 5
  outputs:
    code:   ${{ steps.classify.outputs.code }}
    base:   ${{ steps.classify.outputs.base }}
    reason: ${{ steps.classify.outputs.reason }}
    guard:  ${{ steps.guard.outputs.guard }}
  steps:
    - checkout, persist-credentials false, fetch-depth 0
    - t1-provision  with: node 'true', node-version '20', prune-noncode 'false'
    - id: classify
      env: T1_EVENT: ${{ github.event_name }}  T1_REF: ${{ github.ref }}  T1_BEFORE: ${{ github.event.before }}
      run: just t1-scope
    - id: guard
      if: always()
      run: just one-method-guard
```

**Every other job except `t1-verdict`**, `latency` included:

```
needs: [scope]              # build consumers: [scope, build]
if: needs.scope.outputs.code == 'true'
timeout-minutes: <ARCH 8>
```

The `if` has no status function, so GitHub adds an implicit `success()`: a failed scope or build job skips the dependants.

| Job | Other change |
|---|---|
| `build` | t1-provision gets `id: provision`; output `cache-hit: ${{ steps.provision.outputs.rust-cache-hit }}` |
| `ci-selftest` | remove the `just one-method-guard` step (now in `scope`) |
| `node-hook-client`, `node-wiring-e2e`, `latency` | matrix `os: [ubuntu-latest, windows-latest]` |
| `node-package` | matrix `os: [ubuntu-latest]` |
| `t1-verdict` | `needs` gains `scope`; `if: always()` stays; `timeout-minutes: 5`; provision with `prune-noncode: 'false'`; upload with `overwrite: true` |

`negative-proof` keeps its own scope step and its two provision calls.

| Timeout (min) | Jobs |
|---|---|
| 5 | scope, t1-verdict, rust-fmt, contract, inference-sites, toolchain-guard, size-ratchet, ci-selftest, node-audit |
| 8 | init-temp-home, node-wiring-local, parity-layer2, node-hook-client, node-package, node-wiring-e2e, latency |
| 10 / 12 / 15 | deny / infra-smoke / build, rust-clippy |
| 20 | rust-test, negative-proof |

The caller jobs in `t1.yml` and `t1-pr.yml` use `uses:`, where GitHub does not accept `timeout-minutes`.

## t1-registry.json v2

```
version: 2
jobs: existing entries, plus {"id":"scope","mode":"scope","cells":[{"os":"ubuntu-latest","node":null}]}
      every macos-latest cell removed
      Node client cells (node-hook-client, node-package, node-wiring-e2e, latency) gain
          "modes": ["local","remote"] on ubuntu, ["remote"] on windows
macos: {"workflow":"t1-macos.yml","job":"macos-remote","cells":[
      {"os":"macos-latest","node":"18","modes":["remote"],"suites":["node-hook-client","node-package"]},
      {... "20": those two plus "node-wiring-e2e"},
      {... "22": "node-hook-client","node-package","latency"},
      {... "24": as "20"} ]}
```

macOS cells are `{os, node, modes, suites}` (ARCH 11). `suites` lists the legs the reporter expects.

## justfile

| Recipe | Attribute | Body |
|---|---|---|
| `t1-scope` | linux | `bash scripts/ci/t1-scope.sh` |
| `t1-prune-noncode` | none | `bash scripts/ci/noncode-prune.sh` |
| `t1-main-status` | linux | `node scripts/ci/t1-main-status.js` |
| `t1-macos-leg node` | unix | `bash scripts/ci/t1-macos-leg.sh "{{node}}"` |
| `t1-macos-report` | linux | `node scripts/ci/t1-macos.js report` |
| `t1-macos-status sha=""` | linux | `node scripts/ci/t1-macos.js status "{{sha}}"` |

`e2e-cert`, `latency-report` and the Node recipes already have no OS attribute. `t1-range.sh` and `ci-machinery.sh` get no recipe.

## Evidence fixture

`scripts/ci/test/fixtures/gh-run-view-jobs.json`, in this same change: drop the macOS jobs, add `t1 / scope`, and add a top-level `"synthetic"` note. Recapture from the first real full run (step 5) and remove the note. Tests that name a macOS cell (E-5) move to a Windows cell.

## Errors

A registry and workflow mismatch is exit 2 in the verdict. A new gate without the scope condition turns the first docs-only run red.

## Key test scenarios

- Registry check in `ci-selftest`: for each Node client and macOS cell, `modes` equals `PLATFORM_MODES` for that OS (`ubuntu*` linux, `macos*` darwin, `windows*` win32). A changed cell or declaration fails.
- **No workflow-lint selftest** (nan-025 ADR-010 #6078, D-046). That every job with steps sets `timeout-minutes` at most 30 is a one-time Stage 3c command, output pasted into `testing/RISK-COVERAGE-REPORT.md`. A later removal is not caught (accepted). No `${{` in `run:`, no `secrets.` and no `pull_request_target` are checked in review.
- The `main` pin test (`scope.test.js`, see C1) lands with this change.
- Real run: needs keys equal the registry, each cell maps to one job, `cache-hit` reaches `t1-gates.json`.
