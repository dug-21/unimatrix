# nan-032 Architecture — linux-arm64 in T1; Node 18/20 dropped

GH #1133. Inputs: `SCOPE.md`, `DECISIONS.md` (D-001..D-037), `SCOPE-RISK-ASSESSMENT.md`. ADRs: `ADR-INDEX.md`. `#NNNN` is a Unimatrix entry.

## 1. System Overview

T1 (`t1.yml` for pushes, `t1-pr.yml` for fork PRs) calls `t1-jobs.yml`. Its last job, `t1-verdict`, is the only required check on `main`. `just t1-evidence` reads the finished run for Gate 3c. This feature adds linux-arm64 to that graph and moves every Node pin to 22 and 24. The triggers of T1, the scope classifier, the required check name and `release.yml` do not change. A small separate workflow, outside T1, deletes a PR's caches when the PR closes (D-035).

```
scope ─┬─ build ───────┬─ infra-smoke, init-temp-home, node-wiring-local, parity-layer2, contract, negative-proof ───────────┐
       ├─ build-arm64 ─┴─ the same six with -arm64, waiting only for build-arm64 ───────────────────────────────────────────┤
       ├─ rust-test, rust-test-arm64, node-{hook-client,package,wiring-e2e}[-arm64] ──────────────────────────────────────────┼─ t1-verdict
       ├─ 8 architecture-independent jobs (x64 only) ───────────────────────────────────────────────────────────────────────┘
       └─ latency (ubuntu-latest, windows-latest, ubuntu-22.04-arm): report-only, not in `needs`
```

45 cells: 36 today, minus 6 (Node 18/20), plus 14 gating arm64 cells and 1 arm64 latency cell. Job ids: 22 today, 33 after.

## 2. Open questions resolved

| Question | Decision | ADR |
|---|---|---|
| OQ-6 | Separate `-arm64` job ids, also for the three gating Node matrix suites. Steps are shared through YAML aliases. `latency` keeps one id with a third `os` | ADR-001 #6221 |
| OQ-7 | Yes (D-029). A run is warm only if both builds are warm; the state of each build is reported | nan-031 ADR-008 #6229 |
| SR-15 | The evidence rule does not change (D-028). A queued or cancelled arm64 `latency` cell blocks evidence until you wait or re-run; a failed one does not (6.1) | nan-025 ADR-014 #6228 |
| Time limit (AC-12) | 15 min for a warm run, 20 min if it ran the full `negative-proof` (D-030); the run records which (6.2) | nan-031 ADR-008 #6229 |
| D-017 cache capacity | arm64 saves only the release-build cache; `canary/*` branches and fork PRs save no Rust cache | ADR-003 #6234 |
| D-035 cache clean-up | One purge before AC-12 is measured; a `pull_request: closed` workflow deletes a PR's caches; no `pull_request_target` (9.5, 9.6) | ADR-004 #6233 |

**Why the Node matrix suites also get their own id.** SCOPE proposed adding the arm64 label to `matrix.os`. The verdict would then say `failing: node-hook-client` for an x64, Windows or arm64 failure, and the author could not tell which from the required check (SR-17). The cells of AC-02 are unchanged; they sit under `node-hook-client-arm64`, `node-package-arm64` and `node-wiring-e2e-arm64`, just as AC-01's jobs sit under `-arm64` ids. The human confirmed this (D-027).

## 3. Component Breakdown

| # | Component | Files | Responsibility | Tier |
|---|---|---|---|---|
| C1 | T1 job graph | `.github/workflows/t1-jobs.yml`, `scripts/ci/t1-registry.json` | 11 `-arm64` jobs, arm64 latency cell, Node matrices and pins, verdict `needs`, artifact names | hard |
| C2 | Provisioning | `.github/actions/t1-provision/action.yml`, `scripts/ci/tools-check.js` | Python before ORT on ARM64, artifact by architecture, cache save rule, Node default 24, `openssl` and runner-architecture checks | hard |
| C3 | Evidence output | `scripts/ci/t1-evidence.js` | Duration line (limit, cache state per build), column width. `t1-runs.js` and `t1-main-status.js` do not change | hard |
| C4 | Verdict | `scripts/ci/t1-verdict.js` | Cache state of both builds, `full_proof`, skipped-consumer message per build | hard |
| C5 | macOS workflow | `.github/workflows/t1-macos.yml`, `scripts/ci/t1-macos-leg.sh`, `macos` key of the registry | Legs 22 and 24, wiring suite on both | hard |
| C6 | Node floor | `engines` in two `package.json`, `README.md`, `docs/client-setup.md`, `.devcontainer/devcontainer.json`, `packages/test-package-structure.js`, comments | D-008, D-014, D-018 | routine |
| C7 | Local entry points | `justfile` (`ci-selftest`), `scripts/ci/ci-pr.sh` | Explicit file list; say which architecture is not covered | routine |
| C8 | Selftests and fixtures | `scripts/ci/test/**`, `scripts/ci/test-support/gh-stub.js` | Cover C1 to C5 and C10; both run fixtures recaptured | routine |
| C10 | Cache clean-up | `.github/workflows/pr-cache-clean.yml`, `scripts/ci/ci-cache.js`, `justfile` (`ci-cache-*`), `scripts/ci/test/ci-cache.test.js` | Delete a PR's caches at close, one-time purge, cache record | hard |
| C9 | Proof on real runners | throwaway branches only | Dry run, canaries, stand-in main | hard |

By design, no Rust file and nothing under `packages/unimatrix/lib/` changes. The one exception is a trivial fix for a product defect that arm64 exposes (D-015, D-023; conditions in the specification): its own commit, one shipped file, at most 10 changed lines, with a register row. This also applies to section 14.

## 4. C1 — Job graph (ADR-001, nan-025 ADR-004 #6232)

An arm64 job repeats only what must differ or what GitHub requires per job:

```yaml
  rust-test:
    name: rust-test
    ...                       # unchanged
    steps: &rust-test-steps
      - uses: actions/checkout@...
      ...
  rust-test-arm64:
    name: rust-test-arm64
    needs: [scope]
    if: needs.scope.outputs.code == 'true'
    runs-on: ubuntu-22.04-arm
    timeout-minutes: 20
    outputs:
      gate: rust-test-arm64
      mode: gating
    steps: *rust-test-steps
```

- `needs` of the six arm64 consumers is `[scope, build-arm64]`. `timeout-minutes` equals the x64 job's.
- `build-arm64` also has output `cache-hit: ${{ steps.provision.outputs.rust-cache-hit }}`. Step ids inside an aliased list are per job, so this works unchanged.
- `negative-proof` and `negative-proof-arm64` get output `full-proof: ${{ steps.scope.outputs.run }}` (used in 6.2). `scope` here is the job's own `just negative-proof-scope` step, not the `scope` job.
- The Node jobs keep `strategy` (`fail-fast: false`, `os: [ubuntu-22.04-arm]`, `node: ['22', '24']`) and the name `<id> (os=${{ matrix.os }}, node=${{ matrix.node }})`.
- Only whole `steps` lists are aliased. No merge keys (`<<`), no aliases of single steps. The dry run proves that GitHub accepts this in a workflow called through `workflow_call` (9.1). If it does not, stop and revisit ADR-001 before commit C.
- Place `build-arm64` directly after `build`, and `rust-test-arm64` directly after `rust-test`.
- Every arm64 job carries the scope condition. Without it the first docs-only run is red (VC-02, and canary K5).
- `t1-verdict.needs` gets all 11 ids. The verdict exits 2 if one is missing.
- The workflow-level `env` gets `T1_GRAPH: 'true'` (used by the runner check, section 5). No job sets it by hand.

Artifact names (same expression in upload and download):

| Today | After |
|---|---|
| `t1-server-linux-x64` | `t1-server-linux-${{ runner.arch }}` (`X64`, `ARM64`) |
| `t1-rust-test-junit` | `t1-rust-test-junit-${{ runner.arch }}` |
| `t1-infra-smoke` | `t1-infra-smoke-${{ runner.arch }}` |
| `latency-${{ matrix.os }}` | unchanged |

`actions/upload-artifact` v4 rejects a second upload of a name, so a collision is red, not a silent replacement (SR-13). `binary-verify` stays the first consumer step and executes the binary, so a wrong-architecture binary is exit 2 (nan-025 ADR-005 #6209).

**Registry.** Same schema, version 2. New rows: one per `-arm64` id, mode `gating`, `os: "ubuntu-22.04-arm"`. `node` is `null` for build, rust-test, infra-smoke and contract, `"24"` for init-temp-home, node-wiring-local, parity-layer2 and negative-proof, and `"22"`/`"24"` for the Node suites. Node suite cells and the latency cell carry `modes: ["local", "remote"]`. x64 single-Node cells change from `"20"` to `"24"`.

## 5. C2 — Provisioning

New or changed steps, in order:

1. Before `just ort-install`: `actions/setup-python` (same pin, 3.11) with `if: inputs.ort == 'true' && runner.arch == 'ARM64'`. The existing `python` step stays where it is, so x64 is untouched.
2. rust-cache: `save-if: ${{ !startsWith(github.ref_name, 'canary/') && github.event_name != 'pull_request' && (runner.arch != 'ARM64' || inputs.cache-class == 't1-release') }}`. The value is used only in `with:`, as nan-025 ADR-004 requires. T1 uses the `pull_request` event for fork PRs only, so that clause means "no Rust cache from a fork PR" (9.6).
3. Binary download by `runner.arch`.
4. `node-version` default `'24'`.

**Tools taken from the arm64 image (SR-03).** Anything not listed is installed by the action.

| Tool | Used by | If missing |
|---|---|---|
| `node` | `tools-check` and all gate scripts, before `setup-node` | shell error naming `node`, first step red |
| `rustup` | `just toolchain` | shell error naming `rustup` |
| `sudo`, C toolchain | `ort-install`, `cargo` | `need_cmd` exit 2 / linker error |
| `git`, `gh` | checkout, provenance checks, readers | `need_cmd` exit 2 |
| `openssl` | `e2e-cert`; TLS suites, which skip themselves without it | `tools-check` exit 2 naming `openssl` (below) |
| `setsid`, `timeout` | `rust-test` | `need_cmd` exit 2 |

**`openssl` check (C-2).** Several Node suites (`cert-pin-tls`, `ca-trust-tls`, `mcp-bridge-sse`, others) skip their TLS cases when `openssl` is missing or cannot create a certificate. After merge, an image change could therefore turn those cases off while the job stays green. `tools-check.js`, the first gate step of every T1 job, closes this:

- Condition: `CI` set, `process.platform === 'linux'`, and `GITHUB_JOB` is not `scope`, `t1-verdict` or `macos-status`. It covers x64 and arm64 alike, because the hole is the same on both. Local runs, Windows and macOS are unchanged.
- **Exempt jobs (D-031, D-033).** These three run no TLS suite, and they are the Linux jobs that run on a docs-only change: `scope` and `t1-verdict` in T1, `scope` and `macos-status` in `t1-macos.yml`. Without the exemption, an image without `openssl` would turn docs-only PRs red. The list is a constant in `tools-check.js`. If `GITHUB_JOB` is missing, the check runs. The exemption does not touch the runner check below.
- It calls `makeCaFixture()` from `packages/unimatrix/test/helpers/ca-fixture.js`, the helper whose `null` result makes `ca-trust-tls` and others skip. That runs every kind of command the suites need: a self-signed CA, a key with a signing request, signing with `x509 -req -CA`, and `-addext`. One implementation, so the check cannot drift from the suites. The helper uses only Node builtins; it is loaded only when the check runs, and its directory is removed afterwards. Measured here: 0.8 to 1.0 s per job; `null` without `openssl`.
- Failure (`null`, or the helper throws or cannot be loaded): `T1-GATE tools-check ERROR missing-tool openssl`, exit 2. The suites themselves do not change.
- Selftest with a stub `PATH`: `openssl` missing; failing at once; failing only for `x509 -req`; working, with the directory removed; not checked without `CI` or off Linux; `openssl` missing with `GITHUB_JOB` `scope`, `t1-verdict` and `macos-status` passes, and with any other or no job id is exit 2.

**Runner check (R-02, ADR-001).** The names of the 8 single-cell `-arm64` jobs carry no label, and evidence takes their `os` from the registry. A wrong `runs-on` in `rust-test-arm64` would therefore pass on x64 and read as arm64. A binary consumer would fail with a missing artifact only while `build-arm64` itself is right. `tools-check.js` closes this at run time, on every OS:

- If `GITHUB_JOB` names a job in `t1-registry.json`, the allowed architectures are those of its cells: `os` ending in `-arm` is `arm64`, any other is `x64`. `process.arch` must be one of them, else `T1-GATE tools-check ERROR wrong-arch job=<id> expected=<list> found=<arch>`, exit 2. The lookup is by job id only, in any workflow, and does not depend on `T1_GRAPH`.
- With `T1_GRAPH=true` (set only in `t1-jobs.yml`), a missing `GITHUB_JOB` or one not in the registry is `ERROR unknown-job`, exit 2. Without it, such a job is not checked.
- Outside T1: the `scope` job of `t1-macos.yml` shares its id with a registry job, so it is checked and must be x64, which `ubuntu-latest` is. `macos-remote`, `macos-status` and local runs are not checked.
- Every checked run prints `runner job=<id> expected=<list> found=<arch>`.
- `latency` allows both, because its cells have both. It is report-only, and its label is in the job name.
- The value of `GITHUB_JOB` inside a called workflow is not documented. The dry run prints it (9.1). If it is not the called job's id, set it with a job-level `env` instead; until then the check fails closed.
- Several faults in one run are all printed; the marker names the first in the order wrong-arch or unknown-job, missing-tool, version-drift.
- Selftest: expected match, x64 job on arm64, `-arm64` job on x64, `latency` on both, unknown job with and without `T1_GRAPH`. The architecture is injected as a function argument, not through an environment variable.

A selftest that compares `runs-on` text with the registry was not chosen: it would check the label, not the machine, it needs a workflow parser, and nan-025 D-024 and #6078 exclude workflow-lint selftests where a runtime failure can protect.

The other tools need no check: each already fails by name.

## 6. C3 and C4 — Verdict and evidence

### 6.1 Run state: unchanged (D-028)

`select()`, `classifyJobs()`, `runKind()` and the states of `t1-main-status` stay as they are. `latency` gets a third cell, and today's rules apply to it as to the other two.

| Real state | `t1-verdict` | `just t1-evidence` | What to do |
|---|---|---|---|
| All gates pass, arm64 `latency` queued or running | green | exit 1: `T1 still running on HEAD (run <id>)` | Wait, or cancel and re-run |
| All gates pass, arm64 `latency` cancelled or never assigned | green | exit 1: `newest T1 run <id> on HEAD concluded <conclusion>`, whenever the run did not conclude with success | Re-run the failed jobs |
| All gates pass, arm64 `latency` failed | green | exit 0. `continue-on-error` keeps the run successful and `classifyJobs` ignores report-only results (selftests E-7, RR-08) | Nothing |
| Gating arm64 job queued | not reported, so merge is blocked | exit 1: `T1 still running on HEAD (run <id>)`. It does not name the job; the check list of the PR or commit does | Wait or re-run (D-019) |
| Gating arm64 job `failure`, `cancelled`, `abandoned` or anything but `success` | red, names each failing job, for example `failing: rust-test-arm64` | exit 1, names the run's conclusion and each cell | Fix or re-run |

**SR-15.** arm64 `latency` cannot change the verdict or block a merge. A cell without a runner does delay evidence, and `t1-main-status` reads `running` or `cancelled` meanwhile. The human accepted this so that the Gate 3c rule stays as it is. A re-run of the failed jobs repeats only `latency`; the gating results carry over.

`decide()` already compares with `success` only. A selftest adds `abandoned` (#6114).

### 6.2 Cache state and time limit (nan-031 ADR-008 #6229)

`t1-verdict` reads `cache-hit` from `build` and `build-arm64`, and `full-proof` from `negative-proof` and `negative-proof-arm64`:

```json
"cache": "cold",
"cache_builds": {"build": "warm", "build-arm64": "cold"},
"full_proof": true
```

`cache` is `unknown` if either build is unknown, else `cold` if either is cold, else `warm`. Manifest version stays 2.

**Which limit applies (D-030).** Each `negative-proof` job decides in its scope step whether to run the full proof, and passes that decision on. It is the record of what the job did; nobody infers it from the duration or the changed files.

| `full-proof` outputs | `full_proof` | Limit |
|---|---|---|
| either is `'true'` | `true` | 20 min |
| both are `'false'` | `false` | 15 min |
| anything else (a job skipped, no output) or no such field | `null` | 15 min, shown as unknown |

Evidence lines:

```
T1 14.6 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1
T1 9.2 min (limit 15), cache cold (build warm, build-arm64 cold), attempt 1
T1 9.2 min (limit 15, negative-proof unknown), cache unknown (build unknown, build-arm64 unknown), attempt 1
```

- Over the limit the line ends in ` OVER`, as today. It never changes the exit code. AC-12 fails if a warm run is `OVER`.
- A re-run of only some jobs gives no usable time, because GitHub resets the run's start time (run 51869128566, attempt 2, would read 1.6 min). If the verdict was carried over, the time would even be negative; the line then prints `?`. For AC-12, count only an attempt that ran every job.

### 6.3 Messages

- "build failed: consumers skipped" is printed per build job: for `build-arm64` it lists skipped gates ending in `-arm64`, for `build` the others.
- Column widths grow to fit the longest new names (verdict 24, evidence 62).

## 7. C5 — macOS (nan-031 ADR-001 #6227)

- Remove legs 18 and 20 and their outputs. Add output `n22_node-wiring-e2e`. `started` reads `steps.prov22.outcome`.
- `t1-macos-leg.sh`: the suite list is `node-hook-client node-package node-wiring-e2e` for every version; the `case` goes away.
- Registry: leg 22 suites are hook-client, package, wiring-e2e, latency; leg 24 the first three.
- **Step limits (D-013, AC-22).** No change: leg limit 270 s, step limit 300 s. Leg 24 already ran the wiring suite in 108 s. The steps add up to 16 min (checkout 1, leg 22: 1+5+1+2, leg 24: 1+5) of the job's 30. Record the measured leg-22 time; raise both limits only if it exceeds 200 s.

## 8. C6, C7 — Node floor and local entry points

- `ci-selftest` recipe: `shopt -s failglob; node --test scripts/ci/test/*.test.js`. Verified in this worktree: 362 tests pass on Node 18.20.8, and an unmatched pattern exits 1. SCOPE measured the expanded list on Node 24. An empty list can therefore never pass (SR-20), and it works in today's Node 18 container (SR-09). All 17 files in that directory match `*.test.js`. The test count is compared once, in evidence (AC-15); no permanent count check (nan-025 D-024).
- `ci-pr.sh`: the "NOT RUN LOCALLY" list names the other Linux architecture by `uname -m`: on x64 "every linux-arm64 job", on arm64 "every linux-x64 job" (SR-19).
- Devcontainer: `"ghcr.io/devcontainers/features/node:1": {"version": "24"}`. This is a file edit only. Nothing in this feature rebuilds the devcontainer or needs a rebuilt one; the human does that later (D-026).
- Places to change are in SCOPE Background 6. `test_root_package_engines_node_18` is renamed with its assertion.
- **Breaking-change marker (AC-20, D-024).** The PR is merged by rebase, which `uni-git` prescribes for several commits. Rebase keeps the commit subjects and drops the PR title, so the marker must be on the commit.
  - Subject of commit A, which changes `engines`: `feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)`
  - No other commit subject has `!:`, so the change is listed once. `feat!:` matches only the Breaking Changes rule of `/uni-release`; `feat(ci)!:` would also match Features.
  - PR title, for readers of the PR: `feat!: require Node.js >= 22, drop Node 18 and 20; gate PRs on linux-arm64 (#1133)`
  - AC-20 closes after the merge, by finding that subject on `main`.

## 9. C9 — Proof on real runners

### 9.1 Dry run (D-020), before the first arm64 job-graph commit

Branch `canary/nan-032-dryrun` from current `main`, never merged. It adds two workflow files and changes one line of `t1-provision`; recipes and scripts are today's.

- `arm64-dryrun.yml`: `on: push` for this branch only, one caller job. It calls `arm64-dryrun-jobs.yml` (`on: workflow_call`), which holds every job. This is the shape of `t1.yml` and `t1-jobs.yml`.
- **Alias proof (C-3).** In the called file, `rust-test` anchors its whole `steps` list and a second job, `rust-test-alias`, uses `steps: *rust-test-steps`. The list contains the local composite action with `id: provision`, and both jobs set an output from that step. Upload names contain `${{ github.job }}` so they do not collide. Expected: both jobs run the same steps, both outputs are set and both reports exist. `rust-test-alias` counts as one of the `rust-test` repeats. Both jobs also print `GITHUB_JOB` (expected: `rust-test` and `rust-test-alias`), which the runner check relies on.
- The `build` job uploads the arm64 binary as `t1-server-linux-x64`, the name today's action downloads. That is safe because no x64 build exists in that run.
- **Caches (C-5).** The one changed line is `save-if: ${{ inputs.cache-class == 't1-release' }}`. On arm64 only the release cache is saved (about 0.4 GiB), which gives the size that ADR-003 assumes; the arm64 debug cache is never written. The same push starts T1 on this branch, with the same changed line: its x64 `build` also saves a release cache (about 0.4 GiB) if `main` holds no exact match, and `actions/cache` saves the model cache (138 MiB) if `main` has none. In the worst case the branch therefore leaves about 1 GiB, not only the arm64 entry. Preventing the save matters more than deleting it afterwards, because a large new entry can evict the caches of `main` at once. Record the sizes, then clean up (9.4) when both the dry run and that T1 run have finished, before the next dry run. The clean-up lists by ref, so it covers all of these.

- Node 24 for single pins; 22 and 24 for the Node suites. Every job runs whatever the others do, except consumers of a failed build.
- Repeats for flake detection (SR-04): `rust-test` ×3 (one through the alias), `infra-smoke` ×3, `node-wiring-local` ×3, `parity-layer2` ×5, Node suites ×3 per version. One run each for the rest, including the full `negative-proof`.
- Record per recipe: result, duration, executed and skipped test counts. Record the size of the release cache from the Actions cache API (SR-01, SR-03, SR-04, SR-10, SR-16).
- The push also starts T1 and the macOS workflow on this branch. Keep the T1 run: it is the x64 side of the parity check for the same commit (its single pins are still Node 20). Cancel the macOS run.
- An intermittent failure is a failure. It is fixed or gets its own bugfix; no retry and no quarantine (D-015).
- **Stop point:** a product defect that is not trivial stops the arm64 commits until its bugfix merges. The Node commit can still proceed.
- **After a fix** only the affected suites repeat (D-025): the suite that failed and every suite that uses a changed file. A change to `t1-provision`, `tools-check.js` or another shared script affects every suite that runs it. The evidence lists what was not repeated and why. The first full pass over all suites after the last fix is the T1 run of commit C (section 10).

### 9.2 Coverage parity (SR-16)

For each suite, compare executed and skipped counts on x64 and arm64 from the same commit: `junit.xml`, `smoke-report.json`, and the `# tests` / `# skipped` totals of the Node logs. TLS cases must show as executed on arm64, not skipped. Rust tests that return early without a model (`skip_if_no_model`) count as passed, so also search both logs for that message. Any unexplained difference blocks. Done for the dry run and for the delivery HEAD; no permanent check.

### 9.3 Canaries (#6128): one break per branch, from a green feature commit

| ID | Break | Expected |
|---|---|---|
| K1 | Rust test that fails only under `cfg(target_arch = "aarch64")` | `rust-test` green, `rust-test-arm64` red, verdict `failing: rust-test-arm64` (AC-07) |
| K2 | Node hook-client test that fails only for `process.arch === 'arm64'` on Node 22 | `node-hook-client` green, verdict `failing: node-hook-client-arm64`, evidence names the Node 22 cell (AC-07) |
| K4 | `build-arm64`: unknown `runs-on` label | While queued: verdict not reported, merge blocked and the queued job visible in the check list of a draft PR; evidence exit 1 `T1 still running on HEAD`. After cancelling: verdict red and evidence exit 1, both naming it (D-019, SR-02). Then the cache proof of 9.6 on the same PR (AC-26) |
| K5 | Stand-in main (nan-031 ADR-010 #6105), then a docs-only commit on a branch from it | Every arm64 job skipped, `T1-GATE t1-verdict SCOPE-SKIP`, exit 0 (AC-10) |

There is no K3: it proved the evidence change that D-028 declined. The other IDs keep their numbers.

**Branches (D-025).** Six throwaway branches: the dry run, K1, K2, K4 and two for K5. The human approved up to seven. K4 also gets the one approved draft PR, titled as a canary and closed without merging. The same PR proves the cache clean-up at its close (9.6), so D-035 needs no extra branch or PR. The K4 job never gets a runner, so the runner check does not touch it.

The positive proof of the runner check is the `runner job=... found=arm64` line in all 14 gating arm64 cells of the delivery run; the negative one is the selftest. No extra canary.

**K5 is required, not optional.** `runKind` calls a run a scope-skip only if every registry job is listed as skipped. Once the registry has 11 more jobs, the existing `scope-skip-run.json` fixture reads as `incomplete` and its selftests fail. SCOPE lists only `gh-run-view-jobs.json`. Both fixtures must be recaptured from real runs (nan-025 ADR-014 #6228).

Not provable before merge: a fork PR (SR-18). It calls the same `t1-jobs.yml` with a read-only token. The gap is accepted (D-032); the merge recommendation states it.

Canary branch names must start with `canary/` so they save no Rust cache. The dry-run branch is the exception: it runs before commit C adds that rule, and its own `save-if` saves the release cache on purpose (9.1). It therefore does not count as proof for AC-24 and needs the clean-up in 9.4.

### 9.4 Cache clean-up (C-5)

Caches outlive their branch and no other branch can read them. For each throwaway branch, when its last run has finished:

1. list `repos/{owner}/{repo}/actions/caches?ref=refs/heads/<branch>`;
2. delete exactly those entries, by id;
3. list again; the result must be empty. Record both lists in the evidence, then delete the branch.

Only refs of this feature's throwaway branches are touched. Deleting needs the `repo` scope on a classic token; if GitHub refuses, a human does it and the evidence says so. For K4, 9.6 has already deleted them. This also removes model caches, which `actions/cache` saves on a branch when `main` has none.

### 9.5 One-time purge (D-035, AC-25)

Two recipes, both in `scripts/ci/ci-cache.js`. They run on a developer machine with the user's `gh` login. No workflow calls them.

| Recipe | Effect |
|---|---|
| `just ci-cache-usage` | Reads only. Entries and bytes per ref, then `caches entries=<n> bytes=<b>` |
| `just ci-cache-purge` | Reads only. Lists the open PRs and every entry as `keep` or `delete`, with id, ref, key and size |
| `just ci-cache-purge apply` | Prints the same list, deletes the `delete` entries by id, lists again |

**Rule.** An entry is kept only if its ref is one of these; every other ref is deleted, tags and branches without a PR included:
- `refs/heads/<T1_MAIN>`;
- `refs/heads/<head branch>` of an open PR whose head is in this repository;
- `refs/pull/<n>/merge` of an open PR, same-repo or fork.

A fork PR's head branch name protects nothing here: a fork branch called `foo` is not this repository's `foo`.

**Fail closed.** If the cache list, the open PRs or the repository cannot be read, or if the default branch is not `T1_MAIN`, it is exit 2 and nothing is deleted. The last condition also stops the purge on a stand-in main. HTTP 404 on a delete means the entry is already gone. If the second list still has an entry to delete, it is exit 1.

**When.** Directly after commit P (section 10), before the dry run. Nothing worth keeping exists on this feature's branches yet, and the dry run cannot push `main` over the limit. Not later: before its PR is open, the delivery branch counts as a branch without a PR, so a purge would make it cold.

1. `just ci-cache-usage` (first record of AC-28).
2. Wait until no T1 or release run is in progress on another branch; a running job could save an entry again.
3. `just ci-cache-purge`; check the list.
4. `just ci-cache-purge apply`. On exit 1, wait for the run that saved the entry and repeat. The purge is done when it exits 0.
5. `just ci-cache-usage` (second record).

State on 2026-12-26: one open PR (#1052, no caches). The rule keeps 7 entries, 1.9 GiB, all on `main`, and deletes 36 entries, 8.7 GiB, on ten branches. None of those branches exists on the remote any more. The list is made again at purge time.

### 9.6 Clean-up at PR close (D-035, ADR-004 #6233, AC-26, AC-27)

```yaml
name: PR cache clean
on:
  pull_request:
    types: [closed]
permissions: {}
jobs:
  pr-cache-clean:
    name: pr-cache-clean
    if: github.event.pull_request.head.repo.full_name == github.repository
    runs-on: ubuntu-latest
    timeout-minutes: 5
    permissions:
      actions: write        # list and delete caches
      contents: read        # checkout
      pull-requests: read   # list open PRs
    steps:
      - uses: actions/checkout@...            # same pin as t1-jobs.yml
        with:
          ref: ${{ github.event.pull_request.base.ref }}   # never PR code
          persist-credentials: false
      - uses: taiki-e/install-action@...      # same pin and just version as t1-provision
        with:
          tool: just@1.59.0
      - env:
          GH_TOKEN: ${{ github.token }}
          PR_NUMBER: ${{ github.event.pull_request.number }}
          PR_HEAD_REF: ${{ github.event.pull_request.head.ref }}
          PR_HEAD_REPO: ${{ github.event.pull_request.head.repo.full_name }}
        run: just ci-cache-pr-close
```

| Event | Token | Result |
|---|---|---|
| Same-repo PR closed, merged or not | `actions: write` for this job only | Entries of the PR are deleted |
| Fork PR closed | GitHub makes it read-only, whatever `permissions:` says | Job skipped. The PR has no Rust cache, because `t1-provision` saves none on `pull_request` |
| PR closed with a merge conflict | — | GitHub starts no run. Entries stay |

**What is deleted.** Entries whose ref is exactly `refs/pull/<n>/merge`, or `refs/heads/<head branch>` unless one of these holds: the head repository is not this one, the branch is `T1_MAIN`, or another open PR of this repository has the same head branch. The `ref` filter of the API is applied and the script compares the ref again. The branch name is URL-encoded in the request and escaped in the output. If PR `<n>` is open again, nothing is deleted. The script applies all of this itself and does not rely on the job's `if`.

**Open PRs: a complete list or nothing.** `gh pr list` returns 30 PRs by default, and a PR missing from the list would lose its protection. The script therefore reads `pulls?state=open&per_page=100` with `--paginate`. It then checks that the list is complete: with `<count>` PRs read, it requests `pulls?state=open&per_page=1&page=<count + 1>`, which must be empty. If that returns a PR, or any page fails or is not a list, it is exit 2 and nothing is deleted. A PR opened between the two requests also gives exit 2; run it again. The purge (9.5) uses the same function.

**Head repository missing (deleted fork).** GitHub then sends `head.repo` as `null`. The job's `if` is false, so the job is skipped. In the script, an empty `PR_HEAD_REPO` counts as another repository, not as a bad input: only `refs/pull/<n>/merge` can be deleted, never a branch ref. An open PR without a head repository protects its merge ref, but no branch.

**Exit codes.** 0 with `T1-GATE ci-cache-pr-close PASS pr=<n> deleted=<k> bytes=<b>`, also for `k` = 0; 1 if an entry of the PR is left after the second list; 2 for a bad input or a failed request.

**T1 is not affected.** The workflow is not in `t1-registry.json`, its check name does not start with `t1 /`, and it is not required. It does not use `t1-provision`, so neither the `openssl` nor the runner check applies, and the list of exempt jobs (D-033) stays as it is. `T1_MAIN` comes from `t1-runs.js`, so the main branch is still named in exactly four places (#6105).

**What can remain.** The conflict case above; a T1 run that is still going when the PR closes and saves afterwards; branches that never had a PR; on a fork PR, a model cache (only if `main` has none) or a cache that the fork's own workflow change saves. GitHub removes entries after 7 days without use. `just ci-cache-purge apply` can remove them by hand; nothing runs it on a schedule.

**Proof before merge (AC-26), on the K4 PR.** The recipe comes from the PR's base branch, and `main` does not have it yet. So, after the K4 results are recorded and the K5 stand-in main exists:

1. The K4 branch also adds a workflow `canary-cache-seed.yml` (`push` and `pull_request`) that saves a 1 KB cache. This gives one entry on `refs/heads/<K4 branch>` and one on `refs/pull/<n>/merge`.
2. Change the PR's base from `main` to the stand-in main.
3. Wait until the seed runs and the T1 run of the seed commit have ended; the T1 run ends by being cancelled, as K4 requires. A run still going could save an entry between the two lists or after the clean-up. Then list all caches, close the PR, wait for `pr-cache-clean`, list again.
4. Expected: the two seed entries are gone and nothing else is. The evidence cites the run.

If GitHub does not start the run, the proof moves to the first PR closed after merge (AC-26 allows this). The first PR to close with the recipe on `main` is this feature's own. Its merge is also the first proof of the merged case.

**Selftests** (`ci-cache.test.js`, through an extended `gh-stub.js` that serves caches in pages, open PRs and deletes, and can fail each call):
- PR close: branch and merge refs deleted; no caches gives exit 0; fork PR with head branch `main` deletes only its merge ref; head branch `main` in this repository; another open PR with the same head branch; a fork PR with the same branch name does not protect it; PR open again; a ref that only starts with the PR's ref is kept; branch names with `#`, `&` and a newline; missing or non-numeric PR number; head repository missing (empty `PR_HEAD_REPO`) with head branch `main` and with an ordinary branch: only the merge ref; an open PR with `head_repo` `null`; more than 100 open PRs with the one that shares the branch on the last page: its branch is kept; a truncated list of open PRs (30 or 100 rows, and the check request returns another): exit 2, no delete call; failed list, PR, check or delete call; 404 on delete; an entry left after deletion; more than 100 entries.
- Purge: without `apply` no delete call; keep and delete as in the rule, tags included; default branch other than `T1_MAIN`; a truncated list of open PRs and each failed read: exit 2, no delete call; a new entry in the second list gives exit 1.

### 9.7 Cache record (AC-28)

| Record | When | Where |
|---|---|---|
| Before purge | 9.5 step 1 | Delivery evidence |
| After purge | 9.5 step 5 | Delivery evidence |
| After merge | When both the merge push's T1 run on `main` and `pr-cache-clean` of the feature PR have finished | Comment on #1133; closes AC-28 |

Each record is the full output of `just ci-cache-usage` with date, SHA and the open PRs. It adds up the cache list. GitHub's own usage endpoint can be about 5 minutes old and is not used. In addition, run it right before the warm runs that AC-12 cites, so a cold result can be explained.

## 10. Commit order (SR-05, SR-06, SR-12)

Every pushed commit keeps registry, `needs`, matrices, fixtures and selftests in agreement.

1. Start from current `main`; #1130 and #1136 are in it (checked: `origin/main` 37413850).
2. **Commit P, caches:** C10 with its selftests. Then the purge (9.5).
3. Dry run (9.1).
4. **Commit A, Node only** (subject in section 8): C5, C6, the `ci-selftest` recipe, Node matrices, pins, provisioning default, registry, fixture. Its T1 run is the first use of the re-pinned recipes on Node 24, on x64 alone, so a red result has one cause.
5. **Commit B, output:** C3 and C4 with their selftests: `cache_builds`, `full_proof`, the duration line, the skipped-consumer message, column widths, and the `full-proof` output of the x64 `negative-proof` job. They work with or without the arm64 jobs: a missing build reads as `unknown`, a missing `full-proof` as `null`.
6. **Commit C, arm64:** C1, C2 (with the whole `save-if` rule), registry, `ci-pr.sh`, both fixtures extended by hand and labelled synthetic. Wait for a green full run.
7. **Commit D:** `gh-run-view-jobs.json` recaptured from that run. Wait for green. This is the base of all canaries.
8. Canaries K1, K2, K4 and K5, from D. K5 yields the real skipped run. The K4 PR closes last, against the stand-in main (9.6).
9. **Commit E:** only `scope-skip-run.json`, recaptured from K5.
10. `just ci-cache-usage`, then two or more warm runs on the final HEAD, then `just t1-evidence`.

The rebase merge (D-024) puts each commit on `main` separately. Reverting C to E removes arm64 and keeps the Node change and the cache workflow. It also brings back Rust cache saving on `canary/*` and fork PRs. The other way round, reverting A while arm64 stays, touches lines that C also edits (registry, fixture, aliased steps), so it needs conflicts resolved by hand.

**Repeating canaries (C-4).** #6105 applies as written. If any file under `scripts/ci/**`, `.github/**` or `justfile` differs between D and the merge candidate, the stand-in is rebuilt, the byte check redone, and every canary the file can affect is repeated; the evidence lists what was not repeated and why. The only exception is the captured skip fixture, which is why E holds nothing else. `gh-run-view-jobs.json` has no exemption, so it is recaptured before the canaries, not after. A later fix to the job graph goes back to step 6 and recaptures it again if the job set changed.

## 11. Outcomes at the user's entry points

| Entry point | How the outcome is met |
|---|---|
| Push a code change | 14 gating arm64 cells in `needs`; anything but `success` is red |
| Fork PR | Same `t1-jobs.yml`; unproven until a fork run exists |
| Docs-only push | Scope condition on every arm64 job; closed verdict table; K5 |
| Read a red required check | Verdict line and run summary say `failing: <suite>-arm64`; the check list names the Node cell |
| `just t1-evidence` | One row per arm64 cell; a bad gating cell is named; an unfinished run is still not evidence (6.1) |
| Merge without an arm64 runner | Required check missing or red; queued job visible in the PR's check list; evidence exit 1 (6.1) |
| Download reports | `-X64` and `-ARM64` artifacts |
| `just ci-selftest`, `just ci-pr` | Section 8 |
| `just t1-macos-status` | Reads registry legs 22 and 24 only. A record with other legs is not a valid pass and reads as `missing` |
| Close a PR | Its caches are deleted within minutes by `pr-cache-clean`; a fork PR has no Rust cache to delete (9.6) |
| `just ci-cache-usage`, `just ci-cache-purge [apply]` | Cache size and count per ref; the purge lists first and deletes only with `apply` (9.5) |
| `npm install` on Node < 22 | `engines.node` `>=22` in both packages; npm warns |
| README, client setup, changelog | Section 8; changelog through the subject of commit A |
| Devcontainer | Pin edited to 24; the human rebuilds it later, outside this feature (D-026) |

## 12. Integration Surface

| Integration point | Type / signature | Source |
|---|---|---|
| Job ids | `build-arm64`, `rust-test-arm64`, `infra-smoke-arm64`, `init-temp-home-arm64`, `node-wiring-local-arm64`, `parity-layer2-arm64`, `contract-arm64`, `negative-proof-arm64`, `node-hook-client-arm64`, `node-package-arm64`, `node-wiring-e2e-arm64` | `t1-jobs.yml`, `t1-registry.json` |
| Runner label | `ubuntu-22.04-arm` | `t1-jobs.yml`, registry `os` |
| Check names | `t1 / <id>` or `t1 / <id> (os=<os>, node=<node>)` | `JOB_RE` in `t1-runs.js` (unchanged) |
| Step anchors | `&<x64-id>-steps` / `*<x64-id>-steps` | `t1-jobs.yml` |
| Build output | `cache-hit` on `build` and `build-arm64`, from `steps.provision.outputs.rust-cache-hit` | `t1-jobs.yml`, `t1-provision` |
| Proof output | `full-proof` (`'true'`/`'false'`) on `negative-proof` and `negative-proof-arm64`, from `steps.scope.outputs.run` | `t1-jobs.yml` |
| `select`, `classifyJobs`, `runKind`, `manifestAgrees` | unchanged | `t1-runs.js` |
| `cacheStates(needs)` | `{cache: 'warm'\|'cold'\|'unknown', cache_builds: {[buildId]: same}}`, replaces `cacheState` | `t1-verdict.js` |
| `fullProof(needs)` | `true \| false \| null`, from the `full-proof` outputs (6.2) | `t1-verdict.js`, new |
| `t1-gates.json` | version 2, new fields `cache_builds` and `full_proof` (`true \| false \| null`) after `cache` | `t1-verdict.js`; read by `durationLine` |
| `durationLine({info, jobs, manifest})` | signature unchanged; text as in 6.2; constants `LIMIT_MIN = 15`, `LIMIT_FULL_PROOF_MIN = 20` | `t1-evidence.js` |
| `tools-check` markers | `T1-GATE tools-check ERROR` + `missing-tool openssl` (Linux CI only), `wrong-arch job=<id> expected=<list> found=<arch>`, `unknown-job <id>`; exit 2 | `tools-check.js` |
| Runner check inputs | env `GITHUB_JOB` (set by GitHub), `T1_GRAPH: 'true'` (workflow `env` of `t1-jobs.yml`), `t1-registry.json` | `t1-jobs.yml`, `tools-check.js` |
| `makeCaFixture()` | returns `{dir, ...}` or `null`; exists, unchanged | `packages/unimatrix/test/helpers/ca-fixture.js` |
| Artifacts | `t1-server-linux-X64\|ARM64`, `t1-rust-test-junit-X64\|ARM64`, `t1-infra-smoke-X64\|ARM64`, `latency-ubuntu-22.04-arm` | `t1-jobs.yml`, `t1-provision` |
| `ci-cache.js` | `node scripts/ci/ci-cache.js usage \| purge [apply] \| pr-close`; gates `ci-cache-usage`, `ci-cache-purge`, `ci-cache-pr-close` | new |
| `planPrClose({number, headRef, headRepo, repo, openPrs, main})` | pure; returns `{refs: string[], notes: string[]}`; empty `refs` if the PR is open again | `ci-cache.js` |
| `planPurge({caches, openPrs, repo, main})` | pure; returns `{keep: Cache[], drop: Cache[]}` | `ci-cache.js` |
| `Cache`, `OpenPr` | `{id: number, ref: string, key: string, size_in_bytes: number}`; `{number: number, head_ref: string, head_repo: string \| null}` | `ci-cache.js` |
| PR close inputs | env `PR_NUMBER`, `PR_HEAD_REF`, `PR_HEAD_REPO`, `GITHUB_REPOSITORY`, `GH_TOKEN` | `pr-cache-clean.yml` |
| Cache API | `GET repos/{owner}/{repo}/actions/caches?per_page=100[&ref=<encoded>]`, `DELETE repos/{owner}/{repo}/actions/caches/<id>`, `GET repos/{owner}/{repo}/pulls?state=open&per_page=100`; lists with `--paginate` | GitHub |
| macOS outputs | `started`, `n22_{node-hook-client,node-package,node-wiring-e2e,latency}`, `n24_{node-hook-client,node-package,node-wiring-e2e}` | `t1-macos.yml`; read by `t1-macos.js` |
| Client cell check | `CLIENT_JOBS` in `registry.test.js` gets the three `-arm64` ids, and the test fails if a listed id is not in the registry (otherwise the mode check skips them silently) | `registry.test.js` |

Error boundaries: a provisioning fault is exit 2 in the job; a test failure is exit 1; both make the job result non-success and the verdict red. A reader tool fault is exit 2 in `t1-evidence`, never a pass.

Selftests that must change: E-1, RR-14, `runKind`, V-6 (loop over every counted job), VC-01, VC-15, WG-02, WG-03, MW-20, MW-22, MW-25, and the macOS tests that name legs 18 and 20. New:
- the `tools-check` cases from section 5, with the three exempt jobs;
- `full_proof`: either `'true'`, both `'false'`, one missing, both missing;
- the duration line: 15 and 20 min limits, `OVER` for each, 17 min with and without the full proof, a manifest without the new fields, a negative time;
- `abandoned` as a gating result.

E-2, E-4, E-7, RR-08 and RR-47 stay as they are and guard the rule that D-028 keeps. E-7 and RR-08 set every `latency` cell to `failure`, so they cover the arm64 cell once the fixture has it.

## 13. Time and capacity

**Time (AC-12, D-030).** Five recent T1 runs, all warm, all with the full `negative-proof`, on x64 only with today's 36 cells (design review on #1133):

| Run | Start to verdict | `negative-proof` |
|---|---|---|
| 51884355999 | 14.6 min | 599 s |
| 51871090186 | 14.5 min | 580 s |
| 51872746272 | 14.4 min | 604 s |
| 51880744995 | 13.6 min | 579 s |
| 51879850840 | 13.6 min | 583 s |

- With the full proof, x64 alone leaves 5.4 to 6.4 min under the 20 min limit. Nine more cells add queueing, and the slower architecture sets the time.
- Run 51878165164 skipped the full proof and took about 9 min (build 3:03, infra-smoke 5:13), against a limit of 15.
- The full proof runs for any change listed in `negative-proof-paths.txt`: `.github/**`, `scripts/ci/**`, `justfile`, infra-001, and `lib`, `bin`, test helpers and `package.json` of `packages/unimatrix`. This PR changes several of these, so all its runs have the 20 min limit. No run of this PR shows the 15 min case; the first ordinary run after merge does.
- arm64 times are unknown until the dry run. A warm run over its limit fails AC-12 and goes to the human (H7). If arm64 is the slower side, `negative-proof-arm64` is the first thing to reconsider; dropping it would change D-002, so that is the human's decision too.

**Concurrency.** 31 jobs become ready right after `scope`, 28 today. The free plan runs 20 at once; in the run above Linux cells waited up to 88 s.

**Cache.** On 2026-12-26: 43 entries, 11.36 GB, limit 10 GB. A full x64 set is about 1.0 GiB; arm64 adds about 0.4 GiB. Six nan-031 canary branches held 5.6 GiB, 4.8 GiB of it Rust caches, which ADR-003 stops saving. After the purge about 1.9 GiB remain, all on `main` (9.5). Each open PR that misses the caches of `main` can add up to 1.4 GiB, so about five fit next to `main` and its arm64 cache. Records: 9.7 (SR-10). After merge, the push to `main` seeds the arm64 cache.

**Finding, not in scope.** The x64 `t1-dev` cache is a constant 120 MiB, against 355 for clippy. `rust-fmt` and `deny` use the same key and finish first, so they probably save a cache without compiled dependencies, and `rust-test` compiles cold in every run. Tracked separately in #1140, outside nan-032 (D-034).

## 14. Modularity (#6020)

The size limits cover `crates/**/*.rs`. No such file changes, so nothing is pushed over a limit and the size baseline is untouched.

| File | Now | After (estimate) |
|---|---|---|
| `t1-jobs.yml` | 560 | 700 (about 890 without aliases) |
| `t1-evidence.js`, `t1-verdict.js` | 124, 165 | under 190 each |
| `t1-macos.yml` | 157 | 125 |
| `ci-cache.js`, `pr-cache-clean.yml` | new | about 180, 45 |

`t1-jobs.yml` stays one file: a second reusable workflow would change check names (ADR-001).

## 15. Risk coverage

| Risk | Where |
|---|---|
| SR-01, SR-04, SR-05, SR-07 | 9.1, 10. "Trivial" is defined in the specification (D-023) |
| SR-02 | 6.1, K4 |
| SR-03 | 5 |
| SR-06, SR-12 | 10 |
| SR-08, SR-09, SR-19, SR-20 | 8 |
| SR-10, SR-11 | 6.2, 9.1, 9.4 to 9.7, 13 |
| SR-13 | 4, 5 (runner check) |
| SR-14 | K1, K2 and the repeat rule in 10 (C-4) |
| SR-15 | 6.1; accepted, wait or re-run (D-028) |
| SR-16 | 9.2 |
| SR-17 | 2, K2 |
| SR-18 | 9.3; accepted (D-032) |
