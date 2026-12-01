# nan-025 Pseudocode — Overview

Binding order on conflict: DECISIONS.md (D-001..D-034) > ADRs (#5982..#6023) > ARCHITECTURE.md > SPECIFICATION.md > this pseudocode.

## Components

| ID | File | Wave | Produces |
|----|------|------|----------|
| C1 | entry-point-layer.md | 1 | `justfile`, `scripts/ci/ci-pr.sh`, `scripts/ci/tools-check.js`, `scripts/ci/ci-env.sh`, `scripts/ci/e2e-cert.sh` |
| C2 | t1-workflows.md | 1 | `.github/workflows/{t1,t1-pr,t1-jobs}.yml`, `.github/actions/t1-provision/action.yml`, `scripts/ci/t1-registry.json` |
| C3 | toolchain-pin.md | 1 | `scripts/ci/toolchain-guard.sh`; 4 clippy + 3 fmt hunks in `crates/**` |
| C4 | build-once.md | 1 | `scripts/ci/build-release.sh`, `scripts/ci/binary-verify.sh`; `real-server.js` edit |
| C5 | rust-test-quarantine.md | 2 | `rust-test.sh`, `quarantine.js`, `quarantine.json`, `nextest.toml` |
| C6 | infra-smoke-model-cache.md | 2 | `infra-smoke.sh`, `model-ensure.sh`, `model.lock`, `requirements-infra.txt` |
| C7 | init-temp-home.md | 2 | `init-temp-home.js`, `init-temp-home-verify.sh` |
| C8 | negative-proof.md | 3 | `negative-proof-scope.sh`, `negative-proof.sh`, `negative-proof-paths.txt`, `negative-proof/mcp-corrupt-shim.py` |
| C9 | size-ratchet.md | 2 | `check-rust-file-size.js` (+ `size-ratchet/` helper modules), `rust-size-baseline.json` |
| C10 | cargo-deny.md | 2 | `deny.sh`, `deny-classify.js`, `deny.toml` |
| C11 | gate-contract.md | 2 | `gate-lib.sh`, `t1-verdict.js`, `t1-evidence.js`, `one-method-guard.js`, `test/*.test.js` (8 files) |
| C12 | gate3c-retirement.md | 4 | protocol / agent / rule / skill / CLAUDE.md edits; deletes `ci.yml`, `nan-024-e2e.yml` |
| C13 | dockerfile-usage-protocol.md | 4 | infra-001 `Dockerfile`, `USAGE-PROTOCOL.md`, `run-hook-client.js` comments |

All new scripts live under `scripts/ci/` (inside negative-proof glob `scripts/ci/**`). Files beyond the brief's list (flagged in agent report, Open Question 1): `ci-pr.sh`, `tools-check.js`, `ci-env.sh`, `e2e-cert.sh`, `ort-install.sh`, `build-release.sh`, `binary-verify.sh`, `gate-lib.sh`, `gate-lib.js`, `gate-run.sh`, `smoke-classify.js`, `deny-classify.js`, `size-ratchet/{classify,findings,git}.js`. They exist because ADR-001 forbids multi-line logic in the justfile.

## Shared contracts (defined once, used everywhere)

**Gate marker** (ADR-010): last stdout line `T1-GATE <gate> <PASS|WARN|FAIL|ERROR> [check-id] [detail]`. Exit 0 = PASS/WARN, 1 = FAIL, 2 = ERROR.

**`scripts/ci/gate-lib.sh`** (sourced by every bash gate script; C11 owns):
```
gate_pass  <gate> [detail]           -> echo "T1-GATE <gate> PASS <detail>"; exit 0
gate_warn  <gate> [check] [detail]   -> echo "T1-GATE <gate> WARN ..."; exit 0
gate_fail  <gate> [check] [detail]   -> echo "T1-GATE <gate> FAIL ..."; exit 1
gate_error <gate> [check] [detail]   -> echo "T1-GATE <gate> ERROR ..."; exit 2
need_cmd   <gate> <cmd>              -> command -v cmd || gate_error <gate> prereq "missing <cmd>"
gh_escape  <text>                    -> replace every "::" with ":​:" (R-24)
annotate   <level> <file> <msg>      -> echo "::<level> file=<file>::<gh_escape msg>"
workspace_version                    -> awk over Cargo.toml [workspace.package] version
```
Node scripts use the equivalent `scripts/ci/gate-lib.js` exports `{pass, warn, fail, error, ghEscape}` (same semantics; part of C11).

**Env contracts**: `UNIMATRIX_BINARY` (abs path, required by binary consumers), `RUSTUP_TOOLCHAIN` (exported by justfile), `UNIMATRIX_MODEL_CACHE`, `INFRA_SMOKE_MARK`, `CARGO_TEST_TIMEOUT_SECS` (default 1200), `T1_OUT` (gate output dir, default `<repo>/target/t1-out`), `NEGATIVE_PROOF_REAL_BINARY`, `NEGATIVE_PROOF_SHIM_LOG`, `T1_NEEDS` (verdict), `E2E_CERT_DIR`.

**Data files**: schemas exactly as ARCHITECTURE §6 (registry, quarantine, model.lock, baseline, build-info, t1-gates, smoke-timing, paths file).

## Data flow

```
build (C4) --artifact t1-server-linux-x64{unimatrix, build-info.json}-->
   t1-provision(binary) -> UNIMATRIX_BINARY -> binary-verify (C4)
       -> infra-smoke (C6) | init-temp-home (C7) | node-wiring-local | parity-layer2 | contract (C11) | negative-proof (C8)
every gate job --result--> needs --T1_NEEDS env--> t1-verdict (C11) --> t1-gates.json
t1-registry.json (C2 data) --> t1-verdict (needs equality), t1-evidence (cells)
ci-env (C1) --$GITHUB_ENV RUSTUP_TOOLCHAIN, UNIMATRIX_MODEL_CACHE--> rust-cache key, model cache path (C2)
negative-proof (C8) --reuses--> infra-smoke.sh (C6), init-temp-home.js + verify.sh (C7)
one-method-guard (C11) --scans--> files edited by C12/C13
```

## Sequencing

1. C11 `gate-lib.sh`/`gate-lib.js` first (every script sources it).
2. C1 justfile skeleton + C2 workflows + C3 guard/remediation + C4 (Wave 1; push early).
3. C5, C6, C7, C9 (baseline written after C3 remediation), C10, rest of C11 (Wave 2).
4. C8 (Wave 3; depends on C6 + C7 scripts and their markers).
5. C12, C13 (Wave 4); then capture `gh-run-view-jobs.json` fixture from a real run; run `one-method-guard`.

## Cross-cutting rules (apply to every component)

- No `${{ }}` inside any `run:`; data reaches steps via `env:` only.
- Missing prerequisite → exit 2, never skip.
- No TODO / placeholder; `contract` is a real no-op.
- Release-shared files byte-identical (list in IMPLEMENTATION-BRIEF).
- Printed paths/filenames pass through `gh_escape`.
