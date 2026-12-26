# C9 Proof on real runners: test plan

Risks: R-01, R-03, R-07 to R-11, R-13, R-18, R-19, R-22, R-25. ACs: 07, 10, 12, 19, 23, 24, 26.

## Dry run (`canary/nan-032-dryrun`)

Precondition: record 2 exists. Run creation time is earlier than commit C (AC-23).

| Suite | Runs on arm64 |
|---|---|
| build, init-temp-home, contract, full negative-proof, latency | 1 |
| rust-test | 3, one through `rust-test-alias` |
| infra-smoke, node-wiring-local | 3 |
| parity-layer2 | 5 |
| node-hook-client, node-package, node-wiring-e2e | 3 per version, Node 22 and 24 |

Per run: result, failure class (SPEC), duration, executed, passed, failed, skipped. Also:
- Alias proof and the printed `GITHUB_JOB`. Stop before commit C if either differs from the expectation.
- `binary-verify` with an x64 binary on arm64: exit 2.
- Seed-rate check and UDS deadline tests: duration and margin against their limits.
- Release cache size; arm64 `build`, `infra-smoke`, `negative-proof` times against x64.
- Clean-up after both the dry run and the T1 run of the same push have ended: list, delete by id, empty list; entries of `main` unchanged; no arm64 `t1-dev` entry.

After a fix: repeat the failed suite and every suite that uses a changed file; list what was not repeated and why. An intermittent failure is a failure; before classing it, measure the whole test in many runs, with base and branch interleaved under the same load (#6173, #4992). A product defect that is not trivial stops the arm64 commits.

## Coverage parity (dry run and delivery HEAD, same commit)

| Suite | Source of counts |
|---|---|
| rust-test | `junit.xml`; doctest totals from the log |
| infra-smoke | `smoke-report.json` |
| Node suites | `# tests`, `# pass`, `# skipped` |
| contract | `binary-verify` PASS; it registers no checks |

- No suite with zero executed tests. Every difference between architectures explained; an unexplained one blocks.
- Tests skipped on both architectures listed (known: `headless-smoke.test.js` in `node-package`).
- TLS cases executed on arm64, Node 22 and 24.
- **Model-dependent Rust tests.** Searching the T1 log for the `skip_if_no_model` message proves nothing: nextest hides the output of passing tests, and `rust-test.sh` prints only the last 60 lines (#6107). Use instead, on both architectures: `just model-ensure` PASS in the `rust-test` job, and JUnit durations of the tests in `pipeline_e2e` and `pipeline_seed_filter_e2e` that are clearly above an early return. In the dry run, one `rust-test` repeat also sets `NEXTEST_SUCCESS_OUTPUT=final` and uploads `target/t1-out/rust-test/nextest.log`; search that file for `ONNX model not found` and `SKIP`. First show locally that the search finds the message when the model is absent.

## Canaries, all from commit D (its own T1 run green)

Expected markers are committed on the delivery branch before each push. A difference is a defect or a register row, never only an evidence note.

| ID | Break | Expected |
|---|---|---|
| K1 | Rust test failing under `cfg(target_arch = "aarch64")` | `rust-test` green, `rust-test-arm64` red; `T1-GATE t1-verdict FAIL results failing: rust-test-arm64`; evidence exit 1 naming the cell |
| K2 | Failing case in an **existing** hook-client test file, only for `linux`, `arm64`, Node 22 | x64 and Windows cells green; arm64 node=24 green, node=22 red; verdict `failing: node-hook-client-arm64`; evidence names `node=22` |
| K4 queued | `build-arm64` with a label nothing can satisfy; draft PR | x64 gates green; required check not reported; merge blocked; check list shows `build-arm64` queued; evidence exit 1 `T1 still running on HEAD (run <id>)` |
| K4 cancelled | Run cancelled | Verdict red naming `build-arm64`; six consumers listed under that build only; no x64 id; evidence exit 1; raw `needs` recorded |
| K5 stand-in | Name of the main branch only (#6105) | Diff to D lists five files; replacing the name back gives D byte for byte; `ci-selftest` green |
| K5 docs-only | Docs commit on a branch from the stand-in | Every gate and `latency` skipped; `T1-GATE t1-verdict SCOPE-SKIP`; required check green; `just t1-evidence` exit 3; source of `scope-skip-run.json` |

K2 uses an existing file so that no file-count gate turns red, and is limited to `linux` because macOS legs are arm64 too. For K1 and K2 read the check page and run summary as an author would: the `-arm64` id is visible (R-22).

For every canary, before clean-up or close: the cache list of its ref has no Rust cache (AC-24). Reds outside the named gate are listed and measured as flakes. Canary runs are never used for timing.

## K4 close (AC-26), last

1. K4 results and its Rust cache list are recorded; the K5 stand-in exists.
2. Push `canary-cache-seed.yml`: one entry on the branch ref, one on the merge ref. Cancel that commit's T1 run and wait until all runs have ended.
3. Change the PR's base to the stand-in; list all caches; close the PR.
4. `pr-cache-clean` run ID, marker and base commit; list again. Only the two seed entries are gone.

## Freshness and clean-up (R-19)

- `git diff --name-only D <merge candidate> -- scripts/ci .github justfile` lists only `scope-skip-run.json`. Otherwise repeat the affected canaries and list the rest with reasons. Repeat this check and `t1-evidence` after every update from `main`.
- `git ls-remote --heads origin 'canary/*'` is empty; the draft PR is closed unmerged; at most seven branches and one PR were used; no entry remains on a canary ref.

## Delivery runs (AC-12)

- `just ci-cache-usage` right before. Name any entry of `main` that has gone since the purge.
- At least two attempts of the final HEAD that ran every job, both builds warm: `limit 20, full negative-proof`, at most 20.0 min, no `OVER`. A second one is a re-run of **all** jobs or a dispatch, never "re-run failed jobs".
- Table of all delivery-branch runs: SHA, attempt, full or partial, minutes, cache per build, queue wait on the critical path, every arm64 red (also if green on re-run). `rust-test-arm64` time; above 12 minutes, note #6234.
- A warm run over its limit goes to the human. The 15-minute case is reported as not shown.

## Weakened tests (AC-19, R-25)

Diff against the delivery base: `quarantine.json`, `nextest.toml`, retries and all test files. No skip, loosening or new entry without a human register row. Shipped files: only the Node floor, or a trivial fix with its register row and both run IDs.
