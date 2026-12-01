# C1 Entry-point layer (`justfile`) — Test Plan

ADR-001 #5982. Risks: R-21, R-06, R-17 (pin export), R-26 (prereq exit 2). ACs: AC-01 (every step is `just`), AC-06, UO-03.

## Checks

| ID | Class | Action | Assert |
|---|---|---|---|
| EP-1 | LOCAL | `just --list` | every gate + support recipe in brief "Function Signatures" present; no extra CI path |
| EP-2 | LOCAL | `just tools-check` with pinned tools | exit 0; prints `just`, `cargo-nextest`, `cargo-deny` versions equal to justfile vars |
| EP-3 | LOCAL | `tools-check` with PATH lacking `cargo-deny` (or wrong version shim) | exit 2, `T1-GATE tools-check ERROR` |
| EP-4 | LOCAL | `just ci-env` with `GITHUB_ENV=<tmpfile>` | file contains `RUSTUP_TOOLCHAIN=1.89.0` and `UNIMATRIX_MODEL_CACHE=<path>`; same path the workflow cache step uses (R-12 s2) |
| EP-5 | LOCAL | `just ci-pr` on clean HEAD, default rustc 1.97.1 | runs recipes in brief order; final table one row per gate with PASS/WARN/FAIL/ERROR; `rustc 1.89.0` reported; NOT RUN LOCALLY list names macOS/Windows Node cells, latency, t1-verdict |
| EP-6 | LOCAL (R-21) | introduce fmt violation, `just ci-pr` | `rust-fmt` FAIL, all later gates still run; overall exit 1 |
| EP-7 | LOCAL (R-21) | fmt violation + unset prerequisite causing ERROR | overall exit 2 (ERROR precedence) |
| EP-8 | LOCAL (UO-03) | compare `ci-pr` table with `t1-gates.json` from T1 run on same SHA | every Linux gate result equal |
| EP-9 | LOCAL (UO-03) | stale `target/release` from another SHA, `UNIMATRIX_BINARY` unset, run `just infra-smoke` | exit 2 via `binary-verify` (no fallback) |
| EP-10 | LOCAL (R-23) | dirty tree `ci-pr` | table flags DIRTY; `binary-verify` warns |
| EP-11 | REPO | justfile | `size_ratchet_mode := "warn"`, three `deny_*_mode := "warn"`, `INFRA_SMOKE_MARK := "smoke"`, `rust_pin := "1.89.0"`; no TODO; `contract` recipe real |
| EP-12 | REPO | grep justfile for recipe skipping on missing prereq (`|| true`, `exit 0` after test -f) | 0 hits |

## Edge cases
- Recipe invoked from a subdirectory: `just` resolves repo root; paths still absolute.
- `CARGO_TEST_TIMEOUT_SECS` unset defaults to 1200.
