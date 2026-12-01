# C3 Toolchain pin, `toolchain-guard`, lint remediation — Test Plan

ADR-002 #5983. Risks: R-17, R-25, R-10 (pin in cache key). ACs: AC-06, AC-19.

| ID | Class | Action | Assert |
|---|---|---|---|
| TP-1 | LOCAL | default rustup toolchain 1.97.1; `just rust-fmt`, `just rust-clippy` | both PASS; output contains `rustc 1.89.0` |
| TP-2 | LOCAL | `just toolchain-guard` on HEAD | exit 0; checks pin == MSRV (`rust-version`) == release.yml toolchain == Dockerfile `rust:` tags, compared at major.minor (FR-18, ARCH SR-01; `rust-version = "1.89"`) |
| TP-3 | LOCAL | create temp root `rust-toolchain.toml` | `toolchain-guard` non-zero; remove file |
| TP-4 | LOCAL | mutate `rust_pin` to 1.90.0 | `toolchain-guard` non-zero; revert |
| TP-5 | REPO | no `rust-toolchain` / `rust-toolchain.toml` at root; `git diff --exit-code origin/main -- .github/workflows/release.yml` exit 0 |
| TP-6 | REPO (R-25) | `git diff origin/main -- crates/unimatrix-server/src/mcp/cap_ceiling.rs` | attribute-only hunk; other clippy sites under `#[cfg(test)]`/tests; fmt hunks only in `store/cycle_review_index.rs`, `store/graph_queries_ranked_tests.rs` |
| TP-7 | REPO (R-25) | `git log` | W0 baseline commit after remediation commit |
| TP-8 | GH-RUN (R-17 s3) | `rust-fmt`, `rust-clippy`, `build` logs | `1.89.0`; `toolchain-guard` job green |
| TP-9 | CANARY #1 | fmt violation | `t1 / rust-fmt` failure, `t1-verdict` failure listing `rust-fmt` |
| TP-10 | CANARY #2 | clippy violation (`-D warnings`) | `t1 / rust-clippy` failure, verdict failure |

Edge: rustup without 1.89.0 installed locally -> `just toolchain` installs it; `tools-check` reports, never falls back to stable silently.
