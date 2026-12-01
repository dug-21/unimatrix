# nan-025-agent-14-c8-negative-proof report

## Files (uncommitted, per instruction)
- scripts/ci/negative-proof-paths.txt (8 globs, FR-48/D-029)
- scripts/ci/negative-proof-scope.sh (67 lines)
- scripts/ci/negative-proof.sh (115 lines)
- scripts/ci/negative-proof/mcp-corrupt-shim.py (132 lines)
- scripts/ci/test/scope.test.js (226 lines; 8th self-test file)

## Tests
- `node --test scripts/ci/test/scope.test.js`: 20/20 pass (NP-S1..S11 incl. S5b no merge-base, S6b valid before sha, REPO paths-list check).
- `just negative-proof` local (UNIMATRIX_BINARY=target/release/unimatrix rebuilt at HEAD 6a2d7a2e via `just build-release`; model cache hit): rc=0
  - a: control PASS; injection exit 1, `T1-GATE infra-smoke FAIL`, failed+error=26, shim corruptions=41
  - b control PASS; b1: 2 remote.json, `FAIL read-back` + `ambiguous`; b2: install.json absent, `FAIL install-layout`
  - `T1-GATE negative-proof PASS a b1 b2 detected (wall_s=547)`
- Earlier run without pytest deps: control (a) -> proof ERROR exit 2 (positive control works, canary 11 shape).
- Shim with NEGATIVE_PROOF_REAL_BINARY unset -> exit 2; `version` passthrough OK.
- `grep -rn "NEGATIVE_PROOF\|mcp-corrupt-shim" crates/` = 0 hits.
- `just negative-proof-scope` on branch: run=true, 49 machinery paths.

## Issues
- Proof wall time 547 s (~9.1 min) locally (two smoke runs dominate). Within the 10-min case (a) budget but adds ~9 min to machinery PRs; watch D-026 warm-T1 15-min budget at GH-RUN (NP-G5).
- `just py-deps` fails locally under PEP 668 (externally managed Python); used a scratch venv. Not in C8 scope.
- shellcheck not installed locally; `bash -n` clean.

## Knowledge Stewardship
- Queried: context_briefing / context_search -- ADR-011 #6021, pattern #6000 (same-job positive control), #5258.
- Stored: nothing novel to store -- implementation follows ADR-011 and #6000 directly; no new gotcha surfaced.

Unimatrix entries consulted: #6021, #6000, #6015, #5258

## Rework: RUNNER_TEMP defect (T1 run 46713309520 on 53d8da9c)
- Cause: work dir was `${RUNNER_TEMP:-${TMPDIR:-/tmp}}`; init-temp-home.js requires HOME under os.tmpdir() (NFR-05).
- Fix: `scripts/ci/negative-proof.sh` now uses `mktemp -d "${TMPDIR:-/tmp}/np.XXXXXX"`. No other scripts/ci RUNNER_TEMP use feeds init-temp-home (only t1-jobs.yml e2e-cert/latency use RUNNER_TEMP).
- Regression: `scope.test.js` asserts negative-proof.sh has no RUNNER_TEMP in its code and uses the TMPDIR mktemp form. 21/21 pass.
- Verified: HEAD 7b22083a rebuilt; `just negative-proof` with TMPDIR unset and RUNNER_TEMP set to a dir outside /tmp: rc=0, a/b1/b2 PASS, wall_s=542.
