# nan-032 — T1 linux-arm64 test jobs; drop EOL Node 18/20

Decisions: `DECISIONS.md` (binding, D-001..D-037). Issue: GH #1133.

## Problem Statement

linux-arm64 is a supported local-mode platform, but T1 runs nothing on it. `ubuntu-22.04-arm` appears only in `release.yml`, on tag push. A change can merge and reach the tag without any arm64 test run. Current case: `hnsw_rs` 0.3.5 (#1099, PR #1130) merged on x64 evidence only and has never been tested on arm64; the last arm64 test run was v0.12.1 (2026-11-27).

T1 and the macOS workflow also still test Node 18 and 20, both EOL, and the packages declare `engines: >=18`.

Affected: every PR author, linux-arm64 users, and Gate 3c, which cites the T1 run.

## Target Capability

**PL-SHIP — Proven change delivery** (Unimatrix #6049, `goal:platform`) (D-016). This feature extends the required check to linux-arm64. PL-SHIP stays `delivery:partial`; its open `done_when` clauses belong to other features:

| Open `done_when` clause | Owner |
|---|---|
| Broken store migration or tool-schema contract fails a required check | nan-026 #1065 |
| Injected release failure publishes nothing | nan-028 #1067 |

## Goals

1. A codebase-touching PR cannot reach a green `t1 / t1-verdict` unless the arm64 gating suites (build, tests, local mode) pass (D-002, D-005, D-011). `latency` is not a gating suite.
2. arm64 jobs run the same `just` recipes as linux-x64.
3. `just t1-evidence` requires and lists each arm64 result separately (D-005).
4. Docs-only changes still skip T1, including arm64 (D-006).
5. T1 and the macOS workflow test only Node 22 and 24, the packages and user docs state `>=22`, and the devcontainer configuration pins Node 24 (D-008, D-014, D-018).
6. Actions caches of closed PRs no longer take space from `main` and open PRs, so T1 runs are more likely to be warm (D-035).

## Non-Goals

- `release.yml` and T2 (D-007). `release.yml` already uses Node 24.
- New macOS/Windows test coverage (D-007). Their Node version sets change only as D-008 requires; the macOS wiring suite moving from Node 20 to 22 is a replacement (D-013).
- New remote suites on arm64 (D-003, #1066). arm64 Node cells run the same local and remote suites that Linux cells run today.
- A platform-support declaration file, or an arch field in `packages/unimatrix/lib/platform-modes.js` (D-004).
- arm64 variants of `rust-fmt`, `rust-clippy`, `deny`, `toolchain-guard`, `size-ratchet`, `ci-selftest`, `inference-sites`, `node-audit` (D-002), or of `scope` and `t1-verdict`.
- Changes to the scope classifier or its allowlist (D-006).
- Giving `just contract` real checks. It stays `binary-verify` plus a no-op.
- A run-time Node version check in the client. None exists today; `engines` only makes npm warn.
- A per-arch quarantine, or any quarantine added to reach green (D-015).
- Fixing non-trivial product defects that arm64 exposes. Each gets its own bugfix, which blocks nan-032 (D-015). "Trivial" is defined in the specification: one shipped file, at most 10 changed lines, plus its other conditions (D-023).
- Rebuilding the devcontainer or checking a rebuilt one. The human does this as a follow-up (D-026).
- Any change to the evidence rule. A run that is unfinished, including one waiting only for arm64 `latency`, is not evidence: wait or re-run (D-028).
- The x64 `t1-dev` cache that probably holds no compiled dependencies (#1140, D-034). It stays a separate issue.
- A recurring or scheduled cache purge. The purge happens once; after that only PR close deletes caches (D-035).

## Background Research

Read at worktree HEAD `0cf24de4`. `origin/main` is two commits ahead (#1130 and its retro); neither touches workflows, but #1130 changes `Cargo.lock` and `scripts/ci/quarantine.json`. PR #1136 (HNSW unquarantine) has merged since.

### 1. T1 jobs against D-002

`t1-jobs.yml` has 22 job ids and 36 cells. All jobs match D-002; no job is missing from its lists except `scope` and `t1-verdict`, which are control jobs.

| Jobs | Today | arm64 |
|---|---|---|
| `build`, `rust-test`, `infra-smoke`, `init-temp-home`, `node-wiring-local`, `parity-layer2`, `contract`, `negative-proof` | `ubuntu-22.04`, one cell each | +8 cells |
| `node-hook-client`, `node-package` | `ubuntu-latest` (hook-client also `windows-latest`), Node 18/20/22/24 | +2 cells each (22, 24) |
| `node-wiring-e2e` | `ubuntu-latest`, `windows-latest`, Node 20/24 | +2 cells |
| `latency` | `ubuntu-latest`, `windows-latest`, Node 22, report-only | +1 cell |
| 8 arch-independent jobs, `scope`, `t1-verdict` | x64 | none |

Expected total: 36 - 6 (Node 18/20 cells of hook-client and package) + 15 = **45 cells**.

`contract` is not vacuous on arm64: `binary-verify` executes the binary, so a wrong-arch artifact fails there.

### 2. How results are aggregated

- **Verdict**: `t1-verdict.js` requires the workflow `needs` keys to equal the scope, gating and warn job ids in `scripts/ci/t1-registry.json` (else exit 2). `needs` reports one result per job id, so a failed matrix cell fails its job id but the verdict does not name the cell.
- **Evidence**: `t1-runs.js` `classifyJobs` maps run jobs to registry cells by `(id, os, node)`. A missing, duplicate or unmapped cell is a blocker. Names must match `t1 / <id>` or `t1 / <id> (os=…, node=…)`; a matrix job must therefore print both `os` and `node` (`node=null` is accepted). Neither script needs new logic for arm64, only registry entries, if names keep this form.
- **ci-selftest**: reads the same registry. `registry.test.js` maps any `ubuntu*` label to linux, so `ubuntu-22.04-arm` cells need `modes: ["local","remote"]`. Test E-1 requires `test/fixtures/gh-run-view-jobs.json` to hold exactly one job per registry cell.
- **Skip**: a job without the `needs.scope.outputs.code == 'true'` condition makes a docs-only run red.
- **Cache state**: `t1-verdict` reads `needs.build.outputs.cache-hit` only. An arm64 build is invisible to it if it has its own id, and ambiguous if `build` becomes a matrix.

### 3. x64 assumptions

| Item | State |
|---|---|
| Artifact `t1-server-linux-x64` | Hard-coded in `t1-jobs.yml` (upload) and `t1-provision/action.yml` (download). **Must change** |
| Artifacts `t1-rust-test-junit`, `t1-infra-smoke` | Fixed names; `upload-artifact` v4 rejects a second upload of the same name. **Must change** |
| `latency-${{ matrix.os }}` | Unique per label |
| Provision order | `ort-install` (needs `python3` and pip) runs before `setup-python`. `release.yml` sets up Python first on arm64 because the image does not guarantee pip (#1031). The published image list shows Python 3.10 and pip today. **Risk** |
| rust-cache | The pinned v2.9.3 adds OS and arch to the key. Safe |
| Model cache key | No arch, but the files are arch-independent and hash-locked. Safe |
| `install-ort-linux.sh`, `ort-requirements.txt` | Handles aarch64; two wheel hashes pinned; used on arm64 by `release.yml`. Safe |
| `just`, `cargo-nextest`, `cargo-deny` at the pinned versions | arm64 Linux builds exist in the pinned `install-action` manifests |
| `rustup`, `node`, `openssl`, `sqlite3`, `gh` | In the published arm64 image list |
| Container images | No T1 job uses one |
| Recipes and `scripts/ci/*.sh` | No arch branch. `wiring-e2e-local.test.js` already handles arm64 |
| `patches/anndists` | SIMD is x86-only; arm64 takes the scalar path, so float results may differ |

### 4. arm64 in `release.yml`

linux-arm64 is built, tested (`cargo test --release`, one retry), published to npm and pushed as a container. It runs only on tag push (`if: github.event_name != 'workflow_dispatch'`). In the v0.12.1 run, arm64 and x64 took the same time: build 4:21 against 4:28, test 10:38 against 11:11. The only arm64 test failure found in that log is `test_concurrent_first_boot_converges`, which T1 already quarantines (#757). The T1 suites `infra-smoke`, `init-temp-home`, `node-wiring-local`, `parity-layer2` and the Node client sets have no arm64 history.

### 5. T1 time

Run 51878165164 (x64): 9 min in total. `rust-test` 6:43, `build` 3:03, `infra-smoke` 5:13. The critical path is `build` then `infra-smoke`. The nan-031 budget is 15 minutes for a warm run.

macOS run 51880744905: legs 18, 20, 22 and 24 took 137, 139, 108 and 108 s. Leg 22 ran without the wiring suite; leg 24, with it, took the same time. Each leg stops itself at 270 s.

### 6. Node 18/20 references

| Place | Change |
|---|---|
| `packages/unimatrix/package.json`, `packages/unimatrix/opencode-plugin/package.json` | `engines` `>=18` to `>=22` |
| `t1-jobs.yml` | matrices of `node-hook-client`, `node-package`, `node-wiring-e2e`; nine `'20'` pins |
| `t1-provision/action.yml` | `node-version` default `'20'` |
| `t1-macos.yml` | legs 18 and 20, their outputs, `started` (reads `prov18`), two `'20'` pins, step-limit comment |
| `scripts/ci/t1-macos-leg.sh` | wiring suite runs on `20\|24` |
| `scripts/ci/t1-registry.json` | cells and macOS legs |
| `scripts/ci/test/` | `registry`, `macos`, `macos-leg`, `evidence` tests and the job fixture |
| `README.md:31`, `docs/client-setup.md:7` | "Node.js >= 18" |
| `docs/client-setup.md:363` | sample workflow uses Node 20 |
| `CHANGELOG.md` | no edit: `/uni-release` generates it from commits and does not read an `Unreleased` section (AC-20) |
| `.devcontainer/devcontainer.json:10` | Node feature has no version; the current container runs 18.20.8 |
| `packages/test-package-structure.js:107-110` | asserts `>=18`. Nothing runs this file, and its version checks are already stale (`0.6.2`) |
| `run-hook-client.js`, `run-hook-client.test.js`, `mcp-bridge.test.js`, `check-zero-deps.js` | comments only |

No installer or client code checks the Node version. `release.yml` (24) and `q9-windows-mcp-proof.yml` (22) need nothing.

**`ci-selftest` breaks on Node 24.** The recipe is `node --test scripts/ci/test/`. On Node 24.18.1 a directory argument fails with `MODULE_NOT_FOUND`: 1 test, 1 failure. With a shell-expanded file list (`scripts/ci/test/*.test.js`) all 362 tests pass on Node 24. A quoted glob does not work on Node 18, which is still the default in the current devcontainer. The `node-audit` checks pass on Node 24 locally. `init-temp-home`, `node-wiring-local`, `parity-layer2` and `negative-proof` have not been run on Node 24.

### 7. Binding ADRs whose text this changes

The architect has corrected these; current ids first: #6232 (was #6082; T1 job graph, runner labels, Node cells, default Node 20), #6209 (was #5986; one `build` job, artifact name), #6227 (was #6094; macOS Node versions and step limits), and #6229 (was #6077; the cache state covers both builds, D-029). #6078 (verdict contract) and #6071 (platform modes) hold unchanged.

## Proposed Approach

- **First delivery step (D-020, D-025)**: from a throwaway branch, run the existing recipes on `ubuntu-22.04-arm`, before building the job graph. The result sorts failures into provisioning faults, trivial fixes and product defects (D-015, D-023). After a fix, repeat only the affected suites. The proof work uses six throwaway branches (D-025 approves at most seven) and the K4 draft PR; none is merged.
- Branch delivery from current `main`, which contains #1130 and #1136, so arm64 tests the real HNSW suite (D-021). The design worktree base `0cf24de4` predates both and is not the delivery base.
- Merge by rebase, so the arm64 and Node changes can be reverted separately (D-024). Keep them in separate commits.
- Add arm64 to `t1-jobs.yml` on `ubuntu-22.04-arm`, static, with the same recipes, provisioning flags, scope condition and timeouts as the x64 job.
- Give every gating arm64 suite its own job id with an `-arm64` suffix, including `node-hook-client`, `node-package` and `node-wiring-e2e` (D-027). The verdict then names arm64 directly, x64 check names stay the same, arm64 consumers wait only for the arm64 build, and `build` outputs stay unambiguous. `latency` stays one job id with an added arm64 cell.
- Make the server artifact name depend on arch in both upload and download.
- In `t1-provision`, make Python available before `ort-install` on arm64.
- Add three guards (D-031, D-033): every T1 job checks that its runner has the architecture the registry expects; Linux CI jobs check for a working `openssl`, except `scope`, `t1-verdict` and `macos-status`; `canary/*` branches save no Rust cache. Fork PRs save none either and still restore from `main` (D-036).
- Change the registry, workflows, fixture and selftests in the same commit; a partial change is red by design.
- Apply D-008 across the places in Background 6 and give `ci-selftest` an explicit file list.
- On macOS leg 22, recheck the step limits with the wiring suite added (D-013). With legs 18 and 20 gone, the current limits add up to 16 of the 30 minutes, so there is room to raise them.
- Free cache space (D-035): purge once, before AC-12 is measured, every Actions cache whose ref is neither `main` nor the branch of an open PR; add a workflow that deletes a PR's caches when the PR closes. The architect designs its trigger and permissions.

## Acceptance Criteria

arm64 jobs
- **AC-01**: On a code change, T1 runs these on `ubuntu-22.04-arm`: `build`, `rust-test`, `infra-smoke`, `init-temp-home`, `node-wiring-local`, `parity-layer2`, `contract`, `negative-proof`. Each invokes the same `just` recipe as its x64 job, and all succeed on the delivery HEAD.
- **AC-02** (D-027): `node-hook-client-arm64`, `node-package-arm64` and `node-wiring-e2e-arm64` run on `ubuntu-22.04-arm` with Node 22 and 24, and `latency` has one `ubuntu-22.04-arm` cell. The gating cells succeed on the delivery HEAD. Registry cells list `modes: ["local","remote"]`.
- **AC-03**: No arch-independent job from D-002 has an arm64 cell.
- **AC-04**: Every arm64 consumer uses the binary built on arm64 in the same run. `binary-verify` passes in each, and the run holds separate x64 and arm64 server artifacts.
- **AC-05**: The rust-test and infra-smoke reports of both architectures can be downloaded from one run.
- **AC-06**: On arm64, `ort-install` runs with a Python that the provisioning action set up, not one assumed from the image.

Verdict, evidence, trigger
- **AC-07**: A real arm64-only failure on a canary branch makes `t1 / t1-verdict` fail while the x64 counterpart passes. Shown once for a Rust or binary-consumer job and once for an arm64 Node suite. The canary is never merged.
- **AC-08**: `ci-selftest` proves that removing any arm64 gating job from `needs`, or giving it a result other than `success`, makes the verdict non-zero.
- **AC-09**: `just t1-evidence` prints a separate row for every arm64 cell, identifiable as arm64. A missing or non-successful gating arm64 cell is a blocker that names the cell (selftest). On the delivery HEAD it exits 0 and cites the run.
- **AC-10**: A docs-only change skips every arm64 job, and the verdict is SCOPE-SKIP with exit 0. `t1-scope.sh`, `change-base.sh` and `noncode-paths.txt` are unchanged.
- **AC-11** (D-011, D-028): arm64 `latency` is report-only: its failure changes neither the verdict nor the evidence exit code. The evidence rule for unfinished runs is unchanged: `just t1-evidence` does not pass while any job, `latency` included, is unfinished.
- **AC-12** (D-029, D-030): A warm run finishes within 15 minutes, or within 20 minutes if it executes the full `negative-proof`, per the duration line of `just t1-evidence`. A run is warm only if both the x64 and the arm64 build are warm. A run over its ceiling fails this AC. The delivery branch changes `.github/**`, so its runs execute the full `negative-proof` and have the 20-minute ceiling.

Node
- **AC-13**: `engines.node` is `>=22` in `packages/unimatrix/package.json` and `packages/unimatrix/opencode-plugin/package.json`.
- **AC-14**: In `t1-jobs.yml`, `t1-macos.yml`, `t1-provision/action.yml` and `t1-registry.json`, no Node version other than 22 or 24 is set. The matrices of `node-hook-client`, `node-package` and `node-wiring-e2e` are `['22','24']`; single-version pins and the provisioning default are `'24'`. `latency` keeps the single version `'22'`, the recorded exception (D-012).
- **AC-15**: `just ci-selftest` runs on Node 24 with at least as many tests as before the change (362 at `0cf24de4`), all passing.
- **AC-16**: The macOS workflow runs legs 22 and 24 only, each with `node-hook-client`, `node-package` and `node-wiring-e2e`, plus `latency` on 22. `started` reads the first remaining leg. `just t1-macos-status` gives a valid result for the delivery HEAD, or `missing` if GitHub supplied no runner.
- **AC-17** (D-014): `README.md` and `docs/client-setup.md` state Node.js >= 22, and the sample workflow uses a supported version. No comment, test or assertion in `packages/` or `scripts/` still describes 18 or 20 as supported.
- **AC-20** (D-014, D-024): A commit on `main` from this feature has a subject with the `!:` marker that names the Node >= 22 floor and the drop of Node 18 and 20. `/uni-release` lists such subjects under Breaking Changes. The merge is by rebase, which keeps commit subjects and drops the PR title, so the marker must be on the commit. This AC closes after merge, by checking `main`.
- **AC-21** (D-018, D-026): `.devcontainer/devcontainer.json` pins the Node feature to version 24. This is a file check; no AC or delivery step needs a rebuilt devcontainer.
- **AC-22** (D-013): On macOS, the step limit of leg 22 is longer than the leg's own time limit, all step limits add up to less than the job's `timeout-minutes`, and the measured leg-22 time with `node-wiring-e2e` is recorded in the delivery evidence. If no macOS runner was supplied, the evidence says so.

Integrity
- **AC-18**: `t1-evidence` maps the delivery run to the registry with no missing, duplicate or unmapped cell. Every x64 and Windows job that existed before still runs, apart from the dropped Node versions.
- **AC-19** (D-015): No test is quarantined to make arm64 green, and none is skipped or loosened for that purpose without a row in `DECISIONS.md`.
- **AC-23** (D-020, D-025): The delivery evidence cites the arm64 dry run: run ID, commit, the result of each recipe, and what was done about each failure. The dry run predates the first commit of the arm64 job graph.
- **AC-24** (D-031, D-033): `ci-selftest` proves that a T1 job on a runner of the wrong architecture fails and names the mismatch, that a Linux CI job without a working `openssl` fails and names `openssl`, and that `scope`, `t1-verdict` and `macos-status` skip the `openssl` check. A run on a `canary/*` branch saves no Rust cache. A fork PR run saves none either and still restores from `main`; this is checked by reading the save rule (D-036, D-032).

Cache capacity (D-035)
- **AC-25**: Before the run that AC-12 cites, every Actions cache whose ref is neither `main` nor the branch of a PR open at that moment is deleted, once. The evidence holds the cache list before and after, the open PRs at that time, and the deleted entries. The list after contains no such ref, and no entry on `main` or an open PR's branch was deleted by the purge.
- **AC-26**: When a PR closes, merged or not, a workflow deletes that PR's caches. A PR with at least one cache shows this (the K4 draft PR may serve, D-025): its entries are listed before the close and gone after the workflow run, which the evidence cites. If GitHub cannot run the workflow before it is on `main`, the live proof is made on the first PR closed after merge. Fork PRs (read-only token) and PRs closed with a merge conflict (GitHub starts no run) are excluded; `pull_request_target` is not used (D-037).
- **AC-27**: The close workflow never deletes a cache of `main` or of another open PR's branch. Tests cover a fork PR whose head branch is named `main`, and a closed PR whose branch is also the head of another open PR. A PR without caches ends in success.
- **AC-28**: The evidence records total cache size and entry count three times: before the purge, after the purge, and after merge. The third record closes this AC after merge.

## Constraints

- CI runs only through `just`; workflow steps are checkout, `t1-provision`, then recipes.
- `t1 / t1-verdict` is the only required check on `main` (strict), and its name must not change.
- Registry, workflow `needs`, matrices and the evidence fixture must agree in every commit that runs T1.
- `ubuntu-22.04-arm` keeps the glibc 2.35 baseline of the release binaries.
- The PR changes `.github/**`, so it always runs full T1 including `negative-proof`.
- Quarantine entries apply to both architectures. Quarantining a test for arm64 also removes x64 coverage.
- `packages/unimatrix/lib/hook-client/` has 75 bytes of size budget left; this feature needs no change there.
- The delivery branch starts from current `main`, after #1130 and #1136 (D-021), and is merged by rebase (D-024).
- T1 runs on push, so a same-repo PR's caches sit under `refs/heads/<branch>`, not `refs/pull/<n>/merge`. Fork PRs run on `pull_request` and use the latter. The close workflow must match on the right ref (D-035).
- Deleting caches needs `actions: write`. nan-025 ADR-003 (#6080) keeps every T1 trigger read-only and rules out `pull_request_target`. The close workflow gets it only for same-repo PRs; fork PRs are excluded (D-036, D-037).

## Risks

- **Existing arm64 defects surface here.** `hnsw_rs` 0.3.5 and the local-mode suites have never run on arm64. A non-trivial product defect becomes a separate bugfix that blocks nan-032 (D-015). The dry run (D-020) shows this early.
- **No arm64 runner (D-019).** If GitHub assigns no arm64 runner, the job stays queued or ends `cancelled`, as happened on macOS (#6062). While it is queued, `t1 / t1-verdict` is not reported; if it is cancelled, the verdict is red. Either way merge stays blocked and `t1-evidence` cannot pass. There is no automatic bypass and no fallback to x64 results. Response: re-run; if that does not help, the human decides. In the two v0.12 release runs, arm64 jobs started within seconds.
- **Cache capacity (D-017, D-035).** The repository holds 11.36 GB of Actions caches (43 entries) against the 10 GB default limit. Only 2.02 GB (7 entries) belong to `main`; the rest belongs to ten branches, none with an open PR. The arm64 Rust caches add more, so GitHub may evict entries and both architectures may run cold more often, which threatens the time limits of AC-12: 15 minutes, or 20 with the full `negative-proof` (D-030). The purge and the close workflow reduce this risk but do not remove it: several open PRs can still fill the limit, and branches that never had a PR, such as `canary/*`, are not covered by the close workflow and need their caches deleted by hand.
- **The purge deletes caches others may use (D-035).** A branch in work without an open PR runs cold once. Deleted caches cannot be restored, only rebuilt.
- **Fork PRs (D-032).** The arm64 jobs cannot be shown on a live fork PR before merge. Fork PRs call the same `t1-jobs.yml` through `t1-pr.yml`. Accepted gap.
- **Timing-sensitive tests** (UDS deadlines, the 10,000-build seed-rate check) are tuned on x64.

## Open Questions

None. OQ-1 to OQ-5 are resolved by D-011 to D-015, OQ-6 by D-027 and OQ-7 by D-029.

## Tracking

GH Issue: #1133
