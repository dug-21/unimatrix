# nan-031-agent-15-test-counts

Unimatrix entries consulted: #6072

## Changed
- `packages/unimatrix/test/fixtures/test-counts.json`: three entries added; `_comment` names them and the reason (the file has no per-file field). No existing entry changed. Not committed.

| File | Count | Justification |
|---|---|---|
| `test/suite-modes.test.js` | 10 | New in nan-031; tests the suite-mode audit. Unlisted, so the guard did not count it (W-4, D-051) |
| `test/hook-client/run-hook-client.test.js` | 19 | New in nan-031; tests the runner. Unlisted, same reason |
| `test/platform-modes.test.js` | 11 | New in nan-031; tests the platform-mode declaration. Same gap; not named by W-4, added on the leader's follow-up instruction |

Counts come from the guard's own `count()`. A real run of each file executes the same number (10, 19 and 11).

## Tests
- `just node-test-count`: PASS, 67 suites, 1470 tests.
- `check-test-count.test.js` 3/3, `suite-modes.test.js` 10/10, `run-hook-client.test.js` 19/19, `platform-modes.test.js` 11/11 (local Node only).
- One case commented out in each file in turn: exit 1 each time, `10 -> 9`, `19 -> 18` and `11 -> 10`. Files restored; no diff in any.
- Size gate: pass, stripped 114996/115012 (16 left), raw 202841/203058 (217 left). `lib/hook-client` not touched. No dependency change.

## Issues
- 33 suites on disk are still unlisted. All predate this branch; not added.
- 13 listed suites now have more cases than their baseline, 171 in total, so that many could be dropped unnoticed. Not changed.
- The guard does not report unlisted suites, so this gap can recur.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADR #6072 read; no entry covered this gap
- Stored: entry #6116 "check-test-count passes silently for suites missing from test-counts.json; new suites must be listed by hand" via context_store
