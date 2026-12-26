# nan-032 — Specification: T1 linux-arm64 gating jobs; drop EOL Node 18/20

GH #1133. Sources: `SCOPE.md` (approved), `DECISIONS.md` (binding, D-001..D-037), `SCOPE-RISK-ASSESSMENT.md` (SR-XX). `#NNNN` = Unimatrix entry. AC ids are SCOPE's.

The architecture is in `architecture/ARCHITECTURE.md` (cited as ARCH) and `ADR-INDEX.md`. All questions are decided (D-023 to D-037).

## Objective

A PR that touches code cannot get a green `t1 / t1-verdict` unless the build, tests and local-mode suites pass on linux-arm64. `just t1-evidence` lists each arm64 result separately. All T1 and macOS Node testing moves to Node 22 and 24, and the packages, user docs and devcontainer follow.

## Domain Models

| Term | Meaning |
|---|---|
| **Job id** | A key under `jobs:` in `t1-jobs.yml`. The verdict sees one result per job id |
| **Cell** | One executed job: `(id, os, node)`. Listed in `scripts/ci/t1-registry.json`; evidence sees cells |
| **arm64 cell** | A cell whose `os` is `ubuntu-22.04-arm` |
| **arm64 job** | A job id ending in `-arm64`. There are 11, all gating; the arm64 `latency` cell has no job id of its own |
| **Warm run** | A run in which both `build` and `build-arm64` had an exact Rust cache hit (D-029, #6229) |
| **Full-proof run** | A run in which `negative-proof` or `negative-proof-arm64` executed the full proof, as recorded in `full_proof` (D-030) |
| **Full attempt** | A run attempt that executed every job, not a re-run of some jobs |
| **Stand-in main** | A canary branch that differs from the feature tip only in the name of the main branch (#6105) |
| **x64 counterpart** | The cell with the same suite and Node version on the x64 Linux label |
| **Gating suite / cell** | Registry mode `gating`. Any result other than `success` is red |
| **Report-only** | Registry mode `report-only`; only `latency`. Its failure changes neither verdict nor evidence. While it is unfinished, the run is not evidence (D-028) |
| **Verdict** | `t1 / t1-verdict`, the only required check on `main` |
| **Evidence** | `just t1-evidence`: exit 0 pass, 1 blocker, 2 tool error, 3 scope-skip |
| **Delivery HEAD** | The commit proposed for merge. Any later commit needs a new citation (#6228) |
| **Dry run** | The D-020 run of the existing recipes on arm64 from a throwaway branch |
| **Canary** | A short-lived branch with one deliberate break, never merged (#6128) |
| **Purge** | The one-time deletion of every Actions cache whose ref belongs neither to `main` nor to an open PR (D-035) |
| **Close workflow** | `.github/workflows/pr-cache-clean.yml`, which deletes a PR's caches when the PR closes (#6233) |
| **Shipped file** | A file whose content reaches users: non-test code in `crates/`, files published by the npm packages, `patches/`, `Cargo.toml`, `Cargo.lock` |
| **Provisioning fault** | A failure fixed entirely in `.github/**`, `justfile` or `scripts/ci/**` |
| **Test fault** | A failure fixed entirely in test code |
| **Product defect** | A failure whose fix changes a shipped file |

Relationships: a job id has one or more cells. The registry, workflow `needs`, matrices and evidence fixture all describe the same set. A failed cell fails its job id, which fails the verdict.

### Failure classes and the definition of "trivial" (D-015, D-023, SR-07)

Every arm64 failure, in the dry run or later, gets exactly one class.

| Class | Handling |
|---|---|
| Provisioning fault | Fixed in nan-032 |
| Test fault, same assertion strength | Fixed in nan-032 |
| Test fault, where the fix skips a test or loosens an assertion, tolerance or deadline | Needs a **human** decision in `DECISIONS.md` first (AC-19, H4) |
| Product defect, trivial | Fixed in nan-032 as its own commit, with a register row |
| Product defect, not trivial | Separate bugfix; nan-032 is blocked until it merges |
| Unexplained or intermittent failure | Treated as not trivial until the cause is shown |

A product defect is **trivial** only if all of these hold:

1. The root cause is known, and cited arm64 runs show the same existing test failing before the fix and passing after it.
2. The fix changes one shipped file and at most 10 added plus deleted lines in it.
3. It changes no behaviour on x64, macOS or Windows: no change to the CLI, MCP tool schemas, config, wire format, stored data, or search and ranking results.
4. It touches no dependency version, `patches/`, build flag, `unsafe` code, or auth, trust or secret handling.
5. It needs no test skipped, loosened or quarantined, and contradicts no ADR.

If any condition is false or in doubt, the defect is not trivial. The register row names the defect, the file, the result for each condition and both run IDs.

## Functional Requirements

### arm64 jobs

- **FR-01**: On a code change, T1 runs these job ids on `ubuntu-22.04-arm`: `build-arm64`, `rust-test-arm64`, `infra-smoke-arm64`, `init-temp-home-arm64`, `node-wiring-local-arm64`, `parity-layer2-arm64`, `contract-arm64`, `negative-proof-arm64`. Each uses the step list, scope condition and `timeout-minutes` of its x64 job. The six consumers wait only for `build-arm64`. x64 job ids and check names do not change (#6221). (AC-01)
- **FR-02**: `node-hook-client-arm64`, `node-package-arm64` and `node-wiring-e2e-arm64` are separate gating job ids, each with cells for Node 22 and 24. `latency` stays one job id and gets one arm64 cell on Node 22. (AC-02, D-027)
- **FR-03**: The arch-independent jobs of D-002, `scope` and `t1-verdict` have no arm64 cell. T1 has 33 job ids and 45 cells, of which 14 gating and 1 report-only are arm64. (AC-03, AC-18)
- **FR-04**: The arm64 `build` uploads its own server artifact. Every arm64 consumer downloads that artifact from the same run and passes `binary-verify`. No consumer falls back to another architecture's artifact; a missing one is red. (AC-04, SR-13)
- **FR-05**: Every uploaded report of a job that runs on both architectures has a name that is unique in the run and shows the architecture. (AC-05)
- **FR-06**: On arm64, `t1-provision` sets up Python before `ort-install` runs, and `ort-install` uses that Python. (AC-06)
- **FR-07**: ARCH 5 lists every tool the arm64 jobs take from the runner image. If one is missing, the job fails and names it. For `openssl` this needs a new check, because the TLS suites skip themselves without it: on Linux in CI, `just tools-check` calls the suites' own helper `makeCaFixture()` and exits 2 with `missing-tool openssl` if no certificate can be made. The check covers T1 jobs on x64 and arm64. `scope`, `t1-verdict` and `macos-status` (in `t1-macos.yml`) are exempt, so a missing `openssl` cannot turn a docs-only PR red. (AC-24, D-031, D-033, SR-03, SR-16)
- **FR-30**: Every T1 job checks that it runs on the architecture the registry gives for its job id. `just tools-check` compares `process.arch` with the cells of `GITHUB_JOB`; a mismatch is exit 2 (`wrong-arch`). In `t1-jobs.yml`, which sets `T1_GRAPH: 'true'`, a missing or unregistered job id is exit 2 (`unknown-job`). Each run prints `runner job=<id> expected=<list> found=<arch>`. `latency` accepts both architectures. No job is exempt; `scope` and `t1-verdict` are checked too. The architecture lookup is by job id only, so it also reaches the `scope` job of `t1-macos.yml`. (AC-24, D-031, #6221)

### Verdict and evidence

- **FR-08**: Any arm64 gating result other than `success` while scope is `code=true` makes the verdict non-zero. This includes `failure`, `cancelled`, `skipped`, `abandoned` and values not known today. The check compares with `success`; it does not list bad values (#6114). (AC-08, SR-02)
- **FR-09**: `t1-evidence` prints one row per arm64 cell, with `arm64` or `ubuntu-22.04-arm` in the row. A missing, duplicate, unmapped or non-successful gating arm64 cell is a blocker that names the cell. (AC-09)
- **FR-10**: The verdict names the failing `-arm64` job id, so a reader of a red required check sees that arm64 failed and which suite. For the Node suites, the check list and `t1-evidence` name the Node version. (SR-17)
- **FR-11**: A failed arm64 `latency` cell changes neither the verdict nor the evidence exit code. (AC-11)
- **FR-12**: The evidence rule does not change (D-028). A run that is unfinished, also if only `latency` is, or that did not conclude with success is not evidence: wait or re-run. `t1-runs.js` and `t1-main-status.js` are not changed. (AC-11, SR-15)
- **FR-13**: No x64 result ever stands in for an arm64 gating result, and there is no automatic bypass when no arm64 runner is available (D-019).
- **FR-14**: A docs-only change skips every arm64 job and the verdict reads SCOPE-SKIP. The classifier files are unchanged. (AC-10)

### Node versions

- **FR-15**: Node 18 and 20 are removed from T1, the macOS workflow, provisioning and the registry. Matrices are `['22','24']`, single pins `'24'`, `latency` stays `'22'`. (AC-14, AC-16)
- **FR-16**: `engines.node` is `>=22` in both packages. (AC-13)
- **FR-17**: `just ci-selftest` runs every `*.test.js` under `scripts/ci/test/`. It fails if it finds none. It works on Node 24 and, until the devcontainer is rebuilt, on the current Node 18 container. (AC-15, SR-09, SR-20)
- **FR-18**: User docs, sample workflow, comments, tests and assertions no longer describe 18 or 20 as supported. (AC-17)
- **FR-19**: The Node feature in `.devcontainer/devcontainer.json` is pinned to 24. Rebuilding is not part of this feature. (AC-21, D-026)
- **FR-20**: Exactly one commit on `main` from this feature has a `!:` subject. It names the Node >= 22 floor and the drop of 18 and 20, so `/uni-release` lists it once, under Breaking Changes. (AC-20, D-024)
- **FR-21**: macOS leg 22 runs `node-wiring-e2e`, and its step limits are rechecked. (AC-16, AC-22)

### Delivery order and proof

- **FR-22**: The dry run comes before any change to the Node versions or the arm64 job graph. Only the cache tools and the purge precede it (ARCH 10, commit P). It runs all eight single-cell suites, the three Node suites on 22 and 24, and `latency`, on arm64. One suite's failure does not stop the others, apart from consumers of a failed build. After a fix, only the affected suites repeat: the one that failed and every suite that uses a changed file. The evidence lists what was not repeated and why. (AC-23, D-025, SR-01)
- **FR-23**: For each suite, the dry run records the run ID, commit, result, class of each failure, duration, executed and skipped test counts, and cache size. Timing- and float-sensitive suites run more than once; the test plan names them and the count. (SR-04, SR-10, SR-16)
- **FR-24**: Executed and skipped counts of each arm64 suite are compared with its x64 counterpart from the same commit, for the dry run and for the delivery HEAD. TLS cases must show as executed on arm64. Each difference is explained; an unexplained one blocks. In the dry run the x64 single pins are still Node 20, which can explain a difference. (SR-16)
- **FR-25**: The Node change runs in T1 on x64 alone before any arm64 job is added to the graph. The dry run comes earlier and already uses Node 24. A Node 24 failure there is classed only after the same recipe has run on x64 with Node 24, locally or in the T1 run of the Node commit. (SR-05)
- **FR-26**: The Node change and the arm64 change are separate commits and stay separate on `main`, because the PR is merged by rebase (D-024). Reverting the arm64 commits keeps the Node change and the close workflow, but also removes the save rules of FR-29 for `canary/*` and fork PRs; reverting the Node commit alone needs conflicts resolved by hand (ARCH 10). In each commit the registry, `needs`, matrices, fixture and selftests agree. (SR-06, SR-12)
- **FR-27**: Both run fixtures are recaptured from real runs when the job set changes (#6228): `gh-run-view-jobs.json` from a full run with the final job set, and `scope-skip-run.json` from a docs-only push on a branch cut from the stand-in main. SCOPE names only the first. The second is needed because a skip counts as proven only if every registry job is listed as skipped. Hand-written interim fixtures are labelled synthetic and are replaced before Gate 3c.
- **FR-32**: The full-run fixture is recaptured before the canaries, which all start from that commit. The skip fixture is recaptured from K5 afterwards, in a commit that holds nothing else. Only the skip fixture is exempt from the repeat rule of #6105.
- **FR-28**: `t1-gates.json` and the evidence line report the cache state of the run and of each build. The run is `unknown` if either build is unknown, otherwise `cold` if either is cold, otherwise `warm`. The line does not change the exit code. (SR-11, D-029)
- **FR-29**: On arm64 only the `t1-release` Rust cache is saved. `rust-test-arm64` restores but never saves. Branches named `canary/*` save no Rust cache on any architecture. (AC-24, D-031, SR-10, #6234) Fork PRs save no Rust cache either, because the close workflow has no write token for them; they still restore from `main`. (D-036)
- **FR-33**: The run records which time limit applies. Both `negative-proof` jobs pass on whether they ran the full proof, and `t1-verdict` writes `full_proof` to `t1-gates.json`: `true` if either did, `false` if both did not, otherwise `null`. The limit is 20 minutes for `true` and 15 for `false`, `null` or a missing field. (AC-12, D-030, #6229)
- **FR-34**: `t1-evidence.js` hard-codes `LIMIT_MIN = 15` today, so it would mark a permitted full-proof run of, say, 17 minutes as `OVER`. The duration line instead takes its limit from `full_proof` (constants 15 and 20) and prints it with the reason, for example `T1 14.6 min (limit 20, full negative-proof)`. An unknown value is shown as such. `OVER` is printed only above the limit that applies, and the exit code still does not change. (AC-12, ARCH 6.2)

### Cache capacity (D-035)

- **FR-35 Usage record**: `just ci-cache-usage` prints entries and bytes per ref and a total, computed from the cache list. It changes nothing. (AC-25, AC-28)
- **FR-36 Purge**: `just ci-cache-purge` lists every entry as `keep` or `delete` and deletes nothing. `just ci-cache-purge apply` deletes the `delete` entries by id and lists again. An entry is kept only if its ref is `refs/heads/main`, the head branch of an open PR from this repository, or `refs/pull/<n>/merge` of an open PR. A fork's branch name protects nothing. (AC-25)
- **FR-37 Purge fails closed**: if the cache list, the open PRs or the repository cannot be read, or the default branch is not `main`, it is exit 2 and nothing is deleted. If the second list still holds an entry to delete, it is exit 1. No workflow calls the purge. (AC-25)
- **FR-38 Close workflow**: when a PR from this repository closes, merged or not, `just ci-cache-pr-close` deletes the entries whose ref is exactly `refs/heads/<head branch>` or `refs/pull/<n>/merge`. The branch ref is left out if the head repository is another one, the branch is `main`, or another open PR of this repository has the same head branch. If the PR is open again, nothing is deleted. The script applies these rules itself and does not rely on the workflow's `if`. (AC-26, AC-27)
- **FR-39 Close results**: exit 0 also if the PR had no caches; 1 if one of its entries is left; 2 for bad input or a failed request. (AC-27)
- **FR-40 Close security**: the trigger is `pull_request` with `types: [closed]`, never `pull_request_target`. Only this job has `actions: write`; its other permissions are read-only, and it uses no secrets. It checks out the PR's base branch without stored credentials and never runs PR code. PR values reach the script through `env`, not inside `run:`. The job is skipped for fork PRs. It is outside T1, not required and not in the registry. (AC-26, #6233)

## Non-Functional Requirements

- **NFR-01 Time**: a warm T1 run finishes, start to verdict, within 15 minutes, or within 20 if it is a full-proof run (AC-12). At least two warm runs are measured on the final HEAD, and every delivery-branch run is recorded, not only the best. Only full attempts count, because a partial re-run resets the start time. Canary runs are never used for timing, because they save no Rust cache (#6234).
- **NFR-02 Cache**: total size and entry count are recorded before the purge, after it and after merge (AC-28), and once more right before the runs that AC-12 cites, so a cold result can be explained. The default limit is 10 GB; 11.36 GB was stored on 2026-12-26, of which about 2 GB belong to `main` (D-017, D-035). FR-29 limits the growth to about 0.4 GiB per set (ARCH 13). The dry run already saves only the `t1-release` cache. When the last run of a throwaway branch has finished, the caches of that branch, and only those, are deleted; the lists before and after are recorded (ARCH 9.4). For K4 the close workflow has already done this. If the token may not delete them, a human does.
- **NFR-03 Compatibility**: `ubuntu-22.04-arm` keeps the glibc 2.35 baseline. The required check name does not change.
- **NFR-04 Fail closed**: no arm64 gate passes with zero tests executed or with a missing prerequisite.
- **NFR-05 Security**: every new job keeps `persist-credentials: false` and pinned action SHAs. T1 jobs keep read-only permissions. The close workflow is the only job with a write permission (FR-40).

## Acceptance Criteria

SCOPE.md holds the full text; this table fixes how each is verified.

| AC | Criterion (short) | Verification |
|---|---|---|
| AC-01 | Eight single-cell suites run and pass on arm64 with the x64 recipes | `just t1-evidence` rows on the delivery HEAD; diff of `run:` lines, flags, condition and timeout against the x64 jobs; `found=arm64` in the runner line of all 8 jobs |
| AC-02 | Node suites have arm64 cells for 22 and 24, `latency` has one; `modes: ["local","remote"]` | Evidence rows for `node-hook-client-arm64`, `node-package-arm64`, `node-wiring-e2e-arm64` and the arm64 `latency` cell; `registry.test.js`, which also fails if a listed client job id is not in the registry; `found=arm64` in the 6 gating Node cells; TLS cases executed, not skipped |
| AC-03 | No arch-independent job has an arm64 cell | Registry and workflow inspection; evidence listing |
| AC-04 | arm64 consumers use the arm64 binary of the same run | `binary-verify` output in each consumer log; two server artifacts in the run's artifact list; the arm64 one is an aarch64 ELF |
| AC-05 | Both architectures' reports downloadable from one run | Download the rust-test and infra-smoke reports of both from the delivery run; each is non-empty |
| AC-06 | `ort-install` uses the provisioned Python on arm64 | arm64 job log: `setup-python` step before `ort-install`, and the interpreter path is the provisioned one |
| AC-07 | A real arm64-only failure turns the verdict red | Canaries K1 (`rust-test-arm64`) and K2 (`node-hook-client-arm64`, Node 22 only). Each records run ID, the red arm64 cell, the green x64 counterpart and the red verdict. Expected markers are committed before the push |
| AC-08 | Removing an arm64 gating job from `needs`, or a non-`success` result, makes the verdict non-zero | Selftest over every arm64 gating job, with `failure`, `cancelled`, `skipped`, `abandoned` and an unknown value. All 11 `-arm64` job ids are covered |
| AC-09 | Evidence lists arm64 cells separately and names a bad one | Selftest for missing and failed cells; `just t1-evidence` exits 0 on the delivery HEAD |
| AC-10 | Docs-only change skips arm64; verdict SCOPE-SKIP, exit 0 | `git diff` shows the three classifier files unchanged; scope-skip selftest; canary K5: a real skipped run against a stand-in main |
| AC-11 | arm64 `latency` is report-only; the rule for unfinished runs is unchanged | Existing selftests E-7 and RR-08, which cover the arm64 cell once the fixture holds it: a failed `latency` leaves verdict and evidence green. E-2, E-4 and RR-47 pass unmodified: an unfinished or unsuccessful run still blocks. Diff: `t1-runs.js` unchanged |
| AC-12 | Warm run within 15 minutes, or 20 with the full `negative-proof` | Duration line of `just t1-evidence` with both builds warm and no `OVER`, on at least two full attempts of the final HEAD. Selftests for `full_proof` (either true, both false, one missing, both missing) and for the line (`OVER` at each limit; 17 minutes with and without the full proof; a manifest without the new fields; a negative time) |
| AC-13 | `engines.node` is `>=22` in both packages | File check |
| AC-14 | Only Node 22 and 24 set; `latency` on 22. The matrices of the three `-arm64` Node jobs follow the same rule | Search of the four named files; `registry.test.js` |
| AC-15 | `ci-selftest` passes on Node 24 with no fewer tests | Test count from the T1 log. The floor is the higher of 362 and the count at the delivery base commit |
| AC-16 | macOS legs 22 and 24 only | `macos` selftests; `just t1-macos-status` on the delivery HEAD gives a valid result or `missing` |
| AC-17 | Docs and comments state the new floor | File check of the places in SCOPE Background 6, then a search of `packages/`, `scripts/`, `README.md` and `docs/` |
| AC-18 | Run maps to the registry; no earlier x64 or Windows job lost | `t1-evidence` exit 0 with 45 cells; cell list compared with that of the base commit |
| AC-19 | No quarantine, skip or loosening to reach green | Diff of `quarantine.json` and all test files against the delivery base; each skip or loosening has a register row decided by the human |
| AC-20 | A `!:` commit on `main` names the Node floor and the drop | Closes after merge; see below |
| AC-21 | Devcontainer pins Node 24 | File check only (D-026) |
| AC-22 | macOS leg-22 limits hold | Sum of step limits below `timeout-minutes`; leg-22 step limit above the leg's own limit; measured time, or a statement that no runner was supplied |
| AC-23 | Dry run cited | Run ID, commit, result per recipe and disposition per failure; suites not repeated after a fix, with the reason; run creation time earlier than the first job-graph commit |
| AC-24 | Wrong architecture and missing `openssl` fail by name; `scope`, `t1-verdict` and `macos-status` skip the `openssl` check; no Rust cache saved on `canary/*` | `tools-check` selftests T-1 to T-12; runner line in all 14 gating arm64 cells of the delivery run; the cache list of each canary K1, K2, K4 and K5 holds no Rust cache. The dry run predates the rule and saves the release cache, so it does not count here |
| AC-25 | One purge before the run AC-12 cites; `main` and open PRs untouched | Evidence holds the list before, the open PRs, the deleted entries and the list after. The list after has no ref outside `main` and open PRs, and no kept entry is among the deleted ones. `ci-cache` selftests C-9 to C-12 |
| AC-26 | A closed PR's caches are deleted | Live proof on the K4 draft PR (see below), citing the `pr-cache-clean` run. If GitHub starts no run, the proof moves to the first PR closed after merge, and AC-26 is reported as pending until then. The feature's own merge is the first proof of the merged case. Fork PRs and PRs closed with a merge conflict are excluded (D-037) |
| AC-27 | The close workflow never touches `main` or another open PR's branch | `ci-cache` selftests C-1 to C-8; inspection of the workflow against FR-40 |
| AC-28 | Cache size and entry count recorded three times | `just ci-cache-usage` output with date, SHA and open PRs: before the purge, after it, and after merge. The third is taken when the T1 run of the merge push on `main` and `pr-cache-clean` of this PR have both finished. It is posted on #1133 and **closes AC-28** |

**Note on AC-08**: with separate job ids, AC-08 is testable as SCOPE words it, for all 11 arm64 gating jobs. One limit remains: `needs` holds job ids, not cells, so removing a single Node cell from a matrix is seen only by `t1-evidence` (AC-09).

### `tools-check` selftest cases (AC-24, FR-07, FR-30)

| # | Case | Expected |
|---|---|---|
| T-1 | Architecture matches the registry | Pass; runner line printed |
| T-2 | x64 job on an arm64 machine, `scope` included | Exit 2, `wrong-arch` |
| T-3 | `-arm64` job on an x64 machine | Exit 2, `wrong-arch` |
| T-4 | `latency` on either architecture | Pass |
| T-5 | Job id missing or not in the registry | With `T1_GRAPH=true`: exit 2, `unknown-job`. Without it: not checked |
| T-6 | `openssl` missing, in any other job or without a job id | Exit 2, `missing-tool openssl` |
| T-7 | `openssl` fails at once | Exit 2, `missing-tool openssl` |
| T-8 | `openssl` fails only for `x509 -req` | Exit 2, `missing-tool openssl` |
| T-9 | `openssl` works | Pass; the helper's directory is removed |
| T-10 | No `CI`, or not Linux | `openssl` not checked |
| T-11 | `openssl` missing, job id `scope` or `t1-verdict` | Pass; `openssl` not checked |
| T-12 | `openssl` missing, job id `macos-status`, no `T1_GRAPH` | Pass; `openssl` not checked |

The architecture is passed in as a function argument, not through an environment variable. The real-run proof is the runner line in all 14 gating arm64 cells of the delivery run.

### `ci-cache` selftest cases (AC-25, AC-27)

| # | Command | Case | Expected |
|---|---|---|---|
| C-1 | Close | PR with entries on its branch and merge refs | Exactly those deleted, across more than 100 entries |
| C-2 | Close | PR without caches | Exit 0 |
| C-3 | Close | Fork PR with head branch `main` | `refs/heads/main` untouched |
| C-4 | Close | Head branch `main` in this repository | `refs/heads/main` untouched |
| C-5 | Close | Branch is also the head of another open PR | Branch entries kept; a fork PR with the same branch name does not protect them |
| C-6 | Close | PR is open again | Nothing deleted |
| C-7 | Close | Ref that only starts with the PR's ref; branch names with `#`, `&` or a newline | Only exact refs deleted; output escaped |
| C-8 | Close | Bad PR number; failed list, PR or delete call; 404 on delete; entry left afterwards | Exit 2; exit 2; treated as gone; exit 1 |
| C-9 | Purge | Without `apply` | No delete call |
| C-10 | Purge | Mixed refs, tags included | Kept and deleted as in FR-36 |
| C-11 | Purge | Default branch is not `main`, or any read fails | Exit 2, nothing deleted |
| C-12 | Purge | A new entry to delete in the second list | Exit 1 |

### Canaries (ARCH 9)

| Branch | Break | Proves |
|---|---|---|
| Dry run | None; today's recipes on arm64 | AC-23; that GitHub accepts step aliases in a workflow called through `workflow_call`; the value of `GITHUB_JOB` in a called workflow (FR-30) |
| K1 | Rust test that fails only on aarch64 | AC-07 |
| K2 | Hook-client test that fails only on arm64 with Node 22 | AC-07 |
| K4 | `build-arm64` with a runner label nothing can satisfy; draft PR, closed unmerged | FR-08, FR-13, D-019. While queued: the verdict is not reported, the merge is blocked, the PR's check list shows the queued job, and evidence is exit 1 with `T1 still running on HEAD (run <id>)`. That line does not name the job. After cancelling: the verdict is red and names `build-arm64`, and evidence is exit 1. Then the same PR proves AC-26 |
| K5, stand-in main | Only the main branch name | Base for the next row |
| K5, docs-only | Docs-only commit on a branch from the stand-in | AC-10; source of `scope-skip-run.json` |

That is six branches, all named `canary/*`, never merged and deleted afterwards. The human approved up to seven, and one draft PR (D-025). There is no K3: it would have proved the evidence change that D-028 declined.

**AC-26 on the K4 PR** (ARCH 9.6). The close workflow runs the recipe of the PR's base branch, and `main` does not have it before merge. After the K4 results are recorded and the K5 stand-in main exists:

1. A seed workflow on the K4 branch saves one small cache on the branch ref and one on the merge ref.
2. The PR's base is changed to the stand-in main.
3. All caches are listed, the PR is closed, `pr-cache-clean` runs, and all caches are listed again.
4. Expected: the entries of this PR are gone and nothing else is.

No extra branch or PR is needed. The Rust cache check of AC-24 on K4 is made before the close.

### AC-12 risk

This PR changes `.github/**`, so all its runs execute the full `negative-proof` and have the 20-minute limit. Five warm x64-only runs with the full proof took 13.6 to 14.6 minutes (ARCH 13), which leaves 5.4 to 6.4 minutes for arm64. These can use it up:

- arm64 may be slower than x64. Its times are unknown until the dry run.
- 31 jobs become ready at once against a limit of 20 concurrent jobs, so cells wait in the queue.
- A cache eviction makes a build cold; that run then does not count. The purge and the close workflow make this less likely but do not rule it out: several open PRs can still fill the limit.
- `rust-test-arm64` always compiles cold, also in a warm run. Above 12 minutes, saving its cache is the first thing to try (#6234).

A warm full attempt over its limit fails AC-12 and goes to the human (H7).

**The 15-minute case cannot be shown by this PR.** Selftests cover how the limit is chosen. The first ordinary warm run after merge shows the real time.

### Verifying AC-20 (SR-08, D-024)

The PR is merged by rebase. That keeps every commit subject and drops the PR title, so the marker must be on the commit that changes `engines`:

```
feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)
```

No other commit subject contains `!:`. `feat!:` matches only the Breaking Changes rule of `/uni-release`; `feat(ci)!:` would also match Features. The PR title is for readers only and is given in ARCH 8.

| Step | When | Check | Who |
|---|---|---|---|
| 1 | Gate 3c | The `engines` commit has exactly this subject; no other subject on the branch contains `!:` | Validator |
| 2 | Merge recommendation | Repeats step 1 and states `gh pr merge --rebase` | Delivery primary |
| 3 | After merge | `git log origin/main --format=%s` holds this subject once. **This closes AC-20** | Whoever completes the merge |

Until step 3, AC-20 is reported as "inputs verified, closes after merge", never as passed. The next release's changelog then lists the change; no AC waits for it.

## User Workflows

1. **PR author, code change**: pushes; the arm64 jobs run beside x64; the verdict is green only if both pass. On red, the author sees that arm64 failed and which suite.
2. **PR author, docs-only change**: no arm64 job runs; the required check is green and reads SCOPE-SKIP.
3. **Gate 3c validator**: runs `just t1-evidence` on HEAD and reads one row per arm64 cell. `just ci-pr` on an x64 machine is not arm64 evidence (SR-19).
4. **No arm64 runner**: the merge stays blocked, and the PR's check list shows the queued job. The author re-runs; if that does not help, the human decides (D-019).
5. **Fork contributor**: T1 runs through `t1-pr.yml`, which calls the same job graph. No live fork PR can show this before merge. The gap is accepted (D-032), and the merge recommendation states it (SR-18).
6. **Only arm64 `latency` unfinished or cancelled**: the verdict is green and the merge is not blocked, but `t1-evidence` is exit 1. Wait, or re-run the failed jobs; the gating results carry over (D-028).
7. **Package user on Node < 22**: npm warns about the engine. Nothing checks at run time.
8. **PR closed**: its caches are deleted within minutes. Some can remain: a PR closed with a merge conflict (GitHub starts no run), a T1 run that saves after the close, and branches that never had a PR. GitHub removes unused entries after 7 days.
9. **Maintainer**: `just ci-cache-usage` shows what fills the cache; `just ci-cache-purge` lists what would be deleted before `apply` deletes it.

## Constraints

- CI runs only through `just`. Workflow steps are checkout, `t1-provision`, then recipes.
- `t1 / t1-verdict` stays the only required check, under the same name.
- The registry, `needs`, matrices and fixture agree in every commit that runs T1.
- Quarantine entries apply to both architectures, so one for arm64 also removes x64 coverage.
- Delivery starts from a `main` that contains #1130 and #1136 (D-021).
- `packages/unimatrix/lib/hook-client/` has 75 bytes of size budget left; no change is planned there.
- If `.github/**`, `scripts/ci/**` or `justfile` changes after a canary or dry run, the proofs it can affect are repeated. Those not repeated are listed with a reason (#6128, SR-14).
- Proof work stays within D-025: at most seven throwaway branches and one draft PR.
- The PR is merged by rebase (D-024).
- Binding ADRs: #6221 (nan-032 ADR-001), #6234 (ADR-003), #6233 (ADR-004), and the corrected #6209, #6225, #6227, #6228, #6229, #6232 and #6235. nan-032 ADR-002 (#6215) is withdrawn and must not be implemented. #6078 and #6071 hold unchanged.
- The purge runs once, directly after the cache tools are committed and before the dry run. It first waits until no T1 or release run is in progress on another branch. Deleted caches cannot be restored, only rebuilt: a branch in work without an open PR runs cold once.
- The close workflow is not part of T1. nan-025 ADR-003 (#6080) holds: T1 triggers stay read-only.

## Dependencies

| Kind | Items |
|---|---|
| Workflows and actions | `t1-jobs.yml`, `t1-macos.yml`, `.github/actions/t1-provision`; `t1.yml` and `t1-pr.yml` call the job graph |
| CI scripts | `t1-registry.json`, `t1-verdict.js`, `t1-evidence.js`, `tools-check.js`, `t1-macos-leg.sh`, `ort-install.sh`, `binary-verify.sh`, `scripts/ci/test/` |
| Cache tools (new) | `.github/workflows/pr-cache-clean.yml`, `scripts/ci/ci-cache.js`, `justfile` recipes `ci-cache-*`, `scripts/ci/test/ci-cache.test.js` |
| Packages | `packages/unimatrix`, `packages/unimatrix/opencode-plugin` |
| External | GitHub-hosted `ubuntu-22.04-arm` runners; Actions cache (10 GB default); Node 22 and 24 |
| Prior work | #1130, #1136 (both merged); nan-031 (#1080) |
| Crates | None changed, apart from a trivial product fix |

## NOT in Scope

- `release.yml` and T2; new macOS or Windows coverage (D-007).
- New remote suites on arm64 (D-003, #1066).
- A platform-support declaration, or an arch field in `platform-modes.js` (D-004).
- arm64 cells for arch-independent jobs, `scope` or `t1-verdict`.
- Changes to the scope classifier or its allowlist (D-006).
- Real checks in `just contract`.
- A run-time Node version check.
- A per-arch quarantine, or any quarantine to reach green (D-015).
- Fixing non-trivial product defects.
- Changes to `/uni-release` or `uni-git`.
- Any change to the evidence rule for unfinished runs (D-028).
- A recurring or scheduled purge (D-035), and `pull_request_target`.
- The x64 `t1-dev` cache that probably holds no compiled dependencies (#1140, D-034).
- Rebuilding the devcontainer or checking a rebuilt one; the human does this later (D-026).

## Decisions from Design Review

HD-1 to HD-10, Q-1 and Q-2 are decided.

| Question | Decision | ID | Here |
|---|---|---|---|
| HD-1 "Trivial" | Definition accepted | D-023 | Failure classes |
| HD-2 AC-20 and merge | Closes after merge; merge by rebase | D-024 | FR-20, FR-26, AC-20 |
| HD-3 Proof work | Up to seven throwaway branches and one draft PR; after a fix, repeat only affected suites | D-025 | FR-22, Canaries |
| HD-4 Devcontainer rebuild | Not in nan-032; the pin edit stays | D-026 | FR-19, AC-21 |
| HD-5 Node suites | Separate `-arm64` job ids | D-027 | FR-02, AC-02 |
| HD-6 Evidence with unfinished `latency` | **Declined**; wait or re-run | D-028 | FR-12, AC-11 |
| HD-7 Warm run | Both builds must be warm | D-029 | FR-28, AC-12 |
| HD-8 Time limit | 15 minutes; 20 with the full `negative-proof` | D-030 | FR-33, FR-34, AC-12 |
| HD-9 Additions beyond SCOPE | Accepted; `scope`, `t1-verdict` and `macos-status` exempt from the `openssl` check | D-031, D-033 | FR-07, FR-29, FR-30, AC-24 |
| HD-10 Fork PRs | Gap accepted | D-032 | Workflow 5 |
| Cache capacity (after sign-off) | One purge, a close workflow, three records | D-035 | FR-35 to FR-40, AC-25 to AC-28 |
| Q-1 Fork PR Rust cache | Fork PRs save none; they still restore from `main` | D-036 | FR-29 |
| Q-2 AC-26 exceptions | Fork PRs and PRs closed with a merge conflict are excluded; no `pull_request_target` | D-037 | AC-26, FR-38, FR-40 |

FR-31 and canary K3 were removed with HD-6; their numbers are not reused.
