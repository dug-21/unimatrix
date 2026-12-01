# C13 — #979 Dockerfile + USAGE-PROTOCOL + run-hook-client comments — D-016, ADR-014 #6018

## Purpose
Remove the infra-001 Docker builder unit-test gate (#979); rewrite infra-001 gate instructions to `just`; relabel Docker as a non-gate portability check; update workflow references in `run-hook-client.js` comments. No harness/suite/pytest.ini edits (release-shared; must stay byte-identical).

## product/test/infra-001/Dockerfile (not release-shared; release builds root `Dockerfile`)
- Delete lines 41–42:
  ```
  # Run unit tests as baseline gate
  RUN cargo test --lib --workspace
  ```
- Line 27 comment "…for the link step and for dlopen during `cargo test --lib`." → "…for the link step and for runtime dlopen." (The Dockerfile is outside guard scope, but the retired form is removed anyway for AC-22 grep clarity.)
- Nothing else changes; `RUN cargo build --release --package unimatrix-server` stays.

## product/test/infra-001/USAGE-PROTOCOL.md (line numbers on HEAD 5b4909bf)
| Line(s) | Current | New |
|---|---|---|
| section heading above ~78 (Docker run block) | Docker commands | Prefix the Docker subsection with: "**Container portability check — not a gate.** The gate is the native run below (`just infra-smoke`)." |
| 89–90 | `# Smoke tests only (~30s)` + `PYTEST_ARGS="-m smoke" docker compose …` | `# Smoke marker set (portability check only)` + `TEST_SUITE=smoke docker compose …` **only if** the compose entrypoint supports a marker via TEST_SUITE; otherwise delete both lines. Implementer checks `docker-compose.yml`/entrypoint; do not edit them. |
| 97–113 local block | `cargo build --release`, raw pytest incl. `python -m pytest suites/ -v -m smoke` (111) | Replace with: `just build-release`; `export UNIMATRIX_BINARY="$PWD/target/release/unimatrix"`; `just infra-smoke  # smoke marker set, native, gate`; `just infra-suite SUITES=security  # named suites`; keep "Specific test" and "Single suite" raw pytest lines (no smoke marker) for debugging. |
| 123 | PYTEST_ARGS row example "(e.g., `-m smoke`, `-k test_store`, `--tb=short`)" | "(e.g., `-k test_store`, `--tb=short`)" |
| 146 | "alongside `cargo test`" | "alongside the workspace unit tests (`just rust-test`)" |
| 148 | "Run `cargo test --lib` (unit tests — existing gate requirement)" | "Run `just ci-pr` (includes `just rust-test` and `just infra-smoke`)" |
| 149 | raw pytest full run | "Run the relevant suites: `just infra-suite SUITES=<names>`" |
| 162 | table row "Any change at all \| `smoke` (minimum gate)" | keep (no command) |
| 164 | "**Minimum gate requirement:** `pytest -m smoke` must pass before Gate 3c." | "**Minimum gate requirement:** `just infra-smoke` (inside `just ci-pr`) must pass, and `just t1-evidence` must cite a green T1 run on HEAD before Gate 3c." |
| 172 | "Run `cargo test --lib` (unit tests)" | "Run `just ci-pr`" |
| 174 | "Run `pytest -m smoke` as a regression baseline" | "Confirm `just infra-smoke` passed in that run (regression baseline)" |
| 211 | tier table Smoke command `pytest -m smoke` | `just infra-smoke` |
| 212 | Full suite `pytest suites/` | unchanged (no smoke marker) |
| 318 | "Run `cargo test --lib` — existing requirement, unchanged." | "Run `just rust-test` (via `just ci-pr`)." |
| 328 | "Verify `pytest -m smoke` passed (minimum gate)." | "Verify `just ci-pr` (incl. `infra-smoke`) and `just t1-evidence` passed (minimum gate)." |
| 342 | "Run `pytest -m smoke` as regression baseline." | "Run `just infra-smoke` as regression baseline." |

After editing, `node scripts/ci/one-method-guard.js` must report 0 hits for this file. Line numbers are guides; match by text.

## packages/unimatrix/test/run-hook-client.js (comments only)
- Line 47: "it does not rely on a ci.yml comment." → "it does not rely on a workflow comment (t1-jobs.yml)."
- Lines 49–50: "(documented in .github/workflows/ci.yml AND enumerated by the audit set below)" → "(documented in .github/workflows/t1-jobs.yml AND enumerated by the audit set below)"
- Line ~52 "scoped to the LOCAL Gate-3c `layer2` step (test:hook-client:layer2), not CI." → "run by the T1 `parity-layer2` job (`just parity-layer2`) against the build-once binary."
- Any other `nan-024-e2e.yml` mention in `packages/unimatrix/test/**` comments → `t1-jobs.yml` (grep and replace; comments only; no code change, so test counts unchanged).
This file is outside the negative-proof globs except via `test/helpers/` (it is not in helpers) — comment-only change, no proof impact.

## Error handling
N/A (docs). Validation is by `one-method-guard` and diff review.

## Key test scenarios
- `git diff origin/main -- product/test/infra-001/Dockerfile` shows only the two removed lines + comment edit; `grep -n "cargo test" product/test/infra-001/Dockerfile` empty.
- `git diff --exit-code origin/main -- product/test/infra-001/harness product/test/infra-001/suites product/test/infra-001/pytest.ini product/test/infra-001/scripts` clean.
- `one-method-guard` PASS; `node packages/unimatrix/test/check-test-count.js` PASS (comment-only edit).
- PR body contains `Closes #979`.
