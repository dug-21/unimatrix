# C12 — Gate 3c + retirement edits — ADR-014 #6018, D-003, D-019, D-022, D-023, D-033

## Purpose
After delivery exactly one CI method remains in the `uni` workflow: `just` recipes. Edit protocols/agents/rules/skills/CLAUDE.md, delete the two old workflows, wire Gate 3b `size-ratchet-gate` and Gate 3c `ci-pr` + `t1-evidence` + one-time checks. All edits land on the feature branch (D-003).

## Rules for every edit
- No retired form may remain in guard scope, even in prose (no allow marker): `cargo test --workspace|--lib`, `cargo clippy --workspace`, `pytest … -m smoke` (any quoting), `PYTEST_ARGS="-m smoke"`, `cargo audit`. Reword prose ("the workspace test run", "the smoke marker set").
- `cargo test -p <crate>` inner-loop guidance stays.
- Keep `product/test/infra-002/check-cargo-test-convention.sh` passing: never leave a `cargo test … |` pipe; the ellipsis placeholder form is exempt but prefer removing the lines with the canonical copies.
- `cargo build --workspace` truncation lines are not retired; keep them.
- Verify with `just one-method-guard` and `bash product/test/infra-002/check-cargo-test-convention.sh` after each file.

## Standard replacement block ("CI commands", used wherever a "Cargo Output Truncation" block held test/clippy/audit lines)
```bash
# Build: first error + summary
cargo build --workspace 2>&1 | grep -A5 "^error" | head -20
cargo build --workspace 2>&1 | tail -3

# Gates (the only CI method; same recipes as T1). Each prints a final `T1-GATE <gate> <result>` line.
just rust-fmt        # formatting
just rust-clippy     # clippy, -D warnings, pinned 1.89.0
just rust-test       # nextest + quarantine + doctests; hardened timeout/setsid inside
just deny            # cargo-deny advisories/bans/licenses (warn-only)
just ci-pr           # whole Linux subset; prints the gate table + NOT RUN LOCALLY list
```
Inner loop stays `cargo test -p <crate>` / `cargo check -p <crate>`.

## Per-file edit list (retirement rows 1–17)

| Row | File | Edit |
|---|---|---|
| 1 | `.github/workflows/ci.yml` | `git rm` (Wave 4, after T1 green on HEAD) |
| 2 | `.github/workflows/nan-024-e2e.yml` | `git rm` (same) |
| 3 | duplicate test-count | satisfied by C2 (`node-test-count` step only in `node-audit`) |
| 4 | `.claude/protocols/uni/uni-delivery-protocol.md` Stage 3c tester prompt (~363–371) | Replace "Execute unit tests, integration smoke tests (mandatory gate), and relevant integration suites…" with: "Push the branch. Run `just ci-pr` (all Linux gates incl. `rust-test` and `infra-smoke`) and the feature suites with `just infra-suite SUITES=…` per test-plan/OVERVIEW.md. When T1 completes on HEAD, run `just t1-evidence` and cite the run ID." Output bullets: "`just ci-pr` table: every gate PASS/WARN", "`just t1-evidence` PASS on HEAD (run ID cited)", keep xfail bullet. |
| 5 | same, Gate 3c prompt (~395) | Replace "Verify integration smoke tests (pytest -m smoke) passed" with: "Run `just ci-pr` and `just t1-evidence` on HEAD; both must pass (blockers: no run, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated). One-time checks: compare the `t1-evidence` cell listing with the feature SCOPE inventory when the feature changes T1 jobs; grep `t1*.yml` and `t1-provision/action.yml` for `${{` inside `run:` (any hit = FAIL)." Also ~668–669 key rules: tester "Run `just ci-pr` + relevant `just infra-suite` …"; validator "Verify `just ci-pr` + `just t1-evidence` passed, xfail markers…". |
| 6 | same, "Cargo Output Truncation" (~591–612) | Replace block with Standard replacement block; delete the "Never rewrite as a pipeline" comments (the hardening lives inside `just rust-test`); delete the "Dependency audit" lines (→ `just deny`). Rename heading to "CI Commands and Output Truncation (CRITICAL)". |
| 7 | `.claude/protocols/uni/uni-bugfix-protocol.md` tester (~309–312) | Steps become: "1. new bug-specific tests (`cargo test -p <crate> <filter>`); 2. Push the branch; run `just ci-pr` (fmt, clippy, rust-test, infra-smoke, …); 3. relevant suites via `just infra-suite SUITES=…`; 4. wait for T1 on HEAD, then `just t1-evidence` and post the run ID." Return line: "`just ci-pr` table, `t1-evidence` run ID, …". Validator (~349–363): replace "Do NOT re-execute cargo/clippy/pytest suites yourself" paragraph per Open Question 3 (default: validator runs `just ci-pr` + `just t1-evidence` per FR-58/D-019; it still must not run ad-hoc suites); bullets "No new clippy warnings"/"Integration smoke tests passed" → "`just ci-pr` passed (table posted)", "`just t1-evidence` PASS on HEAD". Cargo block (~539–557) → Standard replacement block; delete the pipeline-warning paragraph. Precondition line: "Gate needs `gh` auth; branch must be pushed and T1 complete before validation." |
| 8 | `.claude/agents/uni/uni-validator.md` | ~109: replace subjective 500-line FAIL with "Gate 3b size rule: run `just size-ratchet-gate`. Exit 1 (a created or grown `.rs` file over its limit without an issue-linked `approved_raises` entry) = FAIL; exit 2 = blocker. Preconditions: network + git auth to `origin` (the recipe runs `git fetch origin main`)." ~117 `cargo audit` → "`just deny` reported (warn-only; review any WARN)". Bugfix set ~172–174 → "All tests pass and clippy clean: `just ci-pr` table" / "`just t1-evidence` PASS on HEAD (needs `gh` auth)". Gate 3c section: add `just ci-pr`, `just t1-evidence`, one-time inventory comparison (when T1 jobs change), `${{` grep, release-shared byte-identity diff. ~271–290 block → Standard replacement block (Gate 3b compile lines kept). |
| 9 | `.claude/agents/uni/uni-tester.md` | ~114 step 1 → "Run `just rust-test` (hardened timeout inside)"; keep step 2 link smoke; ~116 step 3 → "Run `just infra-smoke` (MANDATORY; needs `UNIMATRIX_BINARY` = the `just build-release` output; `just ci-pr` sets it)"; add "After push, `just t1-evidence` on HEAD". ~230–240 Running block → `just build-release`, `export UNIMATRIX_BINARY=$PWD/target/release/unimatrix`, `just infra-smoke`, `just infra-suite SUITES=security`; keep single-test examples without `-m smoke` (e.g. `python -m pytest suites/test_security.py -v --timeout=60` is allowed — no smoke marker). ~266–276 → Standard replacement block. ~333–334 checklist → "`just ci-pr` table captured", "`just infra-smoke` PASS", "`just t1-evidence` run ID cited". |
| 10 | `.claude/agents/uni/uni-scrum-master.md` (~190–203) | Standard replacement block; delete pipeline-warning paragraph. |
| 11 | `.claude/agents/uni/uni-rust-dev.md` | 104–105 → "`just rust-fmt` / `just rust-clippy` before completing (inner loop: `cargo fmt`, `cargo clippy -p <crate>`)"; 158 → "`just rust-test` passes (no new failures); inner loop `cargo test -p <crate>`". |
| 12 | `.claude/rules/rust-workspace.md` | 15–31 block → Standard replacement block + keep link-smoke lines; 36 "`cargo test --workspace` OOM-killed `ld`" → "The workspace test build OOM-killed `ld`"; 48–62 "Hardened cargo test convention" section → retitle "Hardened workspace test run" and state: "`just rust-test` (`scripts/ci/rust-test.sh`) is the single source of the hardened invocation (own session via `setsid -w`, hard `timeout`, file not pipe, rc captured). Never run the workspace test suite as a bare pipe or in the background." Keep the "why each piece exists" bullets reworded without the literal command; 127–128 → "`just rust-fmt` / `just rust-clippy` before commit"; 138 → "`just deny` must report no new advisories before merge (warn-only in T1; review WARNs)". Add one line under quarantine: "Quarantine flaky tests via `scripts/ci/quarantine.json` (schema in `scripts/ci/quarantine.js` header; issue link mandatory)." |
| 13 | `.claude/skills/uni-release/SKILL.md` 136–139, 291 | `just rust-test-build` (compiles and links all test targets, no run); table row "`just rust-test-build` fails". Keep the explanatory sentence, reworded. |
| 14 | `product/test/infra-001/USAGE-PROTOCOL.md` | see C13 |
| 15 | `product/test/infra-001/Dockerfile` | see C13 |
| 16 | `packages/unimatrix/test/run-hook-client.js` comments | see C13 |
| 17 | `CLAUDE.md` | Add under "Behavioral Rules": `- **CI runs only through \`just\`** — \`just ci-pr\` locally; T1 runs the same recipes. Gate 3c cites the T1 run via \`just t1-evidence\`.` |

## Guard-scope hits NOT in the 17-row list (found by grep on HEAD; must be fixed or the guard fails)
| File:line | Text | Edit |
|---|---|---|
| `.claude/skills/uni-retro/SKILL.md:205` | "confirm `cargo audit` passes" | "confirm `just deny` reports no advisory findings" |
| `product/test/infra-001/USAGE-PROTOCOL.md:123` | PYTEST_ARGS table example "(e.g., `-m smoke`, …)" — normalized line matches `\bpytest\b.*\s-m\s*smoke` | example becomes "(e.g., `-k test_store`, `--tb=short`)" |
(Open Question 4: confirms these sit inside row 8 / row 14 / skills scope.)

## Gate 3c procedure text (validator; delivery + bugfix)
1. Preconditions: `gh auth status` OK; branch pushed; T1 completed on HEAD.
2. `just ci-pr` → attach table.
3. `just t1-evidence` → attach output (run ID, attempt, every cell).
4. One-time checks (this feature; future features only when T1 jobs change): cell listing vs SCOPE inventory rows 1–10; `${{`-in-`run:` grep; `git diff --exit-code origin/main -- .github/workflows/release.yml <release-shared files>`.
5. Any blocker → FAIL with named reason.

## Issue links
Testing report links GH #1070 (D-022/D-033). PR body: `Closes #979`. Update #970/#693 per brief (synthesizer already commented; delivery verifies).

## Key test scenarios
- `just one-method-guard` PASS on HEAD; re-inserting any retired form (even in prose) → exit 1.
- `bash product/test/infra-002/check-cargo-test-convention.sh` still exit 0.
- `grep -n "just ci-pr" .claude/protocols/uni/uni-bugfix-protocol.md .claude/agents/uni/uni-validator.md .claude/protocols/uni/uni-delivery-protocol.md` non-empty; `just size-ratchet-gate` in validator Gate 3b.
- `.github/workflows/` contains no `ci.yml` / `nan-024-e2e.yml`.
