# C8 Negative proof — Test Plan

ADR-011 #6021, D-004, D-008, D-015, D-024, D-029. Risks: R-01 (High), R-03, R-08, R-24, R-31. ACs: AC-13, AC-14, AC-15. UOs: UO-06, UO-07 (bounded). Canaries 10, 11, 12, (15, 16 scope logs).

## SELFTEST — `scripts/ci/test/scope.test.js` (fixture git repo built in tmp)
| Case | Setup | Expect |
|---|---|---|
| NP-S1 | change only `README.md` | `run=false`, base logged |
| NP-S2 | change `scripts/ci/infra-smoke.sh` | `run=true`, matched path logged |
| NP-S3 | change each glob family once: `.github/x`, `justfile`, `product/test/infra-001/suites/x.py`, `packages/unimatrix/lib/a.js`, `bin/b.js`, `test/helpers/c.js`, `package.json` | `run=true` each |
| NP-S4 | rename machinery file out of scope (`git mv scripts/ci/a.sh docs/a.sh`) | `run=true` (`--no-renames`) |
| NP-S5 | no `origin/main` ref / no merge-base | `run=true`, reason logged |
| NP-S6 | `before` = zero SHA (main push mode) | `run=true` |
| NP-S7 | paths file unreadable | `run=true` |
| NP-S8 | changed file named `::error::x` | printed `  path: :​:error::x` (inert, R-24 s2) |
| NP-S9 | `GITHUB_OUTPUT` set | file contains `run=true|false` |
| NP-S10 | empty commit | `run=false` |
| NP-S11 | `packages/unimatrix/test/other.test.js` (not helpers) | `run=false` (documents glob boundary) |

## REPO
- `negative-proof-paths.txt` == FR-48 list exactly (8 globs, `:(glob)` magic).
- `grep -r NEGATIVE_PROOF crates/` = 0 hits; no shim identifier in `crates/` (FR-51).
- No workflow-level `paths:` on T1 (in-job evaluation).

## LOCAL (pre-push dry run)
`just negative-proof` on HEAD: control (a) PASS, injection exit 1 with `T1-GATE infra-smoke FAIL`, `failed+error>=1`, `shim.log` lines >= 1; b1 two `remote.json`, `FAIL read-back` + `ambiguous`; b2 `install.json` absent, `FAIL install-layout`; final `T1-GATE negative-proof PASS`. Record wall time.

Shim argv cases exercised during the local run (observable in `shim.log`/process): `version` passthrough (binary-verify PASS), `--project-dir d serve --stdio` intercepted, `serve --foreground` passthrough (daemon_server smoke tests pass in control and are not counted). `NEGATIVE_PROOF_REAL_BINARY` unset -> shim exit 2 -> proof ERROR (one manual check).

## GH-RUN (feature run on HEAD)
| ID | Assert |
|---|---|
| NP-G1 (R-08 s3) | log `run=true`, base SHA, matched paths |
| NP-G2 (R-01 s1) | each case preceded by control PASS in same job |
| NP-G3 (R-01 s2, R-03 s1) | case (a): shim log count > 0, `failed+error >= 1`, marker FAIL, exit 1 |
| NP-G4 (AC-14) | b1, b2 asserts as LOCAL |
| NP-G5 (R-03 s2, R-31 s1) | case (a) < 10 min; job ends without orphan `unimatrix` (no cleanup kill line); proof wall time recorded; total warm T1 <= 15 min or FR-32 split |
| NP-G6 (R-31 s2) | `smoke-report.json` from case (a) shows `failed >= 1` among stdio tests; if error-only, revise shim target choice before Gate 3c |

## CANARY
- #10 `infra-smoke.sh` neutered to print `T1-GATE infra-smoke PASS` then `exit 0` (ruling 5) -> injection exits 0 -> `t1 / negative-proof` FAIL (exit 1), `t1-verdict` failure.
- #11 remove model cache step from `negative-proof` job only -> control (a) not PASS -> proof ERROR (exit 2), not PASS.
- #12 leg C produces no `remote.json` -> b1 control fails -> ERROR.
- #15/#16 scope logs: 15 `run=true`, 16 `run=false` (cite).

## Post-merge
UO-07 live no-op: `T1-GATE negative-proof PASS no-op (base=<sha>, 0 machinery paths)` on unrelated PR.
