# C1 — T1 job graph

Files: `.github/workflows/t1-jobs.yml`, `scripts/ci/t1-registry.json`. ADR #6221, #6232, #6209.

## Purpose

Add 11 gating `-arm64` jobs and one arm64 `latency` cell, move Node to 22/24, and expose the outputs that C4 reads.

## Commit A (x64 only)

`t1-jobs.yml`:
- `node-hook-client`, `node-package`, `node-wiring-e2e`: `node: ['22', '24']`.
- Nine `node-version: '20'` pins become `'24'`: scope, init-temp-home, node-wiring-local, parity-layer2, negative-proof (second provision step), size-ratchet, ci-selftest, node-audit, t1-verdict.
- `latency` stays `['22']`.

Registry:
- `"20"` -> `"24"`: init-temp-home, node-wiring-local, parity-layer2, negative-proof, size-ratchet, ci-selftest, node-audit.
- node-hook-client: ubuntu-latest and windows-latest x 22, 24. node-package: ubuntu-latest x 22, 24. node-wiring-e2e: ubuntu-latest and windows-latest x 22, 24. `modes` as today per OS.
- `scope`, `t1-verdict` keep `node: null` although they pin Node (as today).
- `macos` key: see macos-workflow.md.
- Total 30 cells, 22 ids.

## Commit B

`negative-proof.outputs` gains `full-proof: ${{ steps.scope.outputs.run }}`. `steps.scope` is this job's `just negative-proof-scope` step, not the `scope` job.

## Commit C (arm64)

Workflow `env` (one place, no job overrides it):

```yaml
env:
  CARGO_TERM_COLOR: always
  T1_GRAPH: 'true'
```

For each x64 id in the table: change `steps:` to `steps: &<id>-steps`, then add the arm64 job.

```
for each row (id, needs, timeout, extra):
  <id>-arm64:
    name: <id>-arm64                       # Node suites: "<id>-arm64 (os=${{ matrix.os }}, node=${{ matrix.node }})"
    needs: <needs>
    if: needs.scope.outputs.code == 'true'
    runs-on: ubuntu-22.04-arm              # Node suites: ${{ matrix.os }}
    timeout-minutes: <timeout>
    outputs: { gate: <id>-arm64, mode: gating, <extra> }
    steps: *<id>-steps
```

| x64 id | arm64 `needs` | timeout | extra |
|---|---|---|---|
| build | [scope] | 15 | output `cache-hit: ${{ steps.provision.outputs.rust-cache-hit }}` |
| rust-test | [scope] | 20 | |
| infra-smoke | [scope, build-arm64] | 12 | |
| init-temp-home | [scope, build-arm64] | 8 | |
| node-wiring-local | [scope, build-arm64] | 8 | |
| parity-layer2 | [scope, build-arm64] | 8 | |
| contract | [scope, build-arm64] | 5 | |
| negative-proof | [scope, build-arm64] | 20 | output `full-proof: ${{ steps.scope.outputs.run }}` |
| node-hook-client | [scope] | 8 | strategy below |
| node-package | [scope] | 8 | strategy below |
| node-wiring-e2e | [scope] | 8 | strategy below |

Strategy of the three Node jobs: `fail-fast: false`, `os: [ubuntu-22.04-arm]`, `node: ['22', '24']`.

Placement: `build-arm64` directly after `build`, `rust-test-arm64` directly after `rust-test`; each other arm64 job directly after its x64 job. An anchor must precede its alias in the file.

Rules: only whole `steps` lists are aliased, no `<<`, no single-step alias. Step differences belong in `t1-provision` or use `runner.arch`.

Artifact names (inside the anchored lists, so both architectures use the same expression):

```
build upload:        t1-server-linux-${{ runner.arch }}
rust-test upload:    t1-rust-test-junit-${{ runner.arch }}
infra-smoke upload:  t1-infra-smoke-${{ runner.arch }}
latency upload:      unchanged
```

The download name changes in the same commit (provisioning.md). No other file on main uses the old names (searched outside `product/`).

`latency.matrix.os`: `[ubuntu-latest, windows-latest, ubuntu-22.04-arm]`. Nothing else in it changes; it stays out of `needs`.

`t1-verdict.needs`: add all 11 ids. Update the file header comment (x64, arm64 and Windows; `needs` still mirrors the registry).

Registry rows, one per arm64 id next to its x64 row, mode `gating`:

```
build-arm64, rust-test-arm64, infra-smoke-arm64, contract-arm64
    cells: [{os: "ubuntu-22.04-arm", node: null}]
init-temp-home-arm64, node-wiring-local-arm64, parity-layer2-arm64, negative-proof-arm64
    cells: [{os: "ubuntu-22.04-arm", node: "24"}]
node-hook-client-arm64, node-package-arm64, node-wiring-e2e-arm64
    cells: node "22" and "24", each modes ["local","remote"]
latency: add {os: "ubuntu-22.04-arm", node: "22", modes: ["local","remote"]}
```

Total 45 cells, 33 ids (14 gating and 1 report-only arm64).

## Job states

```
scope code=false            -> all arm64 jobs skipped -> verdict SCOPE-SKIP
build-arm64 not success     -> six consumers skipped  -> verdict red (their `if` keeps the implicit success())
no runner                   -> queued: verdict not reported; cancelled/abandoned: verdict red
```

## Error handling

| Fault | Where it surfaces |
|---|---|
| Alias rejected by GitHub | Dry run, before commit C. Stop and return to ADR-001; do not copy steps |
| Id missing in `needs` or registry | `t1-verdict` exit 2 |
| Wrong `runs-on` | `tools-check` exit 2 `wrong-arch` |
| Missing scope condition | First docs-only run red; K5 |
| Name collision | `upload-artifact` v4 rejects the second upload: job red |

## Key test scenarios

- Registry: 33 ids, 45 cells, exactly 11 gating ids and 14 cells on `ubuntu-22.04-arm`, one report-only cell.
- E-1 with the extended fixture.
- Gate 3b inspection: each alias names its own counterpart; condition, timeout and `needs` equal the table; `T1_GRAPH` appears once; no new `${{` inside `run:`.
