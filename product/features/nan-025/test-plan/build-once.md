# C4 Build-once + binary identity — Test Plan

ADR-005 #5986, ADR-006 #6005. Risks: R-10, R-22, R-23, R-04 (build failure). ACs: AC-05, AC-16 (timings), AC-19.

## LOCAL
| ID | Action | Assert |
|---|---|---|
| BO-1 | `just build-release` | `target/release/build-info.json` keys `{sha,dirty,version,toolchain:"1.89.0",profile:"release",rustflags,built_at}`; sha = `git rev-parse HEAD` |
| BO-2 | `just binary-verify` `UNIMATRIX_BINARY` unset | exit 2, message names variable |
| BO-3 | `UNIMATRIX_BINARY` points to missing file | exit 2 |
| BO-4 | binary without exec bit | `chmod +x` applied, PASS |
| BO-5 | `build-info.json` sha edited to other SHA | exit 2, message expected vs found |
| BO-6 | dirty tree | PASS locally with warning; `dirty:true` |
| BO-7 | binary `version` mismatch (edit build-info only does not suffice — use binary from older tag if available, else stub script printing wrong version + matching build-info) | exit 2 |
| BO-8 (R-22) | `UNIMATRIX_BINARY=/nonexistent npm test` in `packages/unimatrix` (real-server.js consumer) | hard fail with message; unset -> old fallbacks resolve |

## GH-RUN
| ID | Assert |
|---|---|
| BO-9 (AC-05) | exactly one job log contains `cargo build --release`; each consumer (infra-smoke, init-temp-home, negative-proof, contract, node-wiring-local, parity-layer2, latency) logs artifact download + `binary-verify` PASS with sha = HEAD |
| BO-10 (R-10 s1) | Wave 1: cold and warm wall time of `build`, `rust-test`, `rust-clippy`, total T1 with run IDs |
| BO-11 (R-10 s2) | empty-commit push: rust-cache hit for `t1-release`, `t1-dev`, `t1-clippy`; warm total <= 15 min or FR-32 applied |
| BO-12 (R-10 s3) | REPO: rust-cache `key:` uses `env.RUSTUP_TOOLCHAIN`, exported by `ci-env` before cache step |

## CANARY #8
Break `build` (e.g. compile error). Assert: `t1 / build` failure; all consumers `skipped`; `t1-verdict` failure naming `build` and each skipped consumer.

Edge: fork PR — `build-info.sha` = merge SHA = checkout HEAD; `binary-verify` passes (post-merge evidence).
