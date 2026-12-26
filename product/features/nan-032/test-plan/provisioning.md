# C2 Provisioning: test plan

Files: `t1-provision/action.yml`, `tools-check.js`. Risks: R-02, R-04, R-11, R-14, R-15. ACs: 04, 06, 24.

## Test set-up (`scripts/ci/test/tools-check.test.js`)

- The architecture lookup is an exported pure function; `process.arch` is passed in. `tools-check.js` therefore needs a `require.main === module` guard. No environment variable sets the architecture.
- Process cases run a copy in a temporary repository (`ciFiles()`) with `packages/unimatrix/test/helpers/ca-fixture.js` added, and a stub `PATH`: `just`, `cargo` and, per case, `openssl`. The pins passed as arguments match the stubs.
- Every case starts from `cleanEnv()` without `GITHUB_JOB`, `T1_GRAPH` and `CI`.
- `TMPDIR` is an empty directory of the test, so leftovers are visible.

## Selftests

| ID | Case | Expected |
|---|---|---|
| T-1 | Every registry job with its own architecture | Pass; `runner job=<id> expected=<list> found=<arch>` |
| T-1a | Expected list per job | `arm64` only for exactly the 11 `-arm64` ids; both for `latency`; `x64` only for all others |
| T-2 | Every x64-only job on `arm64`, `scope` and `t1-verdict` included | `wrong-arch job=<id> expected=x64 found=arm64` |
| T-3 | Every `-arm64` job on `x64` | `wrong-arch job=<id> expected=arm64 found=x64` |
| T-3a | Process: `GITHUB_JOB` names a job of the architecture this machine does not have, with and without `T1_GRAPH` | Exit 2, last line `T1-GATE tools-check ERROR wrong-arch ...` |
| T-4 | `latency` on both | Pass |
| T-5 | `GITHUB_JOB` missing, empty, `t1`, `macos-status` | With `T1_GRAPH=true`: exit 2, `unknown-job`. Without: not checked, no runner line, exit 0 |
| T-6 | `CI` set, Linux, no `openssl`: every registry id except the exempt ones (each on its own architecture), and no id | Exit 2, `missing-tool openssl` |
| T-7 | Stub `openssl` always fails | Same |
| T-8 | Stub passes everything to the real `openssl` except `x509 -req` | Same |
| T-9 | Real `openssl` | `T1-GATE tools-check PASS`, exit 0, `TMPDIR` empty |
| T-10 | `CI` unset; platform not Linux (injected) | `openssl` not checked. The helper is absent from the copy, which proves that it is not loaded |
| T-11 | No `openssl`, job `scope` and `t1-verdict` | Pass, also with the helper absent; a wrong architecture is still exit 2 |
| T-12 | No `openssl`, job `macos-status`, no `T1_GRAPH` | Pass |
| T-13 | Helper absent, and helper that throws, in a checked job | Exit 2, `missing-tool openssl`, never a pass |
| T-14 | Several faults: wrong-arch + missing `openssl` + drift; missing `openssl` + drift; drift alone | All printed; the marker names wrong-arch, then missing-tool, then version-drift |
| T-15 | An odd `GITHUB_JOB` with a newline and `T1-GATE` text | One escaped line, no forged marker |

T-6 loops at process level cost one process per job; the exemption set itself is also checked as exactly three ids.

## Inspection

- `setup-python` before `ort-install` with `inputs.ort == 'true' && runner.arch == 'ARM64'`, same SHA pin; the existing `python` step unchanged.
- `save-if` equals the rule in ARCH 5: false for `canary/*`, for `pull_request`, and for ARM64 outside `t1-release`. A branch `canary` or `x/canary/y` still saves.
- Node default `'24'`; download name uses `runner.arch`.

## Real runs

| Check | Run | Expected |
|---|---|---|
| `GITHUB_JOB` in a called workflow | DRY | `rust-test` and `rust-test-alias`. If it is the caller's id, use the job-level `env` before commit C |
| Runner line | DEL | `found=arm64` in all 14 gating arm64 cells and the arm64 `latency` cell; `found=x64` in the x64 jobs |
| `openssl` | DEL | `T1-GATE tools-check PASS` in `node-hook-client`, `node-package` and their `-arm64` jobs, Node 22 and 24, and their TLS cases executed, `ca-trust-tls` included |
| Added time | DEL | Seconds per job on the critical path recorded |
| Python | DEL | Each arm64 job with `ort`: `setup-python` before `ort-install`, interpreter under the tool cache. x64 has no extra step |
| Binary | DEL | Each of the six arm64 consumers names the `-ARM64` artifact and shows `binary-verify` PASS with the HEAD SHA |
| Wrong binary | DRY | `binary-verify` on arm64 with an x64 binary: exit 2 |
| Image tools | DEL | Tools in ARCH 5 and `python3` compared with the arm64 logs; image Node version of jobs without a Node pin recorded |
| Cache saving | DEL, CAN | One ARM64 `t1-release` entry after `build-arm64`; no ARM64 `t1-dev` entry; no Rust entry on any canary ref |

Not provable before merge: the fork clause of `save-if` (D-032).
