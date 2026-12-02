# C6 infra-001 native smoke + model cache + timing — Test Plan

ADR-008 #5989, D-009. Risks: R-12, R-13, R-31, R-09. ACs: AC-08, AC-09, AC-16. Canary 16 (D-030).

## Classifier (SELFTEST — `scripts/ci/test/infra-smoke.test.js`)
Feed `infra-smoke.sh` classification fixture `smoke-report.json` + pytest exit code (classification factored so it runs without pytest).

| Case | pytest exit | report | Expect |
|---|---|---|---|
| S-1 | 0 | collected 15, `failed` key absent | PASS, exit 0 |
| S-2 | 1 | failed 2 | FAIL, exit 1 |
| S-3 | 1 | failed 0, error 3, collected 15 | FAIL, exit 1 (R-31) |
| S-4 | 1 | collected 15, no failed/error (session abort / GH#685 preflight) | ERROR, exit 2 |
| S-5 | 0 or 5 | collected 0 | ERROR, exit 2 |
| S-6 | 2, 3, 4 | any | ERROR, exit 2 |
| S-7 | 1 | report file missing | ERROR, exit 2 |
| S-8 | — | model missing / sha mismatch in `UNIMATRIX_MODEL_CACHE` | `T1-GATE infra-smoke ERROR model`, exit 2, pytest not run (R-26) |
| S-9 | — | lock-verified model | proceeds past model check |

## LOCAL
| ID | Assert |
|---|---|
| IS-1 | `just infra-smoke` on HEAD: `T1-GATE infra-smoke PASS`; `smoke-timing.json` with `{sha,mark:"smoke",collected,passed,failed,xfailed,wall_s,durations}`; no docker invoked |
| IS-2 (R-13 s3) | `UNIMATRIX_BINARY` = binary whose `version` mismatches -> ERROR exit 2 (via binary-verify or preflight), never FAIL |
| IS-3 (R-12 s3) | corrupt one file in model cache -> `just model-ensure` re-downloads, verify PASS |
| IS-4 | tamper `model.lock` sha -> `model-ensure` exit 2 after retries |
| IS-5 | Python 3.10 interpreter -> `py-deps`/`infra-smoke` exit 2 naming 3.11 requirement (tomllib) |
| IS-6b (R-26 s4, canary 11) | `UNIMATRIX_MODEL_CACHE` = empty dir -> `just infra-smoke` ERROR model, exit 2, no download |
| IS-6 | `INFRA_SMOKE_MARK="nonexistentmark"` -> collected 0 -> ERROR |
| IS-7 | Stage 3c suites: `just infra-suite "protocol tools lifecycle"` pass (lint remediation behavior-neutral) |

## GH-RUN
| ID | Assert |
|---|---|
| IS-8 (AC-08, R-13 s1) | `t1 / infra-smoke`: `binary-verify` PASS sha=HEAD, preflight pass, PASS marker, `smoke-timing.json` artifact, no docker |
| IS-9 (AC-09, R-12 s1) | first run: `::warning::model cache miss`, download, verify PASS; later run cache hit on `t1-model-v1-<hash>`, no `model-download` in infra-smoke or rust-test logs |
| IS-10 (AC-16) | smoke wall time cold/warm; T1/T2 split decision recorded (split only via `INFRA_SMOKE_MARK` + `infra-smoke-deselect.txt` if warm smoke > ~10 min) |

## REPO
infra-001 `harness/`, `suites/`, `pytest.ini` byte-identical to `origin/main`. Cache path is `${{ env.UNIMATRIX_MODEL_CACHE }}` from `ci-env`. `requirements-infra.txt` exact pins.

## CANARY #16 (D-030)
Throwaway branch edits a real MCP tool handler in `crates/**` (e.g. `context_store` returns wrong field). Assert: `t1 / infra-smoke` failure with `T1-GATE infra-smoke FAIL`, `failed+error >= 1`; `negative-proof` logs `run=false` (crates outside globs); `t1-verdict` failure. Branch deleted; change never on feature branch.
