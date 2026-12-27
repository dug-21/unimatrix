# ADR Index — nan-025

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "nan-025", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 5982 | just entry-point layer is the only CI method | Repo-root justfile; every workflow step is `just <recipe>`; bash / pwsh shells; pinned tools + `tools-check`; `ci-pr` Linux subset | active |
| ADR-002 | 5983 | Toolchain pin 1.89.0 via exported RUSTUP_TOOLCHAIN | Pin = MSRV = release compiler; no rust-toolchain file; `toolchain-guard` proves parity with release.yml/Dockerfiles; measured 4 clippy findings at 1.89.0 | active |
| ADR-003 | 6346 | T1 trigger set | Push (all branches, no tags) + dispatch; pull_request for fork heads only; shared reusable workflow; required-check handoff: only `t1 / t1-verdict` + require up-to-date branches (D-025); security rule cited as D-031; `main` runs grouped by SHA; separate non-gating `t1-macos.yml`; `actions: read` for the scope job only | active (corrected from #5984 → #6012, D-025/D-031; nan-031: #6022 → #6080; nan-033: #6346) |
| ADR-004 | 6082 | ci.yml and nan-024-e2e.yml deleted; job graph; t1-provision | Both deleted; every check, cell and gating status kept; `persist-credentials: false`, CODEOWNERS for CI machinery, `t1 / t1-verdict` sole strict required check; test-count runs once; provisioning through `t1-provision` (flags incl. `nextest-deny` compared `== 'true'`; value inputs `cache-class`, `node-version` only in `with:`; `shell: bash`, Linux-only `ci-env`); recipes exit 2 on missing prerequisites; explicit matrix job names; T1 graph is Linux and Windows only, macOS arm64 runs in `t1-macos.yml` | active (corrected from #5985 → #6006 → #6007 → #6013 → #6024, D-024, Gate 3a F-1; retro: D-038/D-042/D-050; nan-031: #6043 → #6064 → #6082) |
| ADR-005 | 5986 | Build-once artifact with build-info.json | One ubuntu-22.04 release build; consumers require `UNIMATRIX_BINARY` and verify SHA/version via `binary-verify` | active |
| ADR-006 | 6005 | Rust build caching keyed on pin | rust-cache per class with `key: RUSTUP_TOOLCHAIN` (exported before the cache step), saved on all refs, `main` seeds | active (corrected from #5987, R-10) |
| ADR-007 | 6044 | Unit-test quarantine (nextest ci profile) | nextest filterset from `quarantine.json`, exact-match + issue-linked; admission needs issue + main baseline/triage + human decision; every override filter must match ≥ 1 test (exit 2, D-032); `# shared:` convention; slow-timeout; Wave 1 delta triage | active (corrected from #5988 → #6002 → #6008 → #6014 → #6023, D-024/D-032; retro: D-048/D-049) |
| ADR-008 | 6045 | Model cache keyed by model.lock | Cache key = hash of committed sha256 lock; verify after restore; bounded retry on miss; consumers verify-only, exit 2 on missing locked model | active (corrected from #5989; retro: canary 11 fix f9df2cee) |
| ADR-009 | 6046 | init-temp-home + release read-back reuse | Real init legs L (built binary) and C (`init --bundle`) in one temp HOME; `read_back_project_hash` sourced unmodified; temp HOME under TMPDIR (never RUNNER_TEMP); narrowed real-HOME isolation check | active (corrected from #5990; retro: D-045, 2db3de9b) |
| ADR-010 | 6344 | Gate result contract, registry-driven verdict | Exit 0/1/2 + `T1-GATE` marker; registry {id, mode, cells}; `t1-verdict` needs-equality (exit 2) is the only workflow↔registry check; no parser, floor or exit probe; AC-02 proven once at Gate 3c; `contract` slot; exit 3 + SCOPE-SKIP marker, closed verdict table, manifest and registry v2; green row and marker CARRIED for a shortened run | active (corrected from #5991 → #6003 → #6009, D-024; nan-031: #6015 → #6078; nan-033: #6344) |
| ADR-011 | 6081 | Negative proof | Fail-safe merge-base scope over broad globs (no self-audit); same-job positive control per case (real-code regression in a control = proof ERROR); staged counting shim validated by every proof run; fault-specific assertions; extra globs accepted (D-029); base logic shared with `t1-scope` | active (corrected from #5992 → #5999 → #6001 → #6010 → #6016 → #6021, D-024/D-029; retro: D-046, canary 16, TMPDIR work dir; nan-031: #6047 → #6081) |
| ADR-012 | 6020 | W0 size ratchet | Node script + baseline; R2/R3/R5 + R1 warn; R4 excluded; CI warn-only; Gate 3b `size-ratchet-gate`: `-M` rename = same file, any other created/grown over-limit file (split products included) FAILs without issue-linked `approved_raises`; fresh merge-base (D-023, D-028, R-32) | active (corrected from #5993 → #6017 → #6019, D-023/R-32/D-028) |
| ADR-013 | 5994 | cargo-deny | Three checks, per-check warn/deny var, JSON classification; tool errors red | active |
| ADR-014 | 6347 | Gate 3c contract + retirement | `just ci-pr` + `just t1-evidence` (headSha filtered in code, paginated jobs API); one-time inventory comparison and `${{` grep at Gate 3c; Gate 3b size gate; strict `one-method-guard` (no allow marker), uni-only scope + CLAUDE.md line (D-022); a pass or skip needs an agreeing `t1-gates.json`; a scope-skip returns exit 3 and is never a pass; prints whether the change touches CI machinery; a shortened run cites its checked source run | active (corrected from #5995 → #6004 → #6011 → #6018, D-022/D-023/D-024; retro: t1-evidence gh fixes a5ffb588, D-048/D-049; nan-031: #6048 → #6079 → #6095 → #6103 → #6113; nan-032: #6228; nan-033: #6347) |

## Cross-feature corrections made in this pass

| Entry | Action | Reason |
|-------|--------|--------|
| #4751 → #5996 (vnc-026 ADR-001) | corrected | Said the parity corpus is drift-checked in CI; drift stays local (`just parity-drift`), CI replays goldens only |

## Post-delivery corrections (retro, human-approved)

| ADR | Old ID | New ID | Reason |
|-----|--------|--------|--------|
| ADR-004 | 6024 | 6043 | persist-credentials false, CODEOWNERS (D-038/D-042); required check (D-050) |
| ADR-007 | 6023 | 6044 | quarantine admission via main baseline + human decision (D-048/D-049) |
| ADR-008 | 5989 | 6045 | consumers verify-only, exit 2 on missing model (canary 11, f9df2cee) |
| ADR-009 | 5990 | 6046 | TMPDIR temp base; narrowed real-HOME check (D-045) |
| ADR-011 | 6021 | 6047 | control-code regression = ERROR (D-046); new-branch scope (canary 16); TMPDIR work dir |
| ADR-014 | 6018 | 6048 | t1-evidence gh mechanics as shipped; register-backed flake classification (D-048/D-049) |

## Corrections from later work

| ADR | Old ID | New ID | Reason |
|-----|--------|--------|--------|
| ADR-004 | 6043 | 6064 | bugfix-1092: macOS cells to `macos-26-intel`. Never merged |
| ADR-004 | 6064 | 6082 | nan-031 D-004/D-008/D-015/D-016: arm64, outside the T1 graph |
| ADR-003 | 6022 | 6080 | nan-031 AC-08, AC-15 |
| ADR-010 | 6015 | 6078 | nan-031 D-024 |
| ADR-011 | 6047 | 6081 | nan-031 ADR-002: shared base logic |
| ADR-014 | 6048 (then 6079, 6095, 6103) | 6113 | nan-031 D-024, D-015, D-033, D-041, D-047, D-049 |
| ADR-003 | 6080 (then 6287, 6311) | 6346 | nan-033 D-013, D-024 |
| ADR-010 | 6078 (then 6285) | 6344 | nan-033 D-014 |
| ADR-014 | 6113 (then 6214, 6228, 6288) | 6347 | nan-032 D-028; nan-033 D-014, D-018, D-039 |
