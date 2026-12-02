# nan-025-agent-9-c6-infra-smoke — C6 report

## Files created (uncommitted, per instruction)
- scripts/ci/infra-smoke.sh (70 lines)
- scripts/ci/smoke-classify.js (107)
- scripts/ci/model-ensure.sh (70)
- scripts/ci/model.lock: real sha256 from `target/release/unimatrix model-download` into an empty cache. The embed crate downloads exactly two files (`download.rs`: model.onnx, tokenizer.json). Dir name is `sentence-transformers_all-MiniLM-L6-v2`.
- scripts/ci/requirements-infra.txt: exact pins, including transitive dependencies (pytest 9.2.0, pytest-timeout 2.4.0, pytest-json-report 1.5.0, pytest-metadata 3.1.1, pluggy 1.7.0, iniconfig 2.3.1, packaging 26.4, Pygments 2.21.0). The harness needs nothing else outside the stdlib: `import harness.conftest` works in a clean venv.
- scripts/ci/test/infra-smoke.test.js (10 tests: S-1..S-7, an all-deselected case, timing shape, CLI exit and marker)

No edits to the justfile, the infra-001 harness, suites or pytest.ini, or gate-lib.*.

## Tests
- `node --test scripts/ci/test/`: 132 pass, 0 fail (all selftest files).
- LOCAL IS-1: `just infra-smoke` gives `T1-GATE infra-smoke PASS`, rc 0, no docker.
- **First native smoke timing (warm model cache, release binary at d03d3a21): wall 277 s. Selected 37, passed 37, failed 0, xfailed 0** (733 collected, 696 deselected). This is about 4.6 min, below the ~10 min split threshold, so no T1/T2 split is needed.
- Unset `UNIMATRIX_BINARY` gives ERROR, exit 2. Missing pytest deps give ERROR, exit 2.
- IS-6: `INFRA_SMOKE_MARK=nonexistentmark` gives `ERROR pytest exit 5`, exit 2.
- model-ensure: a cache hit gives PASS (no network). IS-3, corrupt tokenizer.json: warning, re-download, PASS. IS-4, tampered lock: ERROR verify, exit 2.
- Not run: IS-2 (stale binary; covered by binary-verify), IS-5 (no Python 3.10 available), IS-7, and the GH-RUN items.

## Deviations / issues
1. pytest-json-report's `summary.collected` includes deselected items. The classifier reports `collected - deselected`, so an empty selection counts as 0 and gives ERROR.
2. In model-ensure, the `cargo run` fallback uses `timeout 600` where the pseudocode says 120, because the dev build compiles inside the timeout. The binary path keeps 120.
3. `--suites` runs write `suite-timing.json`, so they do not overwrite the smoke timing artifact.
4. The last local run was the IS-6 negative run, so `target/t1-out/smoke-timing.json` now holds that run. The 277 s figures above come from the IS-1 run.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing failed with "pool timed out while waiting for an open connection", so Unimatrix was unavailable. The ADR index was read from the file (ADR-008 #5989 applies).
- Stored: nothing. The json-report collected/deselected trap is worth storing as a pattern (topic infra-001), but Unimatrix was unavailable.

## Stage 3c rework 1 (R-01/R-26, AC-13, canary 11)
Defect: infra-smoke ran without a lock-verified model, so the negative-proof positive control passed with no model cache.
Fix:
- `model-ensure.sh --verify-only`: read-only presence and sha256 check. It never runs mkdir and never downloads; any miss gives ERROR (exit 2). The download-on-miss mode is unchanged.
- `infra-smoke.sh` runs that check before the python checks, so it works without pytest. On failure it prints `T1-GATE infra-smoke ERROR model <reason>` and exits 2. The same applies to infra-suite.
- `MODEL_LOCK` env override, used only by selftests.
- New selftests: model missing gives ERROR, sha mismatch gives ERROR, a verified model proceeds.
- C6 pseudocode and test plan updated (S-8, S-9, IS-6b).

Results:
- `node --test scripts/ci/test/`: 157 pass, 0 fail.
- Empty cache: `just infra-smoke` exits 2 with `ERROR model verify locked model not in cache (missing .../model.onnx)`. The cache stayed empty (no download).
- Warm cache: `just infra-smoke` PASS, 37 of 37, 276 s.
- `just negative-proof` with the cache: PASS for a, b1, b2, 540 s.
- t1-jobs.yml: both infra-smoke (line 123) and negative-proof (line 222) provision `model: 'true'`. No job runs infra-suite.
