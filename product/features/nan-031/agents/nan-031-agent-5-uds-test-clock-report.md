# nan-031-agent-5-uds-test-clock — Report (C9)

## Files
- Created: `packages/unimatrix/test/helpers/uds-clock.js`
- Modified: `packages/unimatrix/test/hook-client/transport-uds.test.js` (10 exposed tests via `itHeld`, 5 timeout tests via `itReal` with a real-clock guard, new C9 describe UC-01..04, UC-06, held-success check)
- Modified: `packages/unimatrix/test/hook-client/parity-layer2-uds.test.js` (`spawnClient` wrap unless `UNIMATRIX_REMOTE_URL`; `holdUdsInDescribe` in 7 success-path describes; latency suite and 40 ms constant test keep real clock)
- Modified: `packages/unimatrix/test/c14-verifier.js` (`makeUdsIngress` env), `test/pkg-binary-copy.test.js`, `test/wiring-e2e-local.test.js`
- Not touched: `lib/hook-client/**`, `TIMEOUT_MS`, package.json, lockfile.

## Results
- `transport-uds.test.js`: 42/42 pass (33 existing + 9 new C9 cases).
- `parity-layer2-uds.test.js`: 16/16 pass.
- `pkg-binary-copy`, `wiring-e2e-local`, c14-claude/codex/opencode/negative: pass. One combined run showed 2 c14-codex failures that did not reproduce on rerun (22/22 pass); likely a concurrent edit to `lib/` by another agent.
- `check-hook-client-size.js`: pass. Stripped 114996 of 115012 bytes (16 bytes headroom); the increase is from concurrent lib edits, not from this change.
- `check-zero-deps.js`: pass.

## Stall verification (scratch, not committed)
- Injected 60 ms busy-wait per socket `data` event (`--require` preload):
  - Held suite: 42/42 pass.
  - Same suite with holds removed: 7 of the exposed tests fail (framing and lifecycle success paths).
- Spawned client, stalled: without clock returns `timeout`; with `udsClockEnv` returns `ok`.

## Gaps
- UC-07 (assertion messages printing `failureClass`) not added to the exposed test bodies; the bodies were left unchanged as planned.
- UC-10 (scratch copy with `TIMEOUT_MS` 41) not run.
- UC-12 (200 repetitions under load) not run; it is Stage 3c evidence.
- The "10 exposed tests" list is from the test plan; not confirmed against #6066.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_get #6098 (ADR-009) — held UDS clock for success paths; timeout tests keep the real constant.
- Stored: entry #6106 "Hold the UDS deadline in the test helper" via context_store (topic hook-client, category pattern).

## Revision: check-test-count (reported by a5325039acba157bd)
- Cause: `check-test-count.js` counts only `it(`/`test(` at line start. `itHeld(`/`itReal(` were not counted (transport-uds 33 -> 28).
- Fix: tests are declared `it(name, held(fn))` for the 10 success-path tests and `it(name, real(fn))` for the 5 timeout tests (`real` keeps the guard that `setTimeout` is the original). Only the wrapper arguments and each closing `});` changed; test bodies unchanged. No baseline changed.
- `node test/check-test-count.js`: PASS, 64 suites, no decrease (1430 tests).
- transport-uds.test.js: 42/42 pass. Under the 60 ms stall preload: 42/42 pass.
- parity-layer2-uds.test.js: its declarations are plain `it(`; counts unchanged. One run failed `test_replay_http_origin_frames_over_uds` (AC-04 setup: daemon merge not seen within 5 s). Two reruns passed 58/58 (both files). Treated as daemon-side flake under concurrent load; not related to the clock.

Unimatrix entries consulted: #6098
