# C4 Verdict: test plan

File: `t1-verdict.js`, tests in `verdict.test.js`. Risks: R-06, R-07, R-12, R-22. ACs: 08, 12.

## Selftests

| ID | Case | Expected |
|---|---|---|
| V-1, VC-01 | Full run | Exit 0. Manifest version 2; keys in order `version, outcome, sha, run_id, event, scope, cache, cache_builds, full_proof, gates` |
| VA-1 (V-6 extended) | Loop: each counted registry job removed from `needs` | Exit 2, `missing from needs: <id>`, no manifest. The loop covers the 11 `-arm64` ids (fixed count) |
| VA-2 | Loop: each of the 11 ids with `failure`, `cancelled`, `skipped`, `abandoned`, `''`, `undefined`, `odd` | Exit 1; last line starts with `T1-GATE t1-verdict FAIL results failing:` and names the id; x64 ids not named |
| VA-3 | Every x64 gate `success`, every arm64 gate `skipped`, scope `code=true` | Exit 1, all 11 named. x64 never stands in (FR-13) |
| V-7 | `latency` in `needs`, also with `failure` | Exit 2 |
| VC-02, VC-04 | Docs-only: all skipped; one arm64 job that ran | 0 SCOPE-SKIP; 1 `ran on a non-code change: <id>` |

**`cacheStates` (VA-4, replaces VC-15).** Raw values `true` is warm; `false` and any other text cold; `''`, `null`, missing key, missing outputs and missing job unknown. All nine combinations of the two builds: `unknown` if either is unknown, else `cold` if either is cold, else `warm`. `cache_builds` has exactly the keys `build` and `build-arm64`.

**`fullProof` (VA-5).** `negative-proof` and `negative-proof-arm64`, both ways round:

| Outputs | Result |
|---|---|
| `'true'` with anything (`'true'`, `'false'`, missing) | `true` |
| `'false'`, `'false'` | `false` |
| `'false'` + missing, both missing, `''`, `'True'`, boolean `true`, job absent | `null` |

The manifest holds a JSON boolean or `null`, not a string.

**Skipped-consumer line (VA-6, extends V-4).**

| Case | Expected |
|---|---|
| `build` failed, x64 consumers skipped | Line for `build` lists only ids without `-arm64` |
| `build-arm64` failed, its six consumers skipped | Line for `build-arm64` lists exactly the six `-arm64` consumers, no x64 id |
| Both failed | One line each |
| `build-arm64` `cancelled` or `abandoned` | Line printed |
| Scope-skip | No such line |

**Text.** The mode column starts at the same position in every row (width 24, longest id 23). The run summary contains the failing `-arm64` id. Hostile outputs for `cache-hit` and `full-proof` never reach stdout or the summary (extends VC-13).

**Commit order.** At commit B the registry has no arm64 job: `cache_builds["build-arm64"]` is `unknown` and the exit code is unaffected. Assert with a registry reduced to the x64 jobs, so the case stays valid after commit C.

## Real runs

| Check | Run | Expected |
|---|---|---|
| Red on an arm64-only failure | K1, K2 | `failing: rust-test-arm64`; `failing: node-hook-client-arm64` |
| Unassigned job | K4 | Raw `needs` value recorded; verdict red, `build-arm64` named |
| Outputs wired | DEL | `build-arm64` not `unknown`; `full_proof` `true` |
