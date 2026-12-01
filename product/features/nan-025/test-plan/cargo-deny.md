# C10 cargo-deny — Test Plan

ADR-013 #5994. Risk: R-16. AC-12, UO-10.

## SELFTEST — `scripts/ci/test/deny.test.js`
Feed `deny.sh` classifier captured/synthetic `cargo deny --format json` stderr + exit code per check.

| Case | Mode | Input | Expect |
|---|---|---|---|
| D-1 | warn | advisory diagnostic, exit 1 | `T1-GATE deny-advisories WARN`, annotation, exit 0 |
| D-2 | deny | same | FAIL, exit 1 |
| D-3 | warn | bans diagnostic | `deny-bans WARN` |
| D-4 | warn | licenses diagnostic | `deny-licenses WARN` |
| D-5 | any | non-zero exit, no diagnostics | ERROR, exit 2 |
| D-6 | any | advisory-DB fetch failure message | ERROR, exit 2 |
| D-7 | any | config parse error | ERROR, exit 2 |
| D-8 | any | exit 0, no diagnostics | PASS |
| D-9 | mixed | advisories WARN + bans ERROR | three independent markers; overall exit 2 |
| D-10 | — | invalid mode value | exit 2 |

## LOCAL
`just deny` on HEAD: three markers `deny-advisories`, `deny-bans`, `deny-licenses`; exit 0 (warn). Config at `scripts/ci/deny.toml` (not root).

## REPO
Three mode vars `:= "warn"` in justfile; promoting one is a one-line change.

## GH-RUN
`t1 / deny` green with three markers.

## CANARY #13
Add `[[bans.deny]] name = "<present crate>"` -> `deny-bans WARN`, job and verdict green. Any DB-fetch flake retry recorded.
