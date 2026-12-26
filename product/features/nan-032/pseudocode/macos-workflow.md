# C5 — macOS workflow

Files: `.github/workflows/t1-macos.yml`, `scripts/ci/t1-macos-leg.sh`, `macos` key of `t1-registry.json`. Commit A. ADR #6227. `t1-macos.js` does not change: it derives output names from the registry.

## t1-macos.yml

- Delete steps `prov18`, `leg18`, `prov20`, `leg20` and all `n18_*`, `n20_*` outputs.
- `macos-remote.outputs`:

```
started: steps.prov22.outcome
n22_node-hook-client, n22_node-package, n22_node-wiring-e2e: steps.leg22.outputs.<suite>
n22_latency: steps.lat22.outcome
n24_node-hook-client, n24_node-package, n24_node-wiring-e2e: steps.leg24.outputs.<suite>
```

- `node-version: '20'` in `scope` and `macos-status` -> `'24'`.
- Comment: step limits add up to 16 of the 30 minutes (checkout 1; leg 22: 1+5+1+2; leg 24: 1+5). Limits themselves stay (D-013).
- `T1_GRAPH` is not set here. `scope` is still architecture-checked (registry id, x64); `macos-remote` and `macos-status` are not. `macos-status` is exempt from the openssl check by id.
- The `concurrency` block is one of the four pinned places (`main-pin.test.js`): do not touch it.

`leg22` now creates `$RUNNER_TEMP/e2e-cert` itself for the wiring suite, and the later `cert22` step writes the same directory again. `e2e-cert.sh` uses `mkdir -p` and overwrites both files, so this is safe.

## t1-macos-leg.sh

```
suites="node-hook-client node-package node-wiring-e2e"      # the case on $want goes away
```

Everything else stays: `LIMIT_S=270`, deadline export, outcome per suite, exit codes.

## Registry

```
macos.cells:
  {os: macos-latest, node: "22", modes: ["remote"], suites: [node-hook-client, node-package, node-wiring-e2e, latency]}
  {os: macos-latest, node: "24", modes: ["remote"], suites: [node-hook-client, node-package, node-wiring-e2e]}
```

## State and errors

Outcome table unchanged. An output name that differs from `n<node>_<suite>` reads as an empty value, so the leg is `not-run` and the state `missing`, never `passed`. Records from before the merge hold legs 18 and 20 and read as `missing no valid record`; expected.

## Key test scenarios

- MW-20: suite order and certificate for 22 and for 24; the "no wiring suite" test is replaced by this loop.
- MW-22: wrong major, for example `v24.1.0` with argument `22`. MW-25: loop over 22 and 24, both with the wiring suite.
- `macos.test.js`: expected reasons name `node=22` instead of `node=18` (first registry leg). MW-10 summary rows: `| 22 | success | success | success | success |` and `| 24 | success | success | success | - |`.
- An empty `n22_node-wiring-e2e` reads `missing`, `not run: node=22 node-wiring-e2e`.
- Delivery: measured leg-22 time recorded; raise limits only above 200 s.
