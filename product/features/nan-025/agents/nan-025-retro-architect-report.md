# nan-025-retro-architect report (retrospective)

## 0. Stewardship review (entries stored this cycle)
- Kept as-is: #5997 (toolchain pin pattern), #6025 (cargo-deny traps), #6027 (Rust mod-graph classifier), ADRs #5982..#6024, #6028 (auto retro findings).
- Corrected: #5998 → #6037 (merge skew closed by strict required `t1 / t1-verdict`, D-025/D-050; live ADR-003 ID); #6000 → #6032 (canary 11 self-healing gate, canary 15 control runs real code; dropped provisioning-superset selftest per D-024); #6026 → #6033 (gh run view 30-job cap, no `--commit`, real-run fixtures).

## 1. Patterns
- New #6039: canary-branch real-run proof (one break per branch, expectations pre-written, merge-base trap, cleanup).
- Build-once + binary-verify and issue-linked nextest quarantine: not stored separately; ADR-005 #5986 and ADR-007 #6023 already hold them.

## 2. Procedures
- New #6038: run T1 locally and cite Gate 3c CI evidence (`just ci-pr`, push, pinned watch, `just t1-evidence`, flake → main baseline → quarantine).
- Corrected #5973 → #6029 (D-026: T1 replaces ci.yml/nan-024-e2e.yml; Rust validates in CI; no draft PR).
- Corrected #840 → #6030 (native `just infra-smoke` / `just infra-suite "<list>"` is the gate; docker is a portability check).
- Corrected #5921 → #6036 (clippy gate is `just rust-clippy` at 1.89.0; stable-toolchain output is not triage evidence).
- Left: #5071 (dev-iteration cargo usage, does not claim to be the gate), #4781, #5406.

## 3. ADR validation and corrections (human-approved)
Valid as shipped: ADR-001 #5982, ADR-002 #5983, ADR-003 #6022, ADR-005 #5986, ADR-006 #6005, ADR-010 #6015, ADR-012 #6020, ADR-013 #5994.
Corrected to match what shipped (ADR-INDEX.md and ARCHITECTURE.md §3.7/§3.8/§3.12 updated):
- ADR-004 #6024 → #6043: persist-credentials false, CODEOWNERS (D-038/D-042); sole strict required check (D-050).
- ADR-007 #6023 → #6044: quarantine admission = issue + main baseline/triage + human decision (D-048/D-049); 6 entries.
- ADR-008 #5989 → #6045: consumers verify-only, exit 2 on missing locked model (canary 11, f9df2cee).
- ADR-009 #5990 → #6046: temp HOME under TMPDIR, never RUNNER_TEMP (2db3de9b); narrowed real-HOME check (D-045).
- ADR-011 #6021 → #6047: control-code regression = proof ERROR (canary 15, D-046); new-branch scope run=true (canary 16); TMPDIR work dir.
- ADR-014 #6018 → #6048: t1-evidence filters headSha in code, paginated REST jobs API, attempt via gh api (a5ffb588); register-backed flake classification (D-048/D-049).

## 4. Lessons
- New #6040: flake classification at a gate needs an issue, an N≥5 main baseline and a check that the test is in the gate selection (H8).
- New #6041: CI watchers pin the run by workflow file + headSha == HEAD.
- New #6042: AC evidence redefinitions, narrowed checks and finding deferrals need register entries and authority routing.
- Corrected #5918 → #6034 → #6035: SM stall pattern. Never end a turn on a bare wait; wait on a durable artifact through a visible background task.
- Corrected #5915 → #6031: the draft-PR remedy was replaced by a T1 push run + `just t1-evidence`.

## 5. Edges
- #6040 Supports #6044 (ADR-007; edge carried from #6023 by the correction): a future agent quarantining under ADR-007 must apply the main-baseline rule first.
- No others met the bar.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-025 ADRs #6018, #6015; related nan-021/022 decisions; context_search/lookup over nan-025 entries, CI/gate/flake/watcher/stall lessons.
- Stored: #6038 procedure, #6039 pattern, #6040/#6041/#6042 lessons; corrections #6029, #6030, #6031, #6032, #6033, #6035, #6036, #6037; ADR corrections #6043, #6044, #6045, #6046, #6047, #6048.

Unimatrix entries consulted: #6018, #6015, #6021, #6023, #6024, #5989, #5990, #6028, #5973, #840, #5071, #5915, #5918, #5102, #6000, #5998, #6025, #6026, #6027, #5921, #3257, #5406, #4781
