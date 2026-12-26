# nan-032 canaries K1, K2, K4, K5 and the cache clean-up proof (ARCH 9.3, 9.4, 9.6)

Base of every canary: D = 42ac974d (`feature/nan-032`), T1 run 51967738142. There is no K3. Nothing here is merged.

## Expected, written 2026-12-26T15:27:37Z, before any push

| ID | Branch, commit | Change | Expected |
|---|---|---|---|
| K1 | `canary/nan-032-k1` 7f1836bf | New unit test in `unimatrix-core/src/error.rs` under `cfg(target_arch = "aarch64")` that panics | `rust-test` success, `rust-test-arm64` failure, every other gate success; `T1-GATE t1-verdict FAIL results failing: rust-test-arm64`; `just t1-evidence` exit 1 naming `rust-test-arm64` |
| K2 | `canary/nan-032-k2` 3744e9c7 | One existing case in `hook-client/session-id.test.js` fails if platform `linux`, arch `arm64`, Node major 22. No case added | `node-hook-client` success in all 4 cells; `node-hook-client-arm64` node=22 failure, node=24 success; every other gate success; `T1-GATE t1-verdict FAIL results failing: node-hook-client-arm64`; `just t1-evidence` exit 1 naming the node=22 cell only |
| K4, queued | `canary/nan-032-k4` e2411d58, draft PR to `main` | `build-arm64` `runs-on: canary-nan-032-no-such-runner` | All other jobs that do not need `build-arm64` success; `build-arm64` queued and visible in the PR's check list; `t1 / t1-verdict` not reported; merge blocked; `just t1-evidence` exit 1, `T1 still running on HEAD (run <id>)` |
| K4, cancelled | same run | Run cancelled by hand | `T1-GATE t1-verdict FAIL results failing:` `build-arm64` and infra-smoke-arm64, init-temp-home-arm64, node-wiring-local-arm64, parity-layer2-arm64, contract-arm64, negative-proof-arm64, no x64 id; line `build-arm64 failed: consumers skipped:` with these six; `just t1-evidence` exit 1 |
| K5, stand-in | `canary/nan-032-main` eb958a68 | D plus the main-branch name in 4 places and `main-pin.test.js` | Diff to D is those 5 files, byte equal to D after replacing the name back; `ci-selftest` green; T1 full run green (`no before sha`) |
| K5, docs-only | `canary/nan-032-docs` c95dd9a6 (stand-in plus one line in SCOPE.md) | Docs-only | Only `scope` and `t1-verdict` run, every other job skipped, arm64 included; `T1-GATE t1-verdict SCOPE-SKIP base=eb958a68...`; `t1 / t1-verdict` green; `just t1-evidence` exit 3 |
| AC-24 | all five refs, before any seed or close | | No Rust cache entry (`v0-rust-*`) on the ref |
| AC-26 | K4 PR, last | Seed workflow, base changed to the stand-in, close | `T1-GATE ci-cache-pr-close PASS pr=<n> deleted=2`; only the two seed entries gone; the log shows checkout of the base branch |

The macOS runs of all canaries are cancelled by hand; they prove nothing here.

## Status 2026-12-26T15:40:42Z: stopped before the first push

Base run 51967738142 (D, 42ac974d) is **red**, so no canary was pushed, no PR opened and no cache touched. `rust-test-arm64` (job 160675448735) and therefore `t1-verdict` failed; the other 43 cells are green.

- Failing test: `unimatrix-server::import_integration test_import_slug_live_pid_hard_errors_no_vector_write`, `import_integration.rs:1780`, `assertion failed: is_unimatrix_process(pid)`. 7313 of 7314 passed.
- D changes only a JSON fixture and documents against commit C, whose `rust-test-arm64` passed (run 51965462602). The test and `pidfile.rs` are not changed by nan-032.
- Likely cause: a race in the test. It reads `/proc/<pid>/cmdline` once, right after `spawn()`. Linux can still return an empty file then, and `is_unimatrix_process` answers `false`.
- Measured outside the repository with a small program that spawns a copy of `sleep` named `unimatrix` and makes the same check at once (x64, 16 CPUs): false in 2847 of 3000 spawns when idle, and in 8463 of 12000 under load. The file was empty in all but 5 of these cases. The check always became true, at the latest after 36 ms. The real test runs `is_process_alive` between spawn and check, which normally hides the race.
- Not shown: the real test failing locally, or an empty `cmdline` in the failed CI job.

The prepared commits above are based on D. If D changes they are rebuilt, and the commit ids in the expected table change.
