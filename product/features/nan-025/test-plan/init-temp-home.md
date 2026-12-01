# C7 init-temp-home + projectHash read-back — Test Plan

ADR-009 #5990. Risks: R-14, R-01 (controls reuse this). ACs: AC-10, AC-14 (controls). Canary 15 (D-030).

## LOCAL
| ID | Action | Assert |
|---|---|---|
| IH-1 | `just init-temp-home` on HEAD | legs L and C logged; `PASS` for check ids `read-back`, `install-layout`, `cred-mode`, `installed-version`; final `T1-GATE init-temp-home PASS` |
| IH-2 (R-14 s2) | real `~/.unimatrix` present: record listing + mtimes before/after | unchanged; log states "present, unchanged" |
| IH-3 (R-14 s2) | real `~/.unimatrix` absent (move aside in container) | log "absent before, absent after"; no skip |
| IH-4 (R-14 s3) | `TMPDIR` is a symlink to another dir | hash matches (realpath both sides) |
| IH-5 | `UNIMATRIX_BINARY` unset | exit 2 |
| IH-6 | temp dir removed on exit (success and failure) | no `<tmp>` left |
| IH-7 | `init-temp-home-verify <dir>` after manual setup, then add second `<16-hex>/remote.json` | exit 1, `FAIL read-back`, message contains `ambiguous` |
| IH-8 | delete `install.json` | exit 1, `FAIL install-layout` |
| IH-9 | chmod `remote.json` 0644 | exit 1, `FAIL cred-mode` |
| IH-10 | installed binary version != workspace | exit 1, `FAIL installed-version` |
| IH-11 | `set -u` sourcing `cloud-cycle-lib.sh` | no unbound-variable abort; `log()`/`fail()` defined before source |

## REPO
`cloud-cycle-lib.sh` byte-identical; verify script `source`s it (no copy). Leg C writes stub credentials only.

## GH-RUN (R-14 s1)
`t1 / init-temp-home` green; legs L and C and four check ids in log.

## CANARY #15 (D-030)
Reintroduce #1060 install-layout regression in `packages/unimatrix/lib/**` or `bin/**` (e.g. revert the #1060 fix). Assert: `t1 / init-temp-home` failure naming `install-layout` or `read-back`; `negative-proof` logs `run=true` and is ERROR (exit 2) because the b1/b2 positive control fails on the regressed code (ruling 6); `t1-verdict` failure.
