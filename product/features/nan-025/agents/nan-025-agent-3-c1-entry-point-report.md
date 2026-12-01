# nan-025-agent-3-c1-entry-point — C1 Entry-point layer

## Files
- justfile (new, 202 lines)
- scripts/ci/ci-pr.sh, tools-check.js, ci-env.sh, e2e-cert.sh, ort-install.sh (new)

## Validation (just 1.59.0 installed locally)
- `just --list`: parses; all recipes from pseudocode present (EP-1).
- `just --evaluate`: RUSTUP_TOOLCHAIN=1.89.0, INFRA_SMOKE_MARK=smoke (EP-11).
- tools-check: just matches; nextest/deny absent locally -> `T1-GATE tools-check ERROR version-drift cargo-nextest,cargo-deny`, exit 2 (EP-3).
- ci-env with GITHUB_ENV tmpfile: writes RUSTUP_TOOLCHAIN=1.89.0, UNIMATRIX_MODEL_CACHE, CARGO_INCREMENTAL=0; exit 0. Unset GITHUB_ENV -> exit 2 (EP-4).
- e2e-cert: generates cert.pem/key.pem, last line = dir.
- ci-pr aggregation with a fake `just` on PATH: rust-fmt FAIL continues, overall exit 1 (EP-6); build-release failure -> UNIMATRIX_BINARY unset -> infra-smoke ERROR, overall exit 2 (EP-7); deny expands to 3 rows; negative-proof run=false -> PASS no-op; DIRTY TREE flagged (EP-10).
- EP-12: no `|| true` / skip patterns in justfile. No TODO.
- Full `just ci-pr` (EP-5/8/9) not run: depends on Wave 2-3 scripts.

## Deviations
- Pseudocode had both `INFRA_SMOKE_MARK := ...` and bare `export INFRA_SMOKE_MARK`; just 1.59.0 rejects bare export. Collapsed to `export INFRA_SMOKE_MARK := env_var_or_default("INFRA_SMOKE_MARK", "smoke")`.
- ci-pr.sh row name: non-deny gates keep their own name even when the last marker came from the `binary-verify` dependency (marker result/detail still used).
- npm cwd: `npm --prefix packages/unimatrix run` runs with cwd = package (matches today). check-zero-deps/check-hook-client-size/check-test-count resolve via `__dirname`, so direct `node packages/unimatrix/test/check-*.js` from repo root is kept.
- ci-env/e2e-cert also guard missing RUSTUP_TOOLCHAIN/openssl with exit 2.

## Knowledge Stewardship
- Queried: context_briefing (ADR-001 #5982, #5973 JS CI model, #5128 linux-only local gates); context_search pattern justfile (no relevant hits).
- Stored: nothing novel to store -- the one trap (just rejects bare `export NAME`) is a just syntax fact visible from the parser error.
