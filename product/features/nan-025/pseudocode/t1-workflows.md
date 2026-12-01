# C2 — T1 workflows + `t1-provision` + registry — ADR-003 #6022, ADR-004 #6024, ADR-006 #6005

## Purpose
Triggers, permissions, job graph, matrices and provisioning. No test logic: every non-provisioning step is `run: just <recipe>`.

## Files
`.github/workflows/t1.yml`, `t1-pr.yml`, `t1-jobs.yml`; `.github/actions/t1-provision/action.yml`; `scripts/ci/t1-registry.json`. Delete `ci.yml`, `nan-024-e2e.yml` (C12 lists them; delete in Wave 4 only after T1 is green on HEAD so coverage never drops on the branch).

## t1.yml
```yaml
name: T1
on:
  push:
    branches: ['**']          # no tags key => tag pushes never trigger
  workflow_dispatch:
permissions:
  contents: read
concurrency:
  group: t1-${{ github.ref }}
  cancel-in-progress: ${{ github.ref != 'refs/heads/main' }}
jobs:
  t1:
    uses: ./.github/workflows/t1-jobs.yml
```

## t1-pr.yml
```yaml
name: T1 (fork PR)
on:
  pull_request:
    branches: [main]
permissions:
  contents: read
concurrency:
  group: t1-pr-${{ github.event.pull_request.number }}
  cancel-in-progress: true
jobs:
  t1:
    if: github.event.pull_request.head.repo.full_name != github.repository
    uses: ./.github/workflows/t1-jobs.yml
```
No `secrets:` key. Never `pull_request_target`.

## t1-provision/action.yml (composite)
Boolean inputs are exactly ARCH §3.2 (`rust`, `ort`, `python`, `model`, `node`, `binary`) plus extension flag `nextest-deny` (recorded in ADR-004 #6024). Every conditional is `inputs.<flag> == 'true'` (R-26; WF-5 grep). Two value inputs carry data only and are never used in an `if:`: `cache-class` (rust-cache `shared-key`) and `node-version`.
```yaml
name: t1-provision
inputs:   # flags are strings 'true'/'false', compared == 'true'
  rust:         {default: 'false'}   # ci-env + toolchain + rust-cache
  ort:          {default: 'false'}
  python:       {default: 'false'}
  model:        {default: 'false'}
  node:         {default: 'false'}   # setup-node
  binary:       {default: 'false'}
  nextest-deny: {default: 'false'}   # install cargo-nextest + cargo-deny (ARCH §3.2, ADR-004 #6024)
  cache-class:  {default: 't1-dev'}  # value only: t1-release | t1-dev | t1-clippy
  node-version: {default: '20'}      # value only
runs:
  using: composite
  steps:
    - uses: taiki-e/install-action@<40-hex SHA>
      with: {tool: 'just@1.59.0'}
    - if: inputs.nextest-deny == 'true'
      uses: taiki-e/install-action@<SHA>
      with: {tool: 'cargo-nextest@0.9.152,cargo-deny@0.21.0'}
    - if: inputs.nextest-deny == 'true'
      shell: bash
      run: echo "T1_NEXTEST_DENY=true" >> "$GITHUB_ENV"
    - shell: bash
      run: just tools-check          # checks nextest/deny only when T1_NEXTEST_DENY=true
    - if: inputs.rust == 'true' || inputs.model == 'true'
      shell: bash
      run: just ci-env
    - if: inputs.rust == 'true'
      shell: bash
      run: just toolchain
    - if: inputs.rust == 'true'
      uses: Swatinem/rust-cache@<SHA>
      with:
        shared-key: ${{ inputs.cache-class }}
        key: ${{ env.RUSTUP_TOOLCHAIN }}
        save-if: 'true'
    - if: inputs.ort == 'true'
      shell: bash
      run: just ort-install
    - if: inputs.python == 'true'
      uses: actions/setup-python@v5
      with: {python-version: '3.11'}
    - if: inputs.python == 'true'
      shell: bash
      run: just py-deps
    - if: inputs.model == 'true'
      uses: actions/cache@v4
      with:
        path: ${{ env.UNIMATRIX_MODEL_CACHE }}
        key: t1-model-v1-${{ hashFiles('scripts/ci/model.lock') }}
    - if: inputs.node == 'true'
      uses: actions/setup-node@v4
      with: {node-version: '${{ inputs.node-version }}'}
    - if: inputs.binary == 'true'
      uses: actions/download-artifact@v4
      with: {name: t1-server-linux-x64, path: '${{ github.workspace }}/target/t1-server'}
    - if: inputs.binary == 'true'
      shell: bash
      run: echo "UNIMATRIX_BINARY=$GITHUB_WORKSPACE/target/t1-server/unimatrix" >> "$GITHUB_ENV"
    - if: inputs.model == 'true'
      shell: bash
      run: just model-ensure        # last: may use UNIMATRIX_BINARY for model-download
```
All conditionals are literal `inputs.<flag> == 'true'` (the `rust || model` step is two such comparisons).

Ordering: model-ensure runs after the artifact download so it can use `UNIMATRIX_BINARY model-download` when a binary is present. Jobs with `model` but no `binary` (`rust-test`) use the dev-profile fallback defined in C6 (`cargo run -p unimatrix-server -- model-download`); that is not a release build, so FR-16 holds and `rust-test` keeps no `needs:`.

The only `${{` in the action are in `with:`/`if:`/`env:` keys — allowed.

## t1-jobs.yml skeleton
```yaml
name: t1-jobs
on: workflow_call
permissions:
  contents: read
env:
  CARGO_TERM_COLOR: always
jobs:
  <job>:
    name: <id>                                  # matrix: '<id> (os=${{ matrix.os }}, node=${{ matrix.node }})'
    runs-on: <label>
    outputs: {gate: <id>, mode: <gating|warn>}  # static strings
    steps:
      - uses: actions/checkout@v4               # step 1 always; fetch-depth: 0 where noted
      - uses: ./.github/actions/t1-provision
        with: {...}
      - run: just <recipe>
```
Note: `./.github/actions/...` requires checkout first (it is).

Per-job table (implement exactly; check names `t1 / <id>`):

| id | runs-on | needs | checkout | provision inputs | steps |
|---|---|---|---|---|---|
| build | ubuntu-22.04 | — | default | rust, cache-class=t1-release, ort | `just build-release`; upload-artifact `t1-server-linux-x64` path `target/release/unimatrix` + `target/release/build-info.json`, retention 3, if-no-files-found error |
| rust-fmt | ubuntu-22.04 | — | default | rust, cache-class=t1-dev | `just rust-fmt` |
| rust-clippy | ubuntu-22.04 | — | default | rust, cache-class=t1-clippy, ort | `just rust-clippy` |
| rust-test | ubuntu-22.04 | — | default | rust, cache-class=t1-dev, ort, model, nextest-deny | `just rust-test`; upload `target/nextest/ci/junit.xml` (if: always()) |
| infra-smoke | ubuntu-22.04 | build | default | ort, python, model, binary | `just infra-smoke`; upload `target/t1-out/smoke-*.json` if: always() |
| init-temp-home | ubuntu-22.04 | build | default | ort, node, node-version=20, binary | `just init-temp-home` |
| node-wiring-local | ubuntu-22.04 | build | default | ort, node, node-version=20, binary | `just node-wiring-local` |
| parity-layer2 | ubuntu-22.04 | build | default | ort, node, node-version=20, binary | `just parity-layer2` |
| contract | ubuntu-22.04 | build | default | ort, binary | `just contract` |
| negative-proof | ubuntu-22.04 | build | fetch-depth 0 | (1) no inputs; (2) after scope, if run: ort, python, model, node, node-version=20, binary | see below |
| inference-sites | ubuntu-latest | — | default | — | `just inference-sites` |
| toolchain-guard | ubuntu-latest | — | default | — | `just toolchain-guard` |
| size-ratchet | ubuntu-latest | — | fetch-depth 0 | node, node-version=20 | `just size-ratchet` |
| deny | ubuntu-22.04 | — | default | nextest-deny, rust, cache-class=t1-dev | `just deny` |
| ci-selftest | ubuntu-latest | — | fetch-depth 0 | node, node-version=20 | `just ci-selftest`; `just one-method-guard` |
| node-hook-client | matrix os [ubuntu-latest, macos-latest, windows-latest] × node ["18","20","22","24"], fail-fast false | — | default | node, node-version=matrix.node | `just node-hook-client` |
| node-package | os [ubuntu-latest, macos-latest] × node 18/20/22/24 | — | default | node, node-version=matrix.node | `just node-package` |
| node-audit | ubuntu-latest | — | default | node, node-version=20 | `just node-zero-deps`; `just node-size`; `just node-audit-suites`; `just node-test-count` |
| node-wiring-e2e | os [ubuntu,macos,windows]-latest × node ["20","24"] | — | default | node, node-version=matrix.node | `just e2e-cert "$RUNNER_TEMP/e2e-cert"` (shell: bash); `just node-wiring-e2e` |
| latency | os [ubuntu,macos,windows]-latest, node 22 (name `latency (os=…, node=22)`), continue-on-error: true | — | default | node, node-version=22 | `just e2e-cert "$RUNNER_TEMP/e2e-cert"` (bash); `just latency-report "$RUNNER_TEMP/latency.json"` (bash); upload `latency-<os>` if: always(), if-no-files-found warn |
| t1-verdict | ubuntu-latest | every gating+warn job (all above except latency) | default | node, node-version=20 | step env `T1_NEEDS: ${{ toJSON(needs) }}`; `just t1-verdict`; upload `t1-gates` (`target/t1-out/t1-gates.json`, if: always()) ; job `if: always()` |

Matrix artifact names with os must come from `with:` (allowed), never in `run:`. `latency` artifact name `latency-${{ matrix.os }}` in `with:`.

Windows steps using `$RUNNER_TEMP`: put `shell: bash` on those `run:` lines (same as today's cert step). All other Windows-cell steps use default pwsh (`just node-*`).

Single-cell names: `name: <id>` only for non-matrix jobs; for single-cell Node jobs, registry cell carries `node` but check name is `t1 / <id>` (t1-evidence maps non-matrix jobs by id).

### negative-proof job steps
```yaml
- uses: actions/checkout@v4
  with: {fetch-depth: 0}
- uses: ./.github/actions/t1-provision           # just only
- id: scope
  env: {NP_EVENT: '${{ github.event_name }}', NP_REF: '${{ github.ref }}', NP_BEFORE: '${{ github.event.before }}'}
  run: just negative-proof-scope
- if: steps.scope.outputs.run == 'true'
  uses: ./.github/actions/t1-provision
  with: {ort: 'true', python: 'true', model: 'true', node: 'true', node-version: '20', binary: 'true'}
- if: steps.scope.outputs.run == 'true'
  run: just negative-proof
```
Second provision re-runs tools install (idempotent). When `run=false` the scope step already printed the no-op PASS marker; job succeeds.

## scripts/ci/t1-registry.json
```json
{"version":1,"jobs":[
 {"id":"build","mode":"gating","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"rust-fmt","mode":"gating","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"rust-clippy","mode":"gating","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"rust-test","mode":"gating","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"infra-smoke","mode":"gating","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"init-temp-home","mode":"gating","cells":[{"os":"ubuntu-22.04","node":"20"}]},
 {"id":"node-wiring-local","mode":"gating","cells":[{"os":"ubuntu-22.04","node":"20"}]},
 {"id":"parity-layer2","mode":"gating","cells":[{"os":"ubuntu-22.04","node":"20"}]},
 {"id":"contract","mode":"gating","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"negative-proof","mode":"gating","cells":[{"os":"ubuntu-22.04","node":"20"}]},
 {"id":"inference-sites","mode":"gating","cells":[{"os":"ubuntu-latest","node":null}]},
 {"id":"toolchain-guard","mode":"gating","cells":[{"os":"ubuntu-latest","node":null}]},
 {"id":"size-ratchet","mode":"warn","cells":[{"os":"ubuntu-latest","node":"20"}]},
 {"id":"deny","mode":"warn","cells":[{"os":"ubuntu-22.04","node":null}]},
 {"id":"ci-selftest","mode":"gating","cells":[{"os":"ubuntu-latest","node":"20"}]},
 {"id":"node-hook-client","mode":"gating","cells":[ 12 cells: os∈{ubuntu-latest,macos-latest,windows-latest} × node∈{"18","20","22","24"} ]},
 {"id":"node-package","mode":"gating","cells":[ 8 cells: {ubuntu-latest,macos-latest} × 18..24 ]},
 {"id":"node-audit","mode":"gating","cells":[{"os":"ubuntu-latest","node":"20"}]},
 {"id":"node-wiring-e2e","mode":"gating","cells":[ 6 cells: 3 OS × {"20","24"} ]},
 {"id":"latency","mode":"report-only","cells":[ 3 cells: 3 OS × "22" ]},
 {"id":"t1-verdict","mode":"gating","cells":[{"os":"ubuntu-latest","node":null}]}
]}
```
Write all cells literally (no generator). `t1-verdict` is excluded from the needs-equality set (it is the consumer); C11 handles.

## Error handling
- Under-provisioned job: recipe exits 2 → job red.
- Build failure: consumers skipped → `t1-verdict` red naming `build` + skipped consumers.

## Key test scenarios
- Tag push creates no run (canary 14).
- Same-repo PR: one `t1.yml` run + one skipped `t1` from `t1-pr.yml`.
- Gate 3c grep: no `${{` inside any `run:` of t1*.yml / action.yml; no `secrets.`, `pull_request_target`, `self-hosted`; third-party `uses:` 40-hex.
- Rerun on unchanged tree hits all three rust-cache classes.
