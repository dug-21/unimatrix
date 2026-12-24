# C9 uds-test-clock — Test Plan

Covers R-14; AC-16. Files: `helpers/uds-clock.js` and the suites that use it. All are `local`, so Linux only.

## Helper (cases in `transport-uds.test.js`)

All new C9 cases go in that file. No new `local` test file: the count stays at 11 (SM-06).

- UC-01: after `holdUdsDeadline()`, `setTimeout(fn, 40)` runs at 10 s and `setTimeout(fn, 39)`, `(fn, 41)` and `(fn)` are unchanged. Extra arguments, `unref`, `clearTimeout`, `ref` and `util.promisify(setTimeout)` still work. The delay is read from the transport's `TIMEOUT_MS`, not repeated.
- UC-02: `restore()` puts the original `setTimeout` back, also when the test body throws. A second `restore()` does nothing. Nested holds restored inner first end with the original. Restoring out of order (outer first) **throws**. The case itself cleans up afterwards.
- UC-03: preloaded with `NODE_OPTIONS=--require`, it installs itself in the child. An existing `NODE_OPTIONS` value is kept, and a path with a space works.
- UC-04: a process that held the clock exits promptly after a successful post. No 10 s wait (assert under 5 s).

## Success paths with a stall of at least 60 ms

A stall blocks the event loop with a busy-wait between the start of the request and the reply, in client and stub.

- UC-05: each of the ten exposed tests in `transport-uds.test.js` passes under the stall with the clock: `test_write_accepts_exactly_1mib`, `test_read_rejects_zero_declared_length`, `test_read_rejects_over_1mib_declared_length`, `test_read_accepts_exactly_1mib_response`, `test_sync_accumulates_chunked_response`, `test_map_fnf_flush_to_status_0`, `test_fnf_uses_socket_end_not_destroy_before_finish`, `test_fnf_never_reads_response`, `test_sync_end_before_complete_frame_fails_connect`, `test_settle_once_data_wins_over_end`. This list comes from reading the file; delivery confirms it against #6066.
- UC-06: **control**: the same stall without the clock makes at least one in-process test and one spawned-client test return `failureClass: 'timeout'`. Without this, UC-05 proves nothing.
- UC-07: success assertions compare the whole result or print `failureClass`, so a timeout is distinguishable from a connect error (#6066).
- UC-08: spawned clients pass under the stall: `c14-verifier` UDS legs, `pkg-binary-copy`, `wiring-e2e-local`, `parity-layer2-uds`. The stall is a second preload. The helper leaves no marker; the proof that the clock preload ran is the contrast with UC-06: the same spawned client with the stall and **without** the clock must time out. If that control passes, UC-08 proves nothing. The last two suites need the server binary: run through `just node-wiring-local` and `just parity-layer2`.

## Timeout paths keep the real constant

- UC-09: `test_map_deadline_timeout`, `test_fnf_flush_timeout_resolves_ok_false`, `test_sync_deadline_mid_read_destroys_and_timeout`, `test_all_timers_unref` and `test_timeout_constants_are_40ms` do not hold the clock. CHK: their bodies are unchanged in the diff. Guard: the timeout tests assert that `setTimeout` is the original when they start, so a leaked hold fails them.
- UC-10: with a scratch copy where `TIMEOUT_MS` is 41, the constant test fails (one-time CHK).
- UC-11 (REV): `lib/hook-client/**` has no diff.
- UC-12 (CHK): 200 repetitions of the UDS suites under CPU load show no failure. Supporting evidence only; the stall tests are the proof.
