# C13 #979 Dockerfile + USAGE-PROTOCOL — Test Plan

D-016, ADR-014 #6018. Risks: R-11 (SR-14), R-19. ACs: AC-22, AC-23 (row 14/15).

| ID | Class | Assert |
|---|---|---|
| DU-1 | REPO | `git diff origin/main -- product/test/infra-001/Dockerfile` removes exactly the builder `RUN cargo test --lib --workspace` line; nothing else changed |
| DU-2 | LOCAL | `docker build -f product/test/infra-001/Dockerfile .` (if docker available) still builds; otherwise record "docker unavailable" — not a gate |
| DU-3 | REPO | USAGE-PROTOCOL lines ~90, 111, 148, 164, 172-174, 211, 318, 328, 342: `pytest -m smoke` -> `just infra-smoke`, suite runs -> `just infra-suite`, `cargo test --lib` gate -> `just rust-test`; Docker sections labelled "container portability check - not a gate" |
| DU-4 | LOCAL | `just one-method-guard` exit 0 with USAGE-PROTOCOL in scope |
| DU-5 | REPO | infra-001 `harness/`, `suites/`, `pytest.ini`, `scripts/*.sh` byte-identical (USAGE-PROTOCOL is the only infra-001 doc edited) |
| DU-6 | REPO | PR body contains `Closes #979` |

Edge: USAGE-PROTOCOL triage section still instructs xfail + GH issue for pre-existing failures; xfail examples reference `just infra-suite`, not raw pytest.
