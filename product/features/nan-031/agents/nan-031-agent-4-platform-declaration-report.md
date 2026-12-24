# C7 platform-declaration: agent report

Agent: nan-031-agent-4-platform-declaration (uni-js-dev). Not committed, as instructed.

Unimatrix entries consulted: #6071, #6072, #5910

## Files (under packages/unimatrix/)

- New: `lib/platform-modes.js`, `test/platform-modes.test.js` (`suite-mode: remote`)
- Callers: `bin/unimatrix.js`, `lib/{init,project-state,hook-route,resolve-runtime,install-store,wire}.js`
- Tests, additions only: `test/shim-entry.test.js` (parity), `test/install-store.test.js` (PD-04f); `test/helpers/launcher-fixture.js` now exports its existing `envFor`

## Results (Linux, Node 18.20.8)

| Run | Pass | Fail | Skipped |
|---|---|---|---|
| package | 992 | 0 | 2 |
| wiring-e2e | 45 | 0 | 0 |
| hook-client (includes other agents' uncommitted edits) | 987 | 0 | 1 |

- Audit and zero-deps: pass. `lib/hook-client/**`, `package.json`: no diff.
- Size gate: pass. Stripped 114996/115012 (16 B left), raw 202841/203058 (217 B left).
- `check-test-count`: **FAIL**, `test/hook-client/transport-uds.test.js` 33 -> 28. That file is C9's work in progress, not touched here.
- Mutation (scratch copy, darwin given `local`): existing refusal tests, every caller test in `platform-modes.test.js` and the shim parity tests fail.

## Test plan coverage

- PD-01 to PD-03, PD-04a to e and g, PD-06, PD-10: `platform-modes.test.js`. PD-04f: `install-store.test.js` (linux, darwin, freebsd; not win32, whose install path needs ACL tools). PD-08: `shim-entry.test.js`, with the control.
- PD-05: no pre-existing test case edited.
- PD-07: remaining `"linux"` literals in `bin/` and `lib/`: `shim-entry.js:102,143,145` (ADR-004) and the trust call at `bin/unimatrix.js:291`, reached only where local is supported.
- PD-09 belongs to C2 and C8. PD-11 needs the Windows CI cells; not run.

## Issues

1. The test-count failure above needs C9 to resolve it.
2. `shim-entry.test.js` and `install-store.test.js` get their `suite-mode` line from C8 (`remote`).
3. `init.js` is 633 lines and was over 500 before this change (+1 line).

## Knowledge Stewardship

- Queried: mcp__unimatrix__context_briefing -- 15 entries; used #6071 (ADR-004), #6072 (ADR-005), #5910 (installed-ness is decided before trust)
- Stored: nothing novel to store -- the design is ADR-004, and the shim and launcher ordering is already #5910
