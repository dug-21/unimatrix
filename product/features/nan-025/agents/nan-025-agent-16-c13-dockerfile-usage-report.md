# nan-025-agent-16-c13-dockerfile-usage — Report

## Files modified
- product/test/infra-001/Dockerfile — removed builder `RUN cargo test --lib --workspace` (#979); comment 27 "dlopen during `cargo test --lib`" → "runtime dlopen".
- product/test/infra-001/USAGE-PROTOCOL.md — Docker block labelled "container portability check - not a gate (the gate is `just infra-smoke`)" plus bold lead-in; compose `PYTEST_ARGS="-m smoke"` lines deleted (TEST_SUITE in scripts/run.sh does not accept a marker, so no `TEST_SUITE=smoke` replacement); local block → `just build-release`, `just infra-smoke`, `just infra-suite SUITES=security`, raw pytest kept only for single test; PYTEST_ARGS example de-smoked; all gate-text rows (Stage 3c, bugfix Phase 3, validator, tester, bugfix manager, tier table, minimum-gate text) switched to `just ci-pr` / `just infra-smoke` / `just rust-test` / `just t1-evidence`.
- packages/unimatrix/test/run-hook-client.js — comments only: ci.yml → t1-jobs.yml; LOCAL Gate-3c layer2 → T1 parity-layer2 job (`just parity-layer2`). Syntax checked; no code change.

Not touched: harness/, suites/, pytest.ini, scripts/, justfile, docker-compose.yml.

## Guard
`node scripts/ci/one-method-guard.js` → FAIL, 18 retired-form hits, all in `.claude/agents/uni/{uni-rust-dev,uni-scrum-master,uni-tester,uni-validator}.md`, `.claude/rules/rust-workspace.md`, `.claude/skills/uni-release/SKILL.md`, `.claude/skills/uni-retro/SKILL.md` (other agent's scope). Zero hits in my files.

## Checks
- `git diff --exit-code origin/main -- product/test/infra-001/{harness,suites,pytest.ini,scripts}` clean.
- Nothing committed.

## Issues
- Pseudocode line 90 said to keep a `TEST_SUITE=smoke` form only if supported; it is not, so both lines were deleted.
- Remaining "CI" word at run-hook-client.js line 34 (`E2E_REQUIRE_LOCAL=1 in CI`) left as-is; not in the retirement row.
- USAGE-PROTOCOL keeps "Smoke Tests (`-m smoke`)" suite-reference heading (describes the marker, not a gate command).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing (nan-025 C13) — returned #5727 (infra-001 Dockerfile hard build gate lesson), #5321/#5624 (infra-001 patterns), #5983/#5982 (nan-025 decisions); no new guidance applied beyond the pseudocode.
- Stored: nothing novel to store — comment/doc-only edits; the Dockerfile gate lesson already exists as #5727.
