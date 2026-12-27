# C5 Path questions: `match_paths`, `t1-paths.sh`, `rust-cache-paths.txt`, `negative-proof-scope.sh`, `t1-range.sh`

Tests: `PQ-` and `WK-08` to `WK-10` in `workflow-carry.test.js`. Risks R-09, R-11, R-16, R-19, R-21. AC-02, 06, 17, 19.

| ID | Case | Expect |
|---|---|---|
| PQ-01 | `t1-paths.sh rust-cache-paths.txt`: for each of the ten patterns one root path and, for `**/`, one nested path | exit 0, `hit=true`, then the path, NUL-separated |
| PQ-01 | Near misses: `crates/a/Cargo.toml.bak`, `sub/justfile`, `scripts/ci/model.lock.md`, `.github/workflows/t1.yml`, `scripts/ci/ci-env.sh.orig` | `hit=false`, no path |
| PQ-02 | List name unknown, `../rust-cache-paths.txt`, absolute, empty; wrong argument count; SHA short, upper case, `--output=x`, unknown commit | exit 2, no `hit=` on stdout |
| PQ-03 | The list differs between base, head and work tree | the head's list decides. Missing or empty at head: exit 2 |
| PQ-04 | `git diff` fails (shim); `git show` fails; output cut off after `hit=` | exit 2 for the script; the Node caller treats a missing final NUL, extra records and an unknown first record as an error |
| PQ-05 | File renamed out of a listed path; name with newline and `hit=false`; empty diff | hit; one record; `hit=false` |
| PQ-06 | `negative-proof-scope.sh` for hit, none, empty list, unreadable list, no base, failed diff | existing `NP-S1` to `NP-S11` pass unmodified; errors stay `run=true`. A changed file with a non-ASCII name and one with a newline: same `run=`, reason and marker; one escaped `path:` line each |

## Cache list pins (ADR-005, D-024, D-033)

| ID | Case | Expect |
|---|---|---|
| WK-08 | `rust-cache-paths.txt` | exactly the ten patterns, typed in the test |
| WK-09 | `uses: Swatinem/rust-cache@` in `.github/` | only the SHA the list was derived from; control: another SHA fails with a text that says to read the key rules again |
| WK-10 | Every tracked file under `.github/`, `scripts/ci/` and `justfile` that is not on the list and is used by T1 | none writes a variable starting with `CARGO`, `CC`, `CFLAGS`, `CXX`, `CMAKE` or `RUST` to `GITHUB_ENV`. Control: a text with `echo "RUSTFLAGS=x" >> "$GITHUB_ENV"`, and a here-document form as in `ci-env.sh`, are both found |

## Checks

- PQ-06 CHK: run the `origin/main` and the HEAD version of `negative-proof-scope.sh` on the same fixtures; `diff` of stdout, `GITHUB_OUTPUT` and exit code is empty. One accepted difference (D-040): `path:` lines of names that git quotes today (non-ASCII, control characters, quotes, backslash) are printed by `esc_path` from the raw name. Any other line that differs is a failure.
- PQ-07 CHK: `read_noncode_patterns` and `classify_range` are defined once, in `change-base.sh`; no other script reads `noncode-paths.txt` except through them; no recipe or workflow names `t1-range.sh` or `t1-paths.sh`; `t1-range.sh` differs only in comments.
- PQ-08 CHK: `match_paths` with an empty pattern list and with one pattern under bash 3.2 (container `bash:3.2`), if a container runtime is available. Otherwise the scope job of the macOS run of P-1 is cited. It runs `change-base.sh`, but not `match_paths`; the report says so.
