# nan-031-agent-9-suite-modes-runner Report

Component: C8 suite-modes-runner. Not committed (as instructed).

## Files

| File | Change |
|---|---|
| `packages/unimatrix/test/run-hook-client.js` | One `node --test` process per file, 180 s limit, `T1_DEADLINE_EPOCH_MS`, selection by mode, mode audit (468 lines) |
| `packages/unimatrix/test/helpers/suite-modes.js` | New: `modeOf`, `auditSuites`, primitives, 8 exceptions |
| `packages/unimatrix/test/helpers/linux-local.js` | Reads `supportsMode`; new `requireLocalMode` |
| `packages/unimatrix/test/helpers/{stub-server,real-server,fake-package}.js`, `packages/unimatrix/test/c14-verifier.js` | `requireLocalMode` first in the 4 helpers; `supported` uses `supportsMode` |
| `packages/unimatrix/test/{c14-claude,c14-codex}.test.js` | UDS ingress in `before` only when `linuxLocal.skip` is unset (plus mode line) |
| `packages/unimatrix/test/hook-client/run-hook-client.test.js` | New, 19 tests |
| `packages/unimatrix/test/suite-modes.test.js` | New, 10 tests |
| 95 other `*.test.js` files | Mode line only |

`platform-modes.test.js` already had its mode line. No change to `lib/**`, `package.json`, `justfile` or `test-counts.json`.

## Results

Linux, Node 18.20.8, load average 40-60.

| Set | Before | After |
|---|---|---|
| hook-client | exit 0, 25 s | exit 0, 33 files, 50 s |
| package | exit 0, 183 s | exit 0, 47 files, 197 s |
| wiring-e2e | exit 0, 18 s | exit 0, 8 files, 21 s |
| opencode-plugin | exit 0, 1 s | exit 0, 7 files, 3 s |

- The two new files also pass on Node 24.18.1.
- `just node-audit-suites`, `node-test-count`, `node-size`, `node-zero-deps`: pass. Size: stripped 114996 of 115012 (16 bytes left), unchanged.
- SM-05 in a scratch worktree: exit 0 clean; exit 1 naming the file for an undeclared file and for a UDS suite declared `remote`.
- "Before" ran in a worktree without a server binary, so `compat-matrix`, `headless-smoke` and `wiring-e2e-local` skipped there and ran "after". Those skip lines are the only case names that differ, apart from new tests.
- `--only parity-layer2`: 3 of 4 files pass. `parity-layer2-uds` failed in 2 of 4 runs on `test_uds_fnf_and_sync_p95_under_20ms` (22.87 ms in the run whose value was recorded). The committed HEAD version failed in 2 of 3 runs on the same machine, once also in `test_replay_http_origin_frames_over_uds`. Cause is most likely machine load; not rerun on an idle machine.

## Case counts per platform (SM-20, SR-14)

Static `it()`/`test()` sites. macOS and Windows come from selection with a faked platform, not from real runners.

| Platform | Set | Before | After (with new tests) | Dropped |
|---|---|---|---|---|
| linux | hook-client | 32 files, 818 | 33 files, 837 | none |
| linux | package | 46, 869 | 47, 879 | none |
| linux | wiring-e2e | 8, 33 | 8, 33 | none |
| linux | opencode-plugin | 7, 37 | 7, 37 | none |
| darwin | hook-client | 32, 818 | 30, 780 | `transport-uds` 42, `parity-uds-framing` 10, `parity-uds-sync-stdout` 5 |
| darwin | package | 46, 869 | 45, 862 | `compat-matrix` 7, `headless-smoke` 10 |
| darwin | wiring-e2e | 8, 33 | 6, 28 | `wiring-e2e-local` 3, `pkg-binary-copy` 2 |
| darwin | opencode-plugin | 7, 37 | 7, 37 | none |
| win32 | hook-client | 32, 818 | 30, 780 | same 3 files as darwin |
| win32 | wiring-e2e | 8, 33 | 6, 28 | same 2 files as darwin |
| win32 | package, opencode-plugin | set skipped | set skipped | n/a |

| File | Why the loss is acceptable |
|---|---|
| `transport-uds` | Local transport only. Already skipped on Windows. ARCH 7 says 33; it is 42 because wave 1 (C9) added 9 sites for the Linux-only UDS clock |
| `parity-uds-framing` | UDS wire format only |
| `parity-uds-sync-stdout` | UDS response mapping only; the shared stdout writer stays covered by `transform.test.js` on every OS |
| `compat-matrix`, `headless-smoke` | Need a built server binary and skip without one; macOS cells have none |
| `wiring-e2e-local`, `pkg-binary-copy` | Already skipped off Linux by their own guards |

Mixed suites lose nothing: with darwin faked, `c14-claude` and `c14-codex` pass, their two local cases each skip, and the cloud cases run (SM-11a).

## Issues

1. ARCH 7 and the test plan (SM-20) give 33 cases for `transport-uds`; the real number is 42.
2. The new runner test takes about 45 s (it waits for real timeouts). In this environment it raised the hook-client set from 25 s to 50 s.
3. Not covered: no test asserts that the CLI passes concurrency 1 to the serial sets; RN-10 tests `runFiles` directly.
4. Needs CI: SM-12, RN-13, and the Windows `taskkill` path of RN-06.
5. The two new test files are not in `test-counts.json`, so the count guard does not protect them yet. The baseline was left unchanged as instructed.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- node:test runner patterns; Unimatrix entries consulted: #6071, #6072, #6086, #5782
- Stored: entry #6108 "Running node --test per file: inherited NODE_TEST_CONTEXT, process groups and split output lines" via context_store
