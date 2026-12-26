# C3 Evidence output: test plan

File: `t1-evidence.js`. Risks: R-05, R-06, R-07, R-12, R-22, R-23. ACs: 09, 11, 12.

## Guard: the rule does not change (D-028)

`git diff <delivery base> -- scripts/ci/t1-runs.js scripts/ci/t1-main-status.js` is empty. The bodies of E-2, E-4, E-7, RR-08 and RR-47 are unchanged in the diff of the test files.

## Run-state selftests (whole command, `gh` stub)

| ID | Case | Exit and text |
|---|---|---|
| E-1 | Fixture with 45 jobs | 0, PASS |
| EV-1 | Every gate `success`, arm64 `latency` queued, then in progress; run `in_progress` | 1, `T1 still running on HEAD (run <id>)` |
| EV-2 | Every gate `success`, arm64 `latency` cancelled, run concluded `cancelled` | 1, `newest T1 run <id> on HEAD concluded cancelled` |
| EV-3 | `cache_builds` and `full_proof` present, absent, malformed | Same exit code, 0 for a green run and 1 for a red one |
| EV-4 | Manifest not downloadable | 2, unchanged |
| EV-5 | arm64 `latency` `failure`, run `success` | 0 (E-7 and RR-08 cover it once the fixture holds the cell) |
| EV-6 | Attempt 2 after a re-run of `latency` only | 0, `attempt=2` |
| EV-7 | Loop over all 14 gating arm64 cells: removed, duplicated, `failure`, `cancelled` | 1; the blocker names the cell, with `node=` for the Node jobs |
| EV-8 | Fork mode (`T1_EVIDENCE_FORK=1`): full run, then one arm64 cell failed | 0, then 1 |
| EV-9 | Rows of the fixture | 15 rows contain `arm64` or `ubuntu-22.04-arm`; the mode column starts at the same position in every row (width 62) |

`main-status.test.js`: a `main` run that waits only for `latency` is `FAIL running`, exit 1.

## Duration line (`durationLine`, extends RR-14)

`w` = `cache warm (build warm, build-arm64 warm)`.

| ID | Input | Expected |
|---|---|---|
| DL-1 | 14.6 min, `full_proof: true`, both warm | `T1 14.6 min (limit 20, full negative-proof), ` + w + `, attempt 1` |
| DL-2 | 9.2 min, `false`, warm and cold | `T1 9.2 min (limit 15), cache cold (build warm, build-arm64 cold), attempt 1` |
| DL-3 | 9.2 min, no new fields | `T1 9.2 min (limit 15, negative-proof unknown), cache unknown (build unknown, build-arm64 unknown), attempt 1` |
| DL-4 | 17.0 min, `true` / `false` / `null` / absent | No `OVER` / ` OVER` / ` OVER` / ` OVER` |
| DL-5 | 21.0 min, `true` | limit 20, ` OVER` |
| DL-6 | Exactly 15.0 at limit 15, exactly 20.0 at limit 20 | No `OVER` |
| DL-7 | Verdict completed before the run started; missing or unparsable times | `T1 ? min`, no `OVER` |
| DL-8 | `full_proof` `"true"` (string), `1`, an object | Unknown, limit 15 |
| DL-9 | `cache`, `cache_builds` values with odd text, a newline and `T1-GATE t1-evidence PASS`; `cache_builds` null, an array, extra keys | `unknown`; one line; nothing echoed; no throw |
| DL-10 | Real output file of `t1-verdict.js` for a full run, served by the stub | Values agree on both sides |

DL-3 covers a manifest whose old `cache` field says `warm`: the run may not read as warm when the build states are missing (OQ-1 of this plan).
Exit code: a 21-minute green run is exit 0.

## Real runs

| Check | Run | Expected |
|---|---|---|
| Output on the delivery HEAD | DEL | Exit 0, 45 cells, 15 arm64 rows, none cut |
| Cache state | DEL | One cold and one warm real run match the rust-cache log of both builds |
| Limit | DEL | `limit 20, full negative-proof`, and both scope steps show `run=true` |
| K1, K2, K4 | CAN | Exit 1 with the texts in runner-proof |
