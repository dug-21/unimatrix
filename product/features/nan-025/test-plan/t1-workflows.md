# C2 T1 workflows + `t1-provision` — Test Plan

ADR-003 #6022, ADR-004 #6013. Risks: R-04, R-06, R-07, R-09, R-18, R-24, R-26, R-27. ACs: AC-01, AC-02, AC-03, AC-04, AC-21, AC-24. UOs: UO-01(iii), UO-04 (post-merge), UO-13.

## REPO / GATE3C (static, one-time)

| ID | Assert |
|---|---|
| WF-1 | `ci.yml`, `nan-024-e2e.yml` absent (AC-04); no other workflow runs a T1 recipe |
| WF-2 | every step in `t1-jobs.yml` is checkout, `./.github/actions/t1-provision`, upload/download/cache, or `run: just <recipe>`; checkout is step 1 of every job |
| WF-3 | grep `t1*.yml` + `t1-provision/action.yml`: `pull_request_target`, `secrets.`, `self-hosted` = 0 hits; `${{` inside any `run:` body = 0 hits (R-24); `permissions: contents: read` in all three workflows (AC-21) |
| WF-4 | third-party `uses:` pinned to 40-hex SHA |
| WF-5 | composite: every `if:` compares `== 'true'`; every `run:` has `shell: bash`; `ci-env` guarded Linux-only (R-26 s1) |
| WF-6 | matrix jobs `fail-fast: false`; latency `continue-on-error: true` only on latency; no gating job has `continue-on-error` |
| WF-7 | `t1.yml` triggers: push branches `**`, `tags-ignore`/no tags, `workflow_dispatch`; `t1-pr.yml` `pull_request` with fork-only `if`; concurrency cancel-in-progress in callers |
| WF-8 | `T1_NEEDS` passed via step `env:` |
| WF-9 | AC-24: brief + #1064 handoff text names only `t1 / t1-verdict`, "require branches up to date", skipped `t1` not required |

## GH-RUN

| ID | Assert |
|---|---|
| WF-10 (R-18 s1, AC-01) | branch push, no PR: exactly one `t1.yml` run on HEAD incl. macOS/Windows cells. After PR opens: one gate-bearing run + `t1-pr.yml` `t1` job skipped (UO-13 pre-merge) |
| WF-11 (R-18 s3) | two quick pushes: first run cancelled; `t1-evidence` cites the second |
| WF-12 (R-26 s2) | Linux job logs show `tools-check` with `RUSTUP_TOOLCHAIN=1.89.0` and model-cache path; Windows/macOS Node cells run no `ci-env`/rustup step |
| WF-13 (AC-02/03, R-07, R-27) | GATE3C: `t1-evidence` cell listing vs SCOPE rows 1-10: hook-client 12, package 8 (no Windows), wiring-e2e 6, latency 3 report-only, OS labels verbatim, `node-test-count` once, parity-layer2 gating; every Rust job Linux label. Table in gate report; any diff FAIL |

## SELFTEST (R-26 s3)
For each consumer recipe (`infra-smoke`, `init-temp-home`, `contract`, `node-wiring-local`, `rust-test` model dep): prerequisite missing (binary / model dir / ORT lib) -> exit 2 + `T1-GATE <gate> ERROR`, never 0. Execute via child process with env scrubbed.

## CANARY
- #3 failing hook-client assert: all 12 `node-hook-client (os=..., node=...)` cells conclusion `failure`; cite macOS and Windows conclusions explicitly (discharges R-06, R-07 s3 fail-fast).
- #14 non-`v*` tag push: `gh run list --workflow t1.yml` shows no run for tag SHA/ref; delete tag.
- R-26 s4 (optional, folded into #11 evidence pattern): dropping `model` input from `infra-smoke` provisioning -> ERROR. Run only if a branch slot remains (16 cap); else cite canary 11 + SELFTEST.

## Post-merge (retro)
UO-04 dispatch, UO-13 fork run.
