# C5 macOS workflow: test plan

Files: `t1-macos.yml`, `t1-macos-leg.sh`, `macos` key of the registry. Risk: R-20. ACs: 14, 16, 22.

## Selftests

| ID | Change | Expected |
|---|---|---|
| WG-02 | `macos.cells` | Exactly 22: hook-client, package, wiring-e2e, latency; 24: the first three |
| WG-03 control | Changed declaration | Names legs 22 and 24 |
| MW-20, MW-23 | Leg 22 and leg 24 | Same three suites in order, `e2e-cert` before the wiring suite, 270 s deadline |
| MW-20 (18 and 22 without wiring) | Removed; replaced by the case above | A leg without the wiring suite no longer exists |
| MW-20a, MW-21, MW-24 | Version 20 becomes 22 | Behaviour unchanged |
| MW-22 | Wrong major, missing or invalid argument, with 22 and 24 | Exit 2, nothing run |
| MW-25 | 22 and 24 past the deadline | Package **and** wiring `not-run` on both |
| MW-01..MW-11, property | Legs 18/20 in names and reasons become 22/24 | Outcome table unchanged |
| MW-10 | Summary row for 22 | Wiring column shows a result, not `-` |
| MA-1 | `n22_node-wiring-e2e` empty, everything else `success` | `missing`, `not run: node=22 node-wiring-e2e` |
| MA-2 | Record that holds legs 18, 20, 22, 24 (an old run) | Reader: `missing`, never `passed` |
| MA-3 | Output names built from the registry | Exactly `started` and the seven `n22_*`, `n24_*` names of the brief |

`macos-abandoned-run.json` is a real capture and keeps its content; the test must pass with it.

## Inspection

- Every output in `t1-macos.yml` equals a name of MA-3 (this workflow side has no selftest); `started` reads `steps.prov22.outcome`.
- No step, output or comment for 18 or 20. The `scope` and `macos-status` jobs pin Node 24.
- Limits (AC-22): leg limit 270 s below the 300 s step limit; steps sum to 16 of 30 minutes. The comment that gives the sum ("28 of the 30") is updated.

## Real run

| Check | Run | Expected |
|---|---|---|
| Status | DEL, `just t1-macos-status` | A valid state with legs 22 and 24, or `missing`; quoted as printed. It never blocks |
| Leg 22 time | First run with a runner | Recorded; above 200 s, raise both limits. Without a runner, say so |
| Docs-only change | K5 | `macos-status` green, `missing (not required: non-code change)` |

Cancel the macOS runs of the canaries, except K5's.
