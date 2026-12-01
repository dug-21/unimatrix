# C5 Rust unit tests + quarantine (nextest) — Test Plan

ADR-007 #6023, D-014, D-032. Risks: R-02 (High), R-06, R-20, R-28. ACs: AC-07. UOs: UO-01(ii), UO-08.

## SELFTEST — `scripts/ci/test/quarantine.test.js`
Drive `quarantine.js` against a fixture `nextest list --message-format json` document (captured once from the real workspace; small synthetic copy committed).

| Case | Input | Expect |
|---|---|---|
| Q-1 | entry missing `issue` | exit 2, names entry |
| Q-2 | `issue: 0` | exit 2 |
| Q-3 | `issue: "12"` (string) | exit 2 |
| Q-4 | empty `reason` | exit 2 |
| Q-5 | `(binary_id,test)` matches 0 tests | exit 2 |
| Q-6 | matches 2 tests (prefix collision) | exit 2 (exact match only) |
| Q-7 | valid lib-test entry | filterset contains `not (binary_id(=X) & test(=Y))` |
| Q-8 | valid integration-test entry (`crate::tests_file` binary_id shape) | validated, in filterset |
| Q-9 | empty entries list | valid filterset (no `not ()` syntax error); `version:1` required |
| Q-10 | malformed JSON / missing `version` | exit 2 |
| Q-11 (D-032) | `nextest.toml` `[[profile.ci.overrides]]` filter matching 0 tests in fixture list | exit 2, `T1-GATE rust-test ERROR` before run |
| Q-12 (D-032) | override filter matching >= 1 | OK |
| Q-13 (R-06 s1) | `rust-test.sh` with stub `cargo-nextest` exiting 100 | exit 1, `FAIL` |
| Q-14 | stub exit 101 | exit 1 |
| Q-15 | stub sleeps past `CARGO_TEST_TIMEOUT_SECS=2` (timeout 124) | exit 2, `ERROR`, never 0 |
| Q-16 | nextest pass, doctest step fails | exit 1 |

Q-13..16 need a PATH-injected stub; test asserts both exit code and last-line marker.

## LOCAL
| ID | Assert |
|---|---|
| RT-1 (R-02 s1) | Wave 1: `just rust-test` 3x on HEAD (cold + warm model cache): wall time, failing set vs `cargo test --workspace`, per-test model-load time; each delta resolved by `serial` override with `# shared:`, model-cache fix, or quarantine entry whose issue says "nextest-only" / "pre-existing flake" |
| RT-2 (R-20 s2) | one real lib-test entry and one `tests/*.rs` entry: validate; absent from `target/nextest/ci/junit.xml` |
| RT-3 (R-28 s1) | rename a serial-grouped test locally -> `just rust-test` exit 2; revert |
| RT-4 (R-28 s3) | cold-model run: zero slow-timeout kills or fix recorded |
| RT-5 | unset model cache -> `rust-test` dependent recipe exits 2 (no silent download inside test clock) |

## REPO
- `nextest.toml`: `fail-fast=false`, `retries=0`, `slow-timeout={period="60s",terminate-after=5}`, `serial` max-threads 1; each override preceded by `# shared: <path|static|port>` (Gate 3b review).
- Schema doc states doctests not quarantinable, rename requires entry update, nan-029 consumer.
- No `needs:` between `rust-test` and `infra-smoke`.

## GH-RUN
`t1 / rust-test` green, JUnit uploaded, wall time recorded (R-02 s2).

## CANARY
- #4 failing non-quarantined unit test -> `t1 / rust-test` failure, verdict failure.
- #5 entry without `issue` -> `t1 / rust-test` failure, log shows `T1-GATE rust-test ERROR` and no test execution lines.
