# nan-025-agent-1-architect report

- ARCHITECTURE: product/features/nan-025/architecture/ARCHITECTURE.md
- ADR index: product/features/nan-025/architecture/ADR-INDEX.md
- ADRs (Unimatrix): ADR-001 #5982, ADR-002 #5983, ADR-003 #6022, ADR-004 #6013, ADR-005 #5986, ADR-006 #6005, ADR-007 #6023, ADR-008 #5989, ADR-009 #5990, ADR-010 #6015, ADR-011 #6021, ADR-012 #6020, ADR-013 #5994, ADR-014 #6018
- Cross-feature correction: vnc-026 ADR-001 #4751 → #5996 (drift check is local; CI replays goldens only)

## Measurements (no code edited)
- clippy `--workspace --all-targets --all-features -D warnings`: 1.89.0 = 4 findings / 4 files (3 test-only, 1 prod false positive in `cap_ceiling.rs`); 1.97.1 = 0.
- `cargo fmt --check`: 3 hunks / 2 files at both toolchains.

## Key decisions
- Pin 1.89.0 (= MSRV = release) via exported `RUSTUP_TOOLCHAIN`; no rust-toolchain file; `toolchain-guard` check.
- `t1.yml` (push, branches only, + dispatch) and `t1-pr.yml` (fork PRs only) both call `t1-jobs.yml` as job `t1`. This gives one run per SHA.
- `ci.yml` and `nan-024-e2e.yml` are deleted. All cells and gating are preserved.
- Build-once artifact plus `build-info.json`; consumers verify the SHA.
- nextest quarantine from `quarantine.json`; model cache keyed by `model.lock`.
- The release `read_back_project_hash` is reused unmodified. No release-shared edits.
- Negative proof uses merge-base pathspec scope (fail-safe) and is marker-asserted.
- W0 ratchet is warn-only and classifies by path plus `cfg(test)` declarations. R4 is excluded.
- Gate 3c runs `just ci-pr` plus `just t1-evidence`. 16 retired paths are listed, enforced by `one-method-guard`.
- No D-012 cut is needed. An escalation-only list is in ARCHITECTURE §7.

## Open questions
See ARCHITECTURE §13: UO-07 evidence before merge, cache budget, and T1 on main. Resolved: D-022 (retirement scope), D-026 (#5973 at retro), D-027 (canaries), D-029 (extra proof globs).

## D-024 simplification pass
Dropped: inventory floor + D-### rule; workflow line parser and lint selftest; registry provision inputs; path-set self-audit (replaced by broad globs); allow markers and --new-allows; cross-OS and Linux exit probes; standalone shim selftest; ci-env.js (now a Linux-only just recipe). Kept: t1-verdict needs-equality; nextest override validation (restored by D-032); negative-proof positive control and shim count; quarantine exact-match; t1-evidence real-run fixture; scope-evaluator fixture repo. New line estimate: about 3,150 (was about 4,100; D-032 restore adds about 30).

Unimatrix entries consulted: #5915, #5973, #5180, #5912, #4751, #5372, #3586 (briefing + search); nan-024 ADR lookup (#5900, #5924, #5945, #5947, #5948, #5956).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #5915 (Gate 3c HEAD evidence), #5973 (JS CI model, now stale after T1), #5180 (distinct exit codes), #5912 (CI traps); context_search found #4751 contradicting SCOPE (corrected)
- Stored: 14 ADRs #5982–#5995 via /uni-store-adr (later corrected for spec C-1 and RTS R-01..R-12: ADR-004→#6006, ADR-006→#6005, ADR-007→#6002, ADR-010→#6003, ADR-011→#5999→#6001, ADR-014→#6004); RTS round 2 (R-06/08/24/26–31): ADR-004→#6007, ADR-007→#6008, ADR-010→#6009, ADR-011→#6010, ADR-014→#6011; D-022..D-026 simplification pass: ADR-003→#6012, ADR-004→#6013, ADR-007→#6014, ADR-010→#6015, ADR-011→#6016→#6021 (D-029 wording), ADR-003→#6022 (D-031), ADR-007→#6023 (D-032), ADR-012→#6017→#6019 (R-32)→#6020 (D-028), ADR-014→#6018; correction #4751→#5996; patterns #5997 (RUSTUP_TOOLCHAIN export pin), #5998 (one-run-per-SHA trigger via reusable workflow)
