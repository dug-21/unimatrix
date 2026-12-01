# nan-025-agent-5-c3-toolchain — C3 report

## Files
- created `scripts/ci/toolchain-guard.sh` (62 lines, executable)
- `crates/unimatrix-server/src/mcp/cap_ceiling.rs` — `#[allow(clippy::question_mark)]` + comment on `ceiling_from` (only production edit, +1 line)
- `crates/unimatrix-server/src/mcp/response/briefing.rs:202`, `crates/unimatrix-server/src/server.rs:1529` — test `const_is_empty`: `!CONST.is_empty()` -> `!CONST.trim().is_empty()` (same line count; assertion slightly stronger)
- `crates/unimatrix-embed/src/onnx.rs:475` — test `needless_range_loop`: `for (j, v) in individual[..384].iter().enumerate()` (slice keeps the old >=384 length panic)
- `crates/unimatrix-store/src/cycle_review_index.rs`, `crates/unimatrix-store/src/graph_queries_ranked_tests.rs` — `cargo fmt --all` at 1.89.0

## Verification
- `RUSTUP_TOOLCHAIN=1.89.0 cargo clippy --workspace --all-targets --all-features -- -D warnings`: 0 findings
- `RUSTUP_TOOLCHAIN=1.89.0 cargo fmt --all -- --check`: rc 0
- `cargo test -p unimatrix-server --lib` (briefing/server/cap_ceiling filters): 202 passed, 0 failed
- toolchain-guard: `1.89.0` exit 0; `1.90.0` exit 1 `parity`; no arg exit 2; root `rust-toolchain.toml` (untracked) exit 1 `override-file`; `ARG RUST_VERSION` removed exit 2 `parse`

## Timings (this devcontainer)
| recipe | cold | warm |
|---|---|---|
| rust-clippy (workspace, all-targets, all-features) | 77 s to first failing crate (full cold not isolated; incremental rebuilds across fixes) | 1 s |
| rust-fmt (`--check`) | 3 s | 2 s |

## Issues
- The 1.89.0 toolchain was installed without clippy and rustfmt components; installed them via `rustup component add`. `just toolchain` must include `--component rustfmt,clippy` (as the pseudocode says).
- The two fmt files grow (+8/+4 lines) because of rustfmt. This conflicts with the "keep or shrink line counts" constraint, which cannot hold for fmt hunks. Neither file is near 500 lines.
- Deviation: the override-file check also scans untracked, non-ignored files (`ls-files --cached --others --exclude-standard`), so TP-3 fails without `git add`. Stricter than the pseudocode.
- No commit, per the spawn instructions.

## Knowledge Stewardship
- Queried: context_briefing — #5983 (ADR-002), #5997 (RUSTUP_TOOLCHAIN export pattern), #4432 (fmt with compile errors), #5233 (clippy --fix deletes cfg(test) uses; avoided --fix).
- Stored: nothing novel to store. The missing-component trap is already covered by the `just toolchain` design in ADR-002.
