# Canary Evidence: nan-031

Expected markers are committed before the branch is pushed (#6039). Observed values are added afterwards.

## Ordinary canaries

Base: `1a61652f`, whose own T1 run [51502558225](https://github.com/dug-21/unimatrix/actions/runs/51502558225) is green. One break per branch.

| ID | Branch | Break | Expected |
|---|---|---|---|
| CAN-1 | `canary/nan-031-01-mcp-response` | `context_status` without a topic returns an internal error (`mcp/tools.rs`, rustfmt and clippy clean) | scope `code=true`; `T1-GATE infra-smoke FAIL` with failed + error at least 1; `negative-proof ERROR` through its control; verdict red naming `infra-smoke` |
| CAN-2 | `canary/nan-031-02-install-layout` | `install-store.js` writes a second credstore-shaped directory (`bin/remote.json`) | `T1-GATE init-temp-home FAIL`; `negative-proof ERROR` through its control; verdict red naming `init-temp-home`. Other Node cells may be red |
| CAN-3 | `canary/nan-031-03-retired-form` | a retired command form appended to `CLAUDE.md` | scope job fails, every gate skipped, verdict `FAIL` and its own log prints `CLAUDE.md:102` |
| CAN-4 | `canary/nan-031-04-scope-crash` | `exit 1` at the top of `t1-scope.sh` | the guard step still runs; every gate skipped; verdict `FAIL` naming scope, not `SCOPE-SKIP` |
| CAN-5 | `canary/nan-031-05-hung-file` | `test/hook-client/zz-canary-hang.test.js`, `remote`, one `it()` that never ends | `TIMEOUT hook-client/zz-canary-hang.test.js after 180 s` on Linux and Windows; the other files run; the `node-hook-client` cells are red within minutes; verdict red |
| CAN-6 | `canary/nan-031-06-macos-unassigned` | `runs-on` of `macos-remote` is a label no runner has | T1 completes green and `just t1-evidence` exits 0 while the macOS job is queued; `just t1-macos-status` prints `pending`, exit 1. After a cancel: summary and record `missing`, reader exit 1 |
