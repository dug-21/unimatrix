# C12 Gate 3c + retirement edits — Test Plan

ADR-014 #6018, D-003, D-019, D-022, D-023, D-033. Risks: R-05, R-11, R-19, R-27. ACs: AC-18, AC-20, AC-23, AC-24.

## REPO (each retirement row maps to a diff hunk)
| Row | File | Assert |
|---|---|---|
| 1-3 | workflows | `ci.yml`, `nan-024-e2e.yml` deleted; `node-test-count` once in registry |
| 4-6 | `uni-delivery-protocol.md` | Stage 3c: `just ci-pr`, `just infra-suite`, `just t1-evidence`; Gate 3c verifies `ci-pr` table + `t1-evidence` citation on HEAD; truncation section points to `just rust-test`/`rust-clippy`/`deny` |
| 7 | `uni-bugfix-protocol.md` | `just ci-pr` + push, wait for T1, `just t1-evidence` before Gate 3c (R-19 s2) |
| 8 | `uni-validator.md` | Gate 3b `git fetch origin main` + `just size-ratchet-gate`; subjective 500-line rule removed; Gate 3c `ci-pr`, `t1-evidence`, cell comparison vs SCOPE rows 1-10, `${{` grep, release byte-identity; network + git auth + `gh` auth preconditions; absence = blocker, not skip |
| 9 | `uni-tester.md` | `just rust-test`, `just infra-smoke`, `just infra-suite` |
| 10 | `uni-scrum-master.md` | `just rust-test`, `just rust-clippy` |
| 11 | `uni-rust-dev.md` | `just rust-fmt/clippy/test`; per-crate `cargo test -p` kept |
| 12 | `.claude/rules/rust-workspace.md` | points to recipes; prose reworded |
| 13 | `uni-release/SKILL.md` | `just rust-test-build` |
| 14 | USAGE-PROTOCOL | see dockerfile-usage-protocol.md |
| 16 | `run-hook-client.js` | comments cite `t1-jobs.yml` |
| 17 | `CLAUDE.md` | single-method line |

GH #1070 linked in RISK-COVERAGE-REPORT (D-033). `one-method-guard` exit 0 on HEAD (see gate-contract GC-1/GC-2).

## LOCAL / GATE3C (bootstrap, R-19 s1)
| ID | Assert |
|---|---|
| G3-1 | this feature's Gate 3c follows edited text verbatim: `just ci-pr` table + `just t1-evidence` (run ID, `headSha`=HEAD, verdict success, every registry cell present, every gating cell success incl. macOS/Windows) |
| G3-2 (AC-20) | `t1-evidence` on an unpushed local commit exits non-zero ("no run on HEAD") |
| G3-3 (R-05 s3) | after "re-run failed jobs", latest attempt accepted, counted once (if it occurs naturally; else SELFTEST E-3) |
| G3-4 | `gh auth logout` simulated (`GH_TOKEN=invalid`) -> `t1-evidence` non-zero, blocker |
| G3-5 (R-27, AC-02/03) | cell comparison table vs SCOPE rows 1-10 in gate report |
| G3-6 (AC-19) | `git diff --exit-code origin/main --` each byte-identical path in brief "Must stay byte-identical" |
| G3-7 (AC-21) | `${{` grep in `run:` bodies = 0 |
| G3-8 | `git fetch origin main` succeeds in validator env before Gate 3b (precondition check) |

## Edge
- `ci-pr` Linux-only result must never be read as covering macOS/Windows: gate text requires `t1-evidence` for those cells.
