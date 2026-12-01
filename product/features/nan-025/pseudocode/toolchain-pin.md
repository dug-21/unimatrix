# C3 — Toolchain pin, `toolchain-guard`, lint remediation — ADR-002 #5983

## Purpose
Pin 1.89.0 (= MSRV = release compiler) for every `just` child via exported `RUSTUP_TOOLCHAIN`; prove the release toolchain is unchanged; fix the 4 clippy findings and 3 fmt hunks measured at 1.89.0.

## Pin (in C1 justfile)
`rust_pin := "1.89.0"`; `export RUSTUP_TOOLCHAIN := rust_pin`; `just toolchain` = `rustup toolchain install 1.89.0 --profile minimal --component rustfmt,clippy --no-self-update`. No `rust-toolchain` / `rust-toolchain.toml` file anywhere (none tracked today).

## scripts/ci/toolchain-guard.sh <pin>  (~70 lines)
```
source gate-lib.sh
pin="$1"; [ -n "$pin" ] || gate_error toolchain-guard args "pin missing"
mm = major.minor of pin                          # "1.89"
# 1. no tracked override files
over = git ls-files | grep -E '(^|/)rust-toolchain(\.toml)?$'
[ -z over ] || gate_fail toolchain-guard override-file "$(gh_escape over)"
# 2. parity sources (each extractor failure to match = ERROR, not pass)
cargo_rv  = sed -n 's/^rust-version *= *"\([0-9.]*\)".*/\1/p' Cargo.toml | head -1           -> "1.89"
rel_tc    = grep -oE 'dtolnay/rust-toolchain@[0-9]+\.[0-9]+' .github/workflows/release.yml   -> set of X (all must equal)
docker_rv = sed -n 's/^ARG RUST_VERSION=\([0-9.]*\).*/\1/p' Dockerfile
infra_rv  = grep -oE '^FROM rust:[0-9]+\.[0-9]+' product/test/infra-001/Dockerfile           -> X
for each (name, value): empty -> gate_error toolchain-guard parse "<name> not found"
   normalise to major.minor; != mm -> collect mismatch "<name>=<value>"
mismatches -> gate_fail toolchain-guard parity "pin=<mm> <list>"
print each source/value table
gate_pass toolchain-guard "pin=$pin parity=<mm> (Cargo.toml, release.yml x<n>, Dockerfile, infra-001)"
```
Reads only; never edits. Runs on ubuntu-latest without rustup install.

## Lint remediation (Wave 1, before baseline generation)
Run at the pin: `RUSTUP_TOOLCHAIN=1.89.0 cargo clippy --workspace --all-targets --all-features -- -D warnings` and `cargo fmt --all`.

| Site | Finding | Fix (allowed form) |
|---|---|---|
| `crates/unimatrix-server/src/mcp/cap_ceiling.rs:40` (`ceiling_from`, `let … else` with `#[cfg(test)] probe` in else) | `clippy::question_mark` false positive | attribute only: `#[allow(clippy::question_mark)] // the else arm carries a cfg(test) probe; `?` would drop it` on the fn. No logic change. Only production edit. |
| 3 test-only sites (2× `const_is_empty`, 1× `needless_range_loop`) — locate from the 1.89.0 clippy output | test code | rewrite test expression (e.g. `assert!(!CONST.is_empty())` → compare against literal / use iterator) or `#[allow(...)]` on the test fn; keep assertion meaning |
| `store/cycle_review_index.rs`, `store/graph_queries_ranked_tests.rs` | 3 fmt hunks | `cargo fmt --all` at 1.89.0 (whitespace only) |

Constraints: `-D warnings` never loosened; no `Cargo.toml`/`.cargo/config.toml` lint changes; edited files keep or shrink line counts.

## Error handling
Exit 1 on override file or parity mismatch; exit 2 on unparsable source.

## Key test scenarios
- Temporary `rust-toolchain.toml` (git add) → exit 1 `override-file`.
- Mutated pin (`toolchain-guard 1.90.0`) → exit 1 `parity`.
- Removing `ARG RUST_VERSION` line in a scratch copy → exit 2.
- With 1.97.1 default, `just rust-clippy` PASS and log shows 1.89.0.
- `git diff origin/main -- crates/unimatrix-server/src/mcp/cap_ceiling.rs` shows attribute/comment lines only.
