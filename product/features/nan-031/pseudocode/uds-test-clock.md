# C9 uds-test-clock (JS)

**Purpose:** UDS success-path tests stop racing the real 40 ms deadline (AC-16, ADR-009 #6098). `TIMEOUT_MS` and production code do not change.

## test/helpers/uds-clock.js (new)

```
{ TIMEOUT_MS } = require("../../lib/hook-client/transport-uds")
HELD_MS = 10000

holdUdsDeadline() -> restore()
    original = globalThis.setTimeout
    held(fn, ms, ...args) = original(fn, ms === TIMEOUT_MS ? HELD_MS : ms, ...args)
    copy own property descriptors of original onto held        # util.promisify.custom
    globalThis.setTimeout = held
    restore(): a second call does nothing; if globalThis.setTimeout === held, set it back to original;
               otherwise throw "setTimeout was replaced after holdUdsDeadline"

udsClockEnv(env) -> env copy with
    NODE_OPTIONS = <existing NODE_OPTIONS + " "> + --require "<this file, backslashes and quotes escaped>"

if preloaded: holdUdsDeadline()
    preloaded = module.parent && module.parent.id === "internal/preload"

module.exports = { holdUdsDeadline, udsClockEnv, HELD_MS }
```

- `transport-uds.js` looks up the global `setTimeout` on each call, so the wrap reaches it, also in an installed copy of the client.
- The returned timer is a real one: `unref` and `clearTimeout` work. The client calls `unref`, so no 10 s timer holds a process open.
- Harness timeouts (5 s) are shorter than 10 s, so a real hang still fails in the harness.

## In-process use: transport-uds.test.js

All new C9 cases, helper cases included, go in this file. Add no `local` test file: ARCH 7 fixes the count at 11.

Install per test, not per file, because timeout tests share the file.

```
withHeldDeadline(body) = async function () {
    const restore = holdUdsDeadline(); try { await body.call(this) } finally { restore() } }
```

| Tests | Clock |
|---|---|
| Every test that calls `post` on a reachable stub and expects a result other than `timeout`: `accepts_exactly_1mib`, `read_rejects_zero`, `read_rejects_over_1mib`, `read_accepts_exactly_1mib_response`, `accumulates_chunked`, `map_fnf_flush`, `fnf_uses_socket_end`, `fnf_never_reads`, `sync_end_before_complete`, `settle_once` | held |
| `map_deadline_timeout`, `fnf_flush_timeout`, `sync_deadline_mid_read`, `timeout_constants_are_40ms`, `all_timers_unref` | **real** |

That is the 10 exposed tests of SCOPE B5 by reading the file; delivery confirms by running with the stall below.

## Spawned clients

| File | Change |
|---|---|
| `test/c14-verifier.js` `makeUdsIngress` | returned `env: udsClockEnv(machineEnv(m))`. `runHookCommand` merges it over `process.env`. Not in `makeHttpIngress` |
| `test/pkg-binary-copy.test.js` | `env = udsClockEnv(env)` after the `UNIMATRIX_` keys are removed |
| `test/wiring-e2e-local.test.js` | build `env` with `udsClockEnv`. The Rust server ignores `NODE_OPTIONS` |
| `test/hook-client/parity-layer2-uds.test.js` | `spawnClient`: wrap `env` unless `UNIMATRIX_REMOTE_URL` is set. In-process `server.udsPost` calls in success-path suites: hold in `before`, restore in `after`. The latency suite and the 40 ms constant test keep the real clock. `spawnRustHook` unchanged |

`udsClockEnv` must respect a `NODE_OPTIONS` already in `env` or, if absent there, in `process.env`, because these helpers merge the two.

## Errors

`restore` throws on out-of-order restore, so a leaked wrap is seen. A failing test still restores through `finally`.

## Key test scenarios

- Injected stall of at least 60 ms (block the event loop between `post` and the reply): each exposed test passes with the clock; at least one is shown to fail without it.
- Same through a spawned client, using a second preload that stalls. The control without the clock must time out: that contrast proves the clock preload ran. The helper leaves no marker.
- A call with 41 ms is not stretched. `util.promisify(setTimeout)` still works while held.
- Timeout tests take about 40 ms and fail if `TIMEOUT_MS` changes.
- Repository path containing a space: the preload still loads.
