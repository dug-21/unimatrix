# nan-025-agent-4-c2-workflows report (C2)

## Files
- .github/workflows/t1.yml
- .github/workflows/t1-pr.yml
- .github/workflows/t1-jobs.yml
- .github/actions/t1-provision/action.yml
- scripts/ci/t1-registry.json

Not touched: justfile (C1), ci.yml / nan-024-e2e.yml (Wave 4 delete).

## Pins (resolved via gh api, tag -> commit, all >= 14 days old at 2026-12-01)
| Action | Tag | SHA |
|---|---|---|
| actions/checkout | v4.4.0 | 11d5960a326750d5838078e36cf38b85af677262 |
| actions/cache | v4.3.0 | 0057852bfaa89a56745cba8c7296529d2fc39830 |
| actions/upload-artifact | v4.6.2 | ea165f8d65b6e75b540449e92b4886f43607fa02 |
| actions/download-artifact | v4.3.0 | d3f86a106a0bac45b974a628896c90dbdf5c8093 |
| actions/setup-node | v4.4.0 | 49933ea5288caeca8642d1e84afbd3f7d6820020 |
| actions/setup-python | v5.6.0 | a26af69be951a213d495a4c3e4e4022e16d87065 (same as release.yml) |
| taiki-e/install-action | v2.90.5 | ab49d3c64680143e184118bed66a46419fc15519 |
| Swatinem/rust-cache | v2.9.3 | d1527c8f67ef9af357290475d4af4b0fab8f12e0 |

Majors kept at the pseudocode's v4/v5; all actions/* pinned too (pseudocode showed tags).

## Validation
- actionlint v1.7.7 on the three workflows: 0 findings.
- Python static check (WF-2..WF-8): no `${{` in any run body; every run is `just <brief recipe>` or the two `>> "$GITHUB_ENV"` echo lines in the composite (per pseudocode); composite runs all `shell: bash`; composite ifs all `inputs.x == 'true'`; all third-party uses 40-hex; checkout step 1 in every job; `contents: read` on all three workflows; no `pull_request_target`/`secrets.`/`self-hosted` (a comment in t1-pr.yml tripped the grep — reworded); fail-fast false on all matrices; continue-on-error only on latency; T1_NEEDS via step env.
- Registry ids == job ids; t1-verdict needs == registry gating+warn minus t1-verdict. Cells: hook-client 12, package 8, wiring-e2e 6, latency 3.
- GH-RUN / CANARY items (WF-10..13) need real runs after C1 lands recipes.

## Issues / notes
- Workflows depend on C1 recipes (tools-check, ci-env, toolchain, ort-install, py-deps, model-ensure, e2e-cert, negative-proof-scope writing `run=` to GITHUB_OUTPUT, etc.).
- `latency` uses `matrix.node: ['22']` so its name renders `latency (os=…, node=22)` with the shared matrix-name pattern.
- Upload artifact names chosen: t1-rust-test-junit, t1-infra-smoke, t1-gates, latency-<os>.
- No commit (per spawn instruction).

## Knowledge Stewardship
- Queried: context_briefing (ADR-003 #6022, #5998 one-run-per-SHA pattern), context_search patterns/decisions; context_get #6013 (ADR-004).
- Stored: nothing novel to store -- the only gotcha (prose tripping the forbidden-token grep) is already captured in D-024.
