# nan-032 Implementation Brief — T1 linux-arm64 gating jobs; drop EOL Node 18/20

GH #1133. All paths are repository-relative.

**Delivery branches from current `main`, which contains #1130 and #1136 (D-021).** The design worktree base `0cf24de4` predates both and is not the delivery base. The PR is merged by **rebase** (D-024).

Design-review and post-sign-off decisions are in `DECISIONS.md` (D-001 to D-037). No decision is open.

## Source Documents

| Document | Path |
|----------|------|
| Scope | product/features/nan-032/SCOPE.md |
| Decision register (binding) | product/features/nan-032/DECISIONS.md |
| Scope Risk Assessment | product/features/nan-032/SCOPE-RISK-ASSESSMENT.md |
| Architecture | product/features/nan-032/architecture/ARCHITECTURE.md |
| ADR Index | product/features/nan-032/architecture/ADR-INDEX.md |
| Specification | product/features/nan-032/specification/SPECIFICATION.md |
| Risk Strategy | product/features/nan-032/RISK-TEST-STRATEGY.md |
| Alignment Report (predates D-023..D-037) | product/features/nan-032/ALIGNMENT-REPORT.md |
| Acceptance Map | product/features/nan-032/ACCEPTANCE-MAP.md |

## Goal

A PR that touches code cannot get a green `t1 / t1-verdict` unless the build, tests and local-mode suites pass on linux-arm64, and `just t1-evidence` lists each arm64 result separately. All T1 and macOS Node testing moves to Node 22 and 24, and the packages, user docs and devcontainer configuration follow. Docs-only PRs still skip T1. Actions caches of closed PRs stop taking space from `main` and open PRs (D-035).

## Component Map

| Component | Tier | Pseudocode | Test Plan |
|-----------|------|-----------|-----------|
| C1 T1 job graph | hard | pseudocode/t1-job-graph.md | test-plan/t1-job-graph.md |
| C2 Provisioning | hard | pseudocode/provisioning.md | test-plan/provisioning.md |
| C3 Evidence output | hard | pseudocode/evidence-output.md | test-plan/evidence-output.md |
| C4 Verdict | hard | pseudocode/verdict.md | test-plan/verdict.md |
| C5 macOS workflow | hard | pseudocode/macos-workflow.md | test-plan/macos-workflow.md |
| C6 Node floor | routine | pseudocode/node-floor.md | test-plan/node-floor.md |
| C7 Local entry points | routine | pseudocode/local-entry-points.md | test-plan/local-entry-points.md |
| C8 Selftests and fixtures | routine | pseudocode/selftests-fixtures.md | test-plan/selftests-fixtures.md |
| C9 Proof on real runners | hard | pseudocode/runner-proof.md | test-plan/runner-proof.md |
| C10 Cache clean-up | hard | pseudocode/cache-cleanup.md | test-plan/cache-cleanup.md |

### Cross-Cutting Artifacts (populated during Stage 3a)

| Artifact | Path | Consumed By |
|----------|------|-------------|
| Pseudocode Overview | pseudocode/OVERVIEW.md | Stage 3b (all agents), Gate 3a |
| Test Strategy + Integration Plan | test-plan/OVERVIEW.md | Stage 3c (tester), Gate 3a, Gate 3c |

## Resolved Decisions

| Decision | Resolution | Source | ADR (Unimatrix ID) |
|----------|------------|--------|--------------------|
| arm64 job shape | 11 gating `<id>-arm64` jobs, Node suites included, on `ubuntu-22.04-arm`; `steps` shared by whole-list YAML alias; `latency` stays one job id with a third `os` | D-002, D-027 | ADR-001 (#6221) |
| Runner architecture check | Every T1 job fails if `process.arch` is not the registry's for `GITHUB_JOB` | D-031 | ADR-001 (#6221) |
| Evidence rule | **Unchanged.** An unfinished run, even if only `latency` is, is not evidence: wait or re-run. `t1-runs.js` and `t1-main-status.js` do not change | D-028 | ADR-002 (#6215) withdrawn, do not implement; rule is nan-025 ADR-014 (#6228) |
| Rust cache saving | arm64 saves only `t1-release`; `canary/*` saves none; fork PRs save none and still restore from `main` | D-017, D-031, D-036 | ADR-003 (#6234) |
| Cache purge | Once, after commit P and before the dry run; keeps only `main` and open PRs; fails closed; no schedule | D-035 | — (ARCH 9.5) |
| Cache clean-up at PR close | `pull_request: closed` workflow, `actions: write` on that job only, base-branch code, fork PRs skipped; fork and merge-conflict closes excluded from AC-26; no `pull_request_target` | D-035, D-037 | ADR-004 (#6233) |
| Cache records | Before purge, after purge, after merge | D-035 | — (ARCH 9.7) |
| x64 `t1-dev` cache finding | Separate issue #1140 | D-034 | — |
| `openssl` check | Linux CI jobs that run `tools-check`; `scope`, `t1-verdict` and `macos-status` exempt | D-031, D-033 | nan-025 ADR-004 (#6232) |
| Warm run | Both builds warm | D-029 | nan-031 ADR-008 (#6229) |
| Time limit | 15 min; 20 min if the run executed the full `negative-proof`; over the limit fails AC-12 | D-030 | nan-031 ADR-008 (#6229) |
| T1 job graph | 45 cells, 33 job ids; Node 22/24; pins 24; Python before ORT on arm64 | D-002, D-008 | nan-025 ADR-004 (#6232) |
| Server artifact | One build and one artifact per architecture | ARCH 4 | nan-025 ADR-005 (#6209) |
| Rust caching | Save exceptions of ADR-003, clean-up of ADR-004 | ARCH 5 | nan-025 ADR-006 (#6235) |
| Gate 3c evidence | arm64 rows; both fixtures recaptured | ARCH 6 | nan-025 ADR-014 (#6228) |
| macOS | Legs 22 and 24, wiring suite on both; limits unchanged | D-013 | nan-031 ADR-001 (#6227) |
| `t1-main-status` | Rule unchanged | D-028 | nan-031 ADR-006 (#6225) |
| arm64 verdict | Gating arm64 failure fails `t1 / t1-verdict`; `latency` report-only | D-005, D-011 | — |
| Trigger | Existing `scope` gate unchanged | D-006 | — |
| Node 18/20 | Dropped; `engines >=22`; matrices `['22','24']`; pins `'24'`; `latency` stays `'22'` | D-008, D-009, D-012 | — |
| arm64 product defect | Separate blocking bugfix unless trivial (definition below); no quarantine | D-015, D-023 | — |
| No arm64 runner | Merge stays blocked; no fallback or bypass | D-019 | — |
| AC-20 and merge | Merge by rebase; AC-20 closes after merge | D-024 | — |
| Dry-run mechanics | Up to seven throwaway branches and one draft PR; after a fix repeat only affected suites | D-020, D-025 | — |
| Devcontainer | Pin edit in scope; rebuild is not part of this feature | D-018, D-026 | — |
| Fork-PR path | Unprovable before merge; gap accepted | D-032 | — |
| User docs | State Node >= 22 | D-014 | — |

## Files to Create/Modify

| File | Change | Component |
|------|--------|-----------|
| .github/workflows/t1-jobs.yml | 11 `-arm64` jobs, arm64 latency cell, Node matrices and pins, verdict `needs`, artifact names, `T1_GRAPH`, `full-proof` outputs | C1 |
| scripts/ci/t1-registry.json | arm64 cells, Node cells, pins, macOS legs 22/24 | C1, C5 |
| .github/actions/t1-provision/action.yml | Python before ORT on ARM64, artifact by arch, `save-if`, Node default 24 | C2 |
| scripts/ci/tools-check.js | `openssl` check (exempt: `scope`, `t1-verdict`, `macos-status`) and runner-architecture check | C2 |
| scripts/ci/t1-evidence.js | Duration line (limit by `full_proof`, cache per build), column width 62 | C3 |
| scripts/ci/t1-verdict.js | `cacheStates`, `fullProof`, per-build "consumers skipped", column width 24 | C4 |
| .github/workflows/t1-macos.yml | Remove legs 18/20, add `n22_node-wiring-e2e`, `started` reads `prov22` | C5 |
| scripts/ci/t1-macos-leg.sh | Same three suites for every version | C5 |
| packages/unimatrix/package.json, packages/unimatrix/opencode-plugin/package.json | `engines.node` `>=22` | C6 |
| README.md, docs/client-setup.md | Node >= 22; sample workflow version | C6 |
| .devcontainer/devcontainer.json | Node feature version 24 | C6 |
| packages/test-package-structure.js | Floor assertion and test name | C6 |
| packages/unimatrix/test/run-hook-client.js, packages/unimatrix/test/hook-client/run-hook-client.test.js, packages/unimatrix/test/hook-client/mcp-bridge.test.js, packages/unimatrix/test/check-zero-deps.js | Comments only | C6 |
| justfile | `ci-selftest`: `shopt -s failglob; node --test scripts/ci/test/*.test.js` | C7 |
| justfile | `ci-cache-usage`, `ci-cache-purge [apply]`, `ci-cache-pr-close` | C10 |
| .github/workflows/pr-cache-clean.yml | New: job `pr-cache-clean` | C10 |
| scripts/ci/ci-cache.js | New: usage, purge, PR close | C10 |
| scripts/ci/test/ci-cache.test.js | New: cases C-1 to C-12 (SPEC) and ARCH 9.6 list | C10 |
| scripts/ci/ci-pr.sh | Name the Linux architecture not run locally (`uname -m`) | C7 |
| scripts/ci/test/**, scripts/ci/test-support/gh-stub.js | New cases; stub serves paged caches, open PRs, deletes, failures; change E-1, RR-14, `runKind`, V-6, VC-01, VC-15, WG-02, WG-03, MW-20, MW-22, MW-25 and legs 18/20 tests | C8 |
| scripts/ci/test/fixtures/gh-run-view-jobs.json, scope-skip-run.json | Recaptured from real runs | C8 |

Selftests E-2, E-4, E-7, RR-08 and RR-47 stay unmodified; they guard the evidence rule. No Rust file and nothing under `packages/unimatrix/lib/` changes, apart from a trivial product fix.

## Data Structures

- **Cell**: `(id, os, node)` in `t1-registry.json`, schema version 2. New rows: mode `gating`, `os: "ubuntu-22.04-arm"`; `node` is `null` for build, rust-test, infra-smoke, contract; `"24"` for init-temp-home, node-wiring-local, parity-layer2, negative-proof; `"22"`/`"24"` for Node suites. Node-suite and latency arm64 cells carry `modes: ["local","remote"]`.
- **Job ids**: build-arm64, rust-test-arm64, infra-smoke-arm64, init-temp-home-arm64, node-wiring-local-arm64, parity-layer2-arm64, contract-arm64, negative-proof-arm64, node-hook-client-arm64, node-package-arm64, node-wiring-e2e-arm64. The six consumers `need` `[scope, build-arm64]`. 45 cells: 14 gating and 1 report-only arm64.
- **Check names**: `t1 / <id>` or `t1 / <id> (os=<os>, node=<node>)`. `JOB_RE` unchanged.
- **Artifacts**: `t1-server-linux-X64|ARM64`, `t1-rust-test-junit-X64|ARM64`, `t1-infra-smoke-X64|ARM64` (from `runner.arch`); `latency-${{ matrix.os }}` unchanged.
- **`t1-gates.json`** (version 2), new fields after `cache`:

```json
"cache": "cold",
"cache_builds": {"build": "warm", "build-arm64": "cold"},
"full_proof": true
```

`full_proof`: `true` if either `negative-proof` job ran the full proof, `false` if both did not, else `null`.

- **macOS outputs**: `started`, `n22_{node-hook-client,node-package,node-wiring-e2e,latency}`, `n24_{node-hook-client,node-package,node-wiring-e2e}`.

## Function Signatures

| Interface | Contract |
|-----------|----------|
| `cacheStates(needs)` (t1-verdict.js) | `{cache, cache_builds}`, each `warm`/`cold`/`unknown`; replaces `cacheState` |
| `fullProof(needs)` (t1-verdict.js) | New; `true \| false \| null` from the `full-proof` outputs |
| `durationLine({info, jobs, manifest})` (t1-evidence.js) | Signature unchanged; `LIMIT_MIN = 15`, `LIMIT_FULL_PROOF_MIN = 20`; 20 only for `full_proof: true`; ` OVER` above the applying limit; negative time prints `?`; exit code unchanged |
| `select`, `classifyJobs`, `runKind`, `manifestAgrees` | Unchanged |
| Build output | `cache-hit` on `build` and `build-arm64`, from `steps.provision.outputs.rust-cache-hit` |
| Proof output | `full-proof` on `negative-proof` and `negative-proof-arm64`, from `steps.scope.outputs.run` (the job's own `negative-proof-scope` step) |
| `tools-check` markers | `T1-GATE tools-check ERROR` + `wrong-arch job=<id> expected=<list> found=<arch>` \| `unknown-job <id>` \| `missing-tool openssl`; exit 2; first marker in that order, before version-drift |
| `tools-check` runner line | `runner job=<id> expected=<list> found=<arch>` |
| Check inputs | `GITHUB_JOB`, `T1_GRAPH: 'true'` (workflow `env` of t1-jobs.yml only), registry; architecture injected as a function argument in tests |
| `makeCaFixture()` | Existing, unchanged, packages/unimatrix/test/helpers/ca-fixture.js; `null` means unusable `openssl` |

Evidence line examples:

```
T1 14.6 min (limit 20, full negative-proof), cache warm (build warm, build-arm64 warm), attempt 1
T1 9.2 min (limit 15), cache cold (build warm, build-arm64 cold), attempt 1
```

Exit codes: `t1-evidence` 0 pass, 1 blocker, 2 tool error, 3 scope-skip.

### Cache clean-up (C10)

| Interface | Contract |
|-----------|----------|
| `just ci-cache-usage` | Read only; entries and bytes per ref, then `caches entries=<n> bytes=<b>` |
| `just ci-cache-purge` / `apply` | Lists `keep`/`delete`; `apply` deletes by id and lists again. Kept: `refs/heads/main`, head branch of an open same-repo PR, `refs/pull/<n>/merge` of any open PR. Failed read or default branch not `main`: exit 2, nothing deleted; entry left: exit 1. No workflow calls it |
| `just ci-cache-pr-close` | Env `GH_TOKEN`, `PR_NUMBER`, `PR_HEAD_REF`, `PR_HEAD_REPO`. Deletes exact refs `refs/pull/<n>/merge` and `refs/heads/<head branch>`; branch ref left out if other repo, `main`, or another open PR's head; nothing if the PR is open again. Exit 0 (also no caches; `T1-GATE ci-cache-pr-close PASS pr=<n> deleted=<k> bytes=<b>`), 1 entry left, 2 bad input or failed request |
| `pr-cache-clean.yml` | `pull_request: [closed]`, never `pull_request_target`; permissions none at workflow level; job: `actions: write`, `contents: read`, `pull-requests: read`; checkout base ref, no persisted credentials; skipped for forks; not in T1, registry or required checks; does not use `t1-provision` |

## Delivery Order

1. Branch from current `main`.
1a. **Commit P** (C10 with selftests), then the **purge** (ARCH 9.5): `ci-cache-usage`; wait until no T1 or release run is in progress on another branch; `ci-cache-purge`; check the list; `apply` until exit 0; `ci-cache-usage`. Not later: before its PR is open the delivery branch counts as having none.
2. **Dry run** (D-020, D-025, ARCH 9.1), branch `canary/nan-032-dryrun`, never merged: proves step aliases in a called workflow and the `GITHUB_JOB` value; records per-suite result, counts, duration, release cache size. After a fix repeat only affected suites and list what was not repeated. A non-trivial product defect stops the arm64 commits; the Node commit may proceed.
3. **Commit A**, Node only (C5, C6, `ci-selftest`, matrices, pins, registry, fixture). Green on x64 before arm64 joins.
4. **Commit B**: C3, C4 with selftests, and the `full-proof` output of the x64 `negative-proof` job.
5. **Commit C**: C1, C2, registry, `ci-pr.sh`, both fixtures hand-extended and labelled synthetic.
6. **Commit D**: full-run fixture recaptured; base of all canaries.
7. **Canaries** K1, K2, K4, K5 from D (ARCH 9.3); expected markers committed before each push. There is no K3. The K4 draft PR closes last, after the K5 stand-in main exists, and proves AC-26 (ARCH 9.6): seed workflow `canary-cache-seed.yml` saves one entry on the branch ref and one on the merge ref; PR base changed to the stand-in; list, close, wait for `pr-cache-clean`, list. Make the AC-24 cache check on K4 before closing. If GitHub starts no run, AC-26 is pending until the first PR closed after merge.
8. **Commit E**: only `scope-skip-run.json`, from K5.
9. `just ci-cache-usage`, then at least two warm full attempts on the final HEAD, then `just t1-evidence`.
10. After merge: check `main` for AC-20; once the merge push's T1 run and this PR's `pr-cache-clean` have finished, post the third cache record on #1133 (AC-28).

Branches: dry run, K1, K2, K4 and two for K5 (six; at most seven approved), plus one draft PR on K4, closed unmerged. All `canary/*`, deleted afterwards. Cache clean-up per branch: ARCH 9.4. If `.github/**`, `scripts/ci/**` or `justfile` changes after D, repeat affected canaries and list the rest with a reason.

**Merge and marker (AC-20, D-024).** Commit A, which changes `engines`, has exactly this subject; no other commit subject contains `!:`:

```
feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)
```

PR title (for readers only; rebase drops it): `feat!: require Node.js >= 22, drop Node 18 and 20; gate PRs on linux-arm64 (#1133)`. Merge with `gh pr merge --rebase`. Commits stay separate on `main`; reverting C to E keeps the Node change and the cache workflow but brings back Rust cache saving on `canary/*` and fork PRs; reverting A alone needs hand conflict resolution. AC-20 closes after merge by checking `main`.

## Constraints

- CI runs only through `just`; T1 workflow steps are checkout, `t1-provision`, recipes. `pr-cache-clean` installs only the pinned `just`.
- `t1 / t1-verdict` stays the only required check, same name.
- Registry, `needs`, matrices and fixtures agree in every commit that runs T1; every arm64 job carries the scope condition.
- Only whole `steps` lists are aliased; no merge keys. If GitHub rejects aliases, stop and return to ADR-001.
- arm64 jobs use the x64 job's `timeout-minutes`.
- `ubuntu-22.04-arm` keeps the glibc 2.35 baseline. New jobs keep `persist-credentials: false` and pinned action SHAs; T1 jobs stay read-only; `pr-cache-clean` is the only job with a write permission. No new `${{` inside `run:`.
- Quarantine applies to both architectures. No quarantine, skip or loosened assertion to reach green without a human register row.
- `packages/unimatrix/lib/hook-client/` has 75 bytes of budget left; no change there.
- Time limit: 15 min, or 20 min with the full `negative-proof`. This PR runs the full proof, so its limit is 20. Only full attempts count; never time canary runs; record every delivery-branch run. A warm run over its limit goes to the human.
- Record Actions cache size and entry count before the purge, after it, after merge, and right before the AC-12 runs; record evictions. The limit is 10 GB and 11.36 GB was stored.
- Deleted caches cannot be restored: a branch in work without an open PR runs cold once.

**Trivial product defect (D-023), all must hold:** root cause known with arm64 fail-then-pass runs of the same test; one shipped file, at most 10 added plus deleted lines; no behaviour change on x64, macOS or Windows; no dependency, `patches/`, build flag, `unsafe` or auth/trust/secret change; no test skipped, loosened or quarantined, and no ADR contradicted. Any doubt means not trivial. A trivial fix is its own commit with a register row.

## Dependencies

| Kind | Items |
|------|-------|
| External | GitHub-hosted `ubuntu-22.04-arm` runners; Actions cache (10 GB); Node 22 and 24; `actions/setup-python` (existing pin) |
| Prior work | #1130, #1136 (merged); nan-031 (#1080) |
| Callers | `t1.yml`, `t1-pr.yml` call `t1-jobs.yml`; `t1-macos.yml` shares `t1-provision` |
| Crates | None |

## NOT in Scope

- `release.yml`, T2, new macOS/Windows coverage.
- New remote suites on arm64 (#1066).
- A platform-support declaration or arch field in `platform-modes.js`.
- arm64 cells for arch-independent jobs, `scope`, `t1-verdict`.
- Changes to the scope classifier or allowlist.
- Real checks in `just contract`; a run-time Node version check.
- Per-arch quarantine; non-trivial product fixes.
- Any change to the evidence rule for unfinished runs (D-028).
- Rebuilding the devcontainer or checking a rebuilt one (D-026).
- Changes to `/uni-release` or `uni-git`.
- A recurring or scheduled cache purge; `pull_request_target`.
- The x64 `t1-dev` cache (#1140, D-034).

## Accepted Gaps

- Live fork-PR path is not shown before merge (D-032); state it in the merge recommendation.
- No rebuilt devcontainer is tested (D-026).
- A queued or cancelled arm64 `latency` cell delays evidence; verdict and merge are unaffected (D-028).
- The 15-minute case cannot be shown by this PR (it always runs the full proof).
- Caches can remain after a PR closes: merge conflict, a T1 run saving after the close, branches that never had a PR (`canary/*` are cleaned by hand, ARCH 9.4), model or changed-workflow caches on forks.

## Alignment Status

ALIGNMENT-REPORT.md was written before D-023 to D-037 and was not re-run, so the D-035 cache clean-up has had no alignment review. Its statements about the relaxed evidence rule, `reportOnlyTail`, K3 and open HD items are out of date.

| Variance | Subject | Outcome |
|----------|---------|---------|
| V-1 | Evidence rule relaxed | Declined; rule unchanged (D-028) |
| V-2 | Three additions beyond scope | Accepted, `openssl` exemption added (D-031, D-033, AC-24) |
| V-3 | AC-20, AC-21, fork path unproven at merge | D-024 (closes after merge), D-026 (rebuild out), D-032 (accepted) |
| V-4 | AC-02 met by separate job ids | Accepted (D-027) |
| V-5 | "Warm" means both builds | Accepted (D-029) |
| V-6 | Definition of "trivial" | Accepted (D-023) |

Warnings: W-1 time margin (D-030); W-2 proof work (D-025); W-3 ADR-001 wording (corrected, #6221); W-4 other features' ADRs (corrected: #6225, #6227, #6228, #6229, #6232, #6235); W-5 `product/v2/plans/cicd.md` out of date (uni-zero's file, outside nan-032).
