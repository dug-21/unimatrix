# nan-031 — T1 scope gate: T1 runs only what the change set and the supported platforms require

Decisions: `DECISIONS.md` (binding). AC-01..13 carry the issue's AC-1..13. AC-14..19 were added under D-003 and accepted in D-017. AC-20..22 come from D-022, D-023 and D-016/D-019; AC-23 from D-033.

## Problem Statement

T1 is the only required check on `main` (`t1 / t1-verdict`, strict). It is not usable today:

- It runs in full on every push, including changes that touch no codebase. 47 of 88 non-merge commits on `main` since 2026-10-01 touch only paths this scope classes as non-code.
- It runs local-mode (UDS) suites on macOS and Windows, where only the remote client is supported.
- It is red for reasons unrelated to the change: runner-image drift, missing macOS runners, a hung job, and timing-sensitive tests (#1092).

Affected: every PR author, and Gate 3c, which must cite a green T1 run.

## Target Capability

**PL-SHIP — Proven change delivery** (Unimatrix #6049, `goal:platform`). This feature keeps the required check usable and honest. PL-SHIP stays `delivery:partial` (D-021).

| `done_when` clause | Owner |
|---|---|
| Broken MCP response or install layout fails a required check | Proven by nan-025; re-proven here through the scope gate (AC-20) |
| Broken store migration or tool-schema contract fails a required check | nan-026 #1065 |
| Injected release failure publishes nothing | nan-028 #1067 |

## Goals

1. A change set that touches no codebase path runs no gate jobs, and the required check goes green with a recorded reason.
2. Any other change set, or one that cannot be classified, runs the full graph.
3. Each platform runs only the modes it supports, derived from one declaration shared with the client.
4. Every #1092 cause of red is resolved, or explicitly accepted by the human (D-003).
5. A code PR with a warm build cache completes T1 within 15 minutes (D-026).
6. `t1-evidence` never presents a scope-skip as a pass.
7. `main` is green, meaning its newest **full** (non-scope-skipped) run is green. A later docs-only push cannot mask a red code push (D-023).
8. macOS arm64 coverage never blocks or delays T1, and its absence is always visible (D-015, D-016, D-019).

## Non-Goals

- linux-arm64 build/test before the tag; moving the macOS/Windows remote matrix to T2 (nan-027 #1066, D-007).
- Per-gate path scoping for mixed change sets. Any code path runs everything (AC-02, AC-03).
- Extending Windows to the `package` and `opencode-plugin` sets. They are excluded on win32 today because they use Unix shapes (`run-hook-client.js`).
- Changing `release.yml`, `TIMEOUT_MS`, or the production vector index.
- Detecting runner-image drift on a schedule. Accepted gap, owned by nan-029 #1068 (D-027, cause C8).
- Fixing the `hnsw_rs` defect behind C6 in the product (#1099). This feature fixes only the test setup.
- Fixing drift between `.claude/skills/**` and the copies committed in `packages/unimatrix/skills/**` (see Background 1). Accepted gap, owned by nan-028 #1067 (D-035).
- Giving `compat-matrix` and `headless-smoke` a server binary in T1. They skip themselves in every T1 gate today. Accepted gap, owned by nan-026 #1065 (D-035).
- Paid larger arm64 macOS runners. Not now; revisit with nan-027 #1066 if Apple Silicon should gate releases (D-034).
- Preventing a PR from turning its own check green by editing CI machinery. Accepted residual risk; AC-23 makes such changes visible (D-033). No branch-protection change and no scheduled post-merge check.

## Background Research

### 1. Which non-code-looking paths are exercised by T1 or shipped

The issue's example allowlist (`product/**`, root and doc `*.md`) is too broad. These paths look like documentation or config but feed a gate:

| Path | Read by | Class |
|---|---|---|
| `product/test/infra-001/**` | `infra-smoke`, `negative-proof`, `toolchain-guard` (its Dockerfile) | **code** |
| Rest of `product/test/**` | No T1 reader found; contains scripts | **code** (fail-safe) |
| `README.md`, `CHANGELOG.md`, `.gemini/settings.json` | `packages/unimatrix/test/docs-grep.test.js` | **code** |
| `docs/client-setup.md` | `docs-grep`, `bridge-headless-root`, `headless-smoke` tests | **code** |
| `.claude/settings.json` | `dogfood-effect.test.js:66` | **code** |
| `Dockerfile` | `dockerfile_http_posture.rs`, `toolchain-guard` | **code** |
| `patches/**` | `[patch.crates-io]` in `Cargo.toml` | **code** |
| `.cargo/**`, `scripts/**` (not only `scripts/ci`) | build; `dogfood-effect` runs `scripts/dogfood-*.sh` | **code** |
| `packages/unimatrix/{skills,protocols}/**`, `packages/**/*.md` | shipped in npm; `init` tests copy the skills | **code** |
| `.claude/hooks/**` | No T1 reader found; executable | **code** (fail-safe) |
| `CLAUDE.md`, `.claude/{agents,protocols}/uni/**`, `.claude/rules/**`, `.claude/skills/uni-*/**` | **`one-method-guard` only** (inside the `ci-selftest` job) | non-code, but keep the guard |

Consequences:

- **`one-method-guard` exists to check these documents.** If a docs-only PR skips it, a retired command form can merge green and turn the *next* code PR red. It must still run on docs-only changes. It also scans `README.md` and `product/test/infra-001/USAGE-PROTOCOL.md`, which are classed as code.
- `.claude/skills/**` is copied into the npm package at release (`release.yml:239-246`), over the committed copies. No T1 gate tests that content; T1 tests the committed copies, and 6 of those 10 `SKILL.md` files currently differ. So skipping T1 for `.claude/skills/**` loses no coverage. The drift is a separate release concern (nan-028).

**Recommended non-code allowlist** (everything else is code):

```
product/features/**   product/research/**   product/workflow/**   product/goals/**
product/v2/**         product/growth/**     product/*.md
.claude/agents/**     .claude/protocols/**  .claude/skills/**     .claude/rules/**
.agents/skills/**     .opencode/agents/**   .collective/**        protocols/**   skills/**
docs/research/**      docs/testing/**       docs/workflows/**     docs/planning/**
CLAUDE.md             AGENTS.md
```

### 2. All-or-nothing or per-gate: all-or-nothing

- AC-02 and AC-03 already require the full graph for any code path.
- Per-gate scoping needs a dependency map per gate. The table above shows such maps are easy to get wrong, and an omission is a false green.
- `t1-verdict` stays simple: either every gate succeeded, or every gate was skipped for one recorded reason.
- `negative-proof` keeps its own narrower path scope. One change: it also runs when `event.before` is not an ancestor of `HEAD`. This only adds runs, never skips (D-030, confirmed by the human in D-043).

### 3. Diff base

Use the cumulative branch diff, never the last push.

| Event | Base | Reason |
|---|---|---|
| Push to a non-main branch (new, updated or force-pushed) | `git merge-base origin/main HEAD` | Sees every commit in the PR. A docs-only tip on a code branch still runs everything |
| Fork PR (`t1-pr.yml`) | same | `HEAD` is GitHub's PR merge commit, so the merge-base is the `main` commit it contains |
| Push to `main` | `event.before`, which must exist and be an ancestor of `HEAD` | A merge-base with itself would be empty |
| `workflow_dispatch` | none: run everything | Manual full-run escape hatch |
| Zero, missing or non-ancestor `before`; no merge-base; git error; **empty diff** | none: run everything | Fail-safe |

- **`event.before` on a branch would be a false green.** `t1.yml` also cancels in-progress branch runs, so a docs push could cancel the code run and then skip.
- **An empty diff must run everything.** "Every changed path is allowlisted" is trivially true for no paths. A branch pushed at `main`'s own SHA would otherwise attach a skip-green to that SHA.
- Use `--no-renames`, so moving a file out of `crates/` counts as code, and `-z`, so unusual filenames are not quoted.
- `negative-proof-scope.sh` already implements most of this, with fixture tests in `scripts/ci/test/scope.test.js`. Extract the shared base logic; do not write a second copy. One difference: that script treats an empty diff, and a dispatch on `main`, as "do not run".
- The scope job needs `fetch-depth: 0`. The fork path has not been observed in a real run.

**`main` concurrency.** All `main` pushes share one concurrency group, and GitHub keeps only the newest pending run. Run 47464149289 was cancelled with zero jobs one second after the next push. With scoping, a docs push could displace a waiting code run and then report green. Group `main` runs by SHA.

### 4. GitHub skip behaviour

- A job-level `if` on a matrix job skips it before the matrix expands, giving one job with an unexpanded name instead of one per cell. `t1-evidence` would then report unmapped and missing cells: safe, but unreadable. It needs explicit scope-skip handling.
- If the scope job itself fails, all gates are skipped. The verdict may pass only when `scope` succeeded **and** reported non-code **and** every gate was skipped.

### 5. Causes of red in #1092, mapped

| # | Cause | Evidence | Covered by |
|---|---|---|---|
| C1 | Windows image dropped `unzip` | 28 Windows failures; fix green on 6/6 gating cells in 2 runs | Carry-in: install-action v2.90.19 (AC-14) |
| C2 | macOS arm64 runners never assigned | 13 of 22 queued macOS jobs in run 51409301179; **11 of 11** in 51431426472 after 25-35 min; 4 of 11 on `main` (47882298522) | AC-15: one arm64 job that never blocks or delays T1 (D-015, D-016). The shortage itself remains; lost coverage is reported (AC-22) |
| C3 | Clock race in `state.test.js` | Job 158947896225; also Windows, 2026-11-26 | Carry-in: commit `0f96ff57` (AC-14) |
| C4 | UDS tests race the 40 ms deadline on macOS | Job 158959751486; #1051 | AC-09: suite no longer runs there |
| C5 | The same race on Linux | 10 exposed tests; took 11-23 ms on Ubuntu, reproduced locally with a 60 ms stall (#6066) | AC-16 |
| C6 | `rust-test`: `test_seed_filter_retains_terminal_active_head` | Failed 2 of 3 attempts on 51409301179; about 0.7% per run on branch and base; root cause in `hnsw_rs` (#6061). Sibling tests also failed under stress | AC-17 fixes the test setup (D-009). Test flakes: #1097. Product defect and `hnsw_rs` root cause: #1099 |
| C7 | A macOS job hung for 6 hours (**not in #1092**) | Run 47467633388, `node-hook-client` macOS Node 18: "exceeded the maximum execution time of 6h0m0s". It also held the next `main` run in the queue | AC-18 bounds it; no job sets `timeout-minutes` today. Cause: #1098, time-boxed identification, then fix or accept (D-025) |
| C8 | Runner-image drift goes unseen between pushes | No T1 run between 12-07 and 12-23 | **Accepted gap** (D-027), owned by nan-029 #1068 |

On C7: output stopped after `index-decoration.test.js`. The next file in order is `index.test.js`, which covers the supported remote client. That is an inference from log order; the hanging test is not identified. Removing UDS suites may therefore not fix it.

### 6. Is AC-12 (≤15 min) reachable?

**Yes with a warm build cache, once macOS no longer blocks (D-015).** Times are minutes from run start to the last Linux gate. `t1-verdict` finishes 0.2-0.4 min later.

| Condition | Runs | Linux gates finish |
|---|---|---|
| `negative-proof` is a no-op, warm build | 47464759830, 47470029065 | 7.5, 8.7 |
| `negative-proof` runs, warm build | 47461009835, 46787332102, 46785089425, 46783151084, 47882298522, 51446647277 | 11.7-12.8 |
| `negative-proof` runs, slow build (about 390 s against about 150-210 s) | 47463927702, 51431426472 | **16.3, 16.3** |

- **Windows** finishes by 1.9 min when healthy.
- **macOS** finishes by 2.4-3.5 min when runners are available. On 12-07 it took 25.3 min, and on 12-23 35.1 min with no job started.
- **Remote-only suites barely change this.** The delay is queueing, not execution, and all 11 macOS jobs (10 gating) still contain remote suites. At the 17.6% arm64 loss rate sampled in #1092, 10 independent jobs would all get runners about 14% of the time; one job, 82%. Losses cluster, so treat these as rough.
- **Evidence only (D-013):** run 51446647277 on the #1092 branch passed 46/46 in 13.2 min, with `negative-proof` and with macOS on `macos-26-intel`. It carried both carry-ins but still ran the UDS suites on macOS. It shows the graph can be green within budget when macOS gets runners. It does not change D-004: macOS stays on arm64.
- All gating macOS work totals 8.3-9.4 min of job time, so it fits in **one** job that runs every Node version in sequence, with no loss of coverage.
- The slow-build case misses the budget with no macOS involved. These are the runs D-026 calls cold-cache; that a cache miss caused the slow build is inferred from the build time, not read from the cache log.
- `negative-proof` takes about 9.5 min and runs on any change to `packages/unimatrix/lib/**`, `scripts/ci/**` or `.github/**`, so it will run on this feature's own PR.
- The scope job adds its own provisioning time ahead of every gate. Not measured.

### 7. Platform modes

- 97 Node test files: 37 hook-client, 53 top-level, 7 OpenCode plugin.
- **Local by dependency:** `transport-uds`, `parity-uds-framing`, `parity-uds-sync-stdout`, four `parity-layer2*`, `wiring-e2e-local`, `pkg-binary-copy`. `compat-matrix` and `headless-smoke` use the real server binary, so they are local under the issue's definition.
- **Mixed:** 10 files hold both remote and local cases, guarded per case by `linuxLocal` (for example `init-integration`, `launcher-hook`, `shim`). A file-level mode alone cannot describe them. Skipping whole files would repeat the #5971 mistake, where shared wiring lost all non-Linux coverage.
- Requiring `transport-uds` does not prove a suite is local: `index.test.js` and `index-decoration.test.js` load it without opening a socket.
- The Linux-only rule is hard-coded in at least `bin/unimatrix.js:272`, `lib/init.js:522` and `test/helpers/linux-local.js`.

### 8. What "non-blocking" has to mean (D-015)

- `warn` still blocks here: `t1-verdict` and `t1-evidence` both require `success` from `warn` jobs.
- `report-only` is not enough. `t1-evidence` refuses to cite a run until every job finishes, so an unassigned macOS job would hold Gate 3c for 25-35 min.
- It is unproven that a run concludes `success` when a `continue-on-error` job never gets a runner, and `t1-evidence` requires that conclusion.
- An unassigned job cannot report on itself, and `t1-verdict` finishes before its outcome is known. The "missing" report must come from something that runs after the macOS job ends, without holding the verdict or evidence.

**Paid runners (D-020, closed by D-034).** Not adopted now. The job is non-gating by design, so T1 does not need them.

## Proposed Approach

1. **Scope job.** `just t1-scope` classifies the change set against an allowlist file in `scripts/ci/`. It logs the base, the reason and the deciding paths, and emits `code=true|false`. It then runs `one-method-guard` in every case.
2. **Gates.** Every other job, including `latency`, needs `scope` and runs only when `code == 'true'`. `scope` joins the registry and the verdict's `needs`.
3. **Verdict.** Passes on all-success, or on a proven scope-skip recorded in `t1-gates.json`. Anything else fails.
4. **Evidence.** A scope-skipped run gets its own marker and its own exit code, defined by the amended nan-025 ADR-010 #6078 (D-024). `t1-evidence` re-runs the classifier locally, and protocols accept the scope-skip result only when that also says non-code.
5. **Platform declaration.** One zero-dependency module in `packages/unimatrix/lib/` maps platform to modes. The client guards and test helpers read it. The workflow matrix stays static, and `ci-selftest` checks the registry against the declaration.
6. **Suite modes.** Each test file declares `local` or `remote`; the runner selects by mode, and the audit set rejects undeclared or mis-declared files. Mixed files are `remote` and keep per-case guards driven by the declaration.
7. **macOS.** One `macos-latest` (arm64, D-004) job runs the remote sets on every Node version, plus the `latency` measurement. Neither `t1-verdict` nor `t1-evidence` waits for it. Whether it lives in its own workflow or evidence learns to ignore it is a design choice.
8. **Reliability.** Apply both carry-ins, control the clock in UDS success-path tests, fix the vector-search test setup, and add job timeouts.

## Acceptance Criteria

Every AC is proven before merge; none has a post-merge or pending part (D-040, D-041). "Stand-in main" is a never-merged branch that carries the feature and differs only in the name of the main branch, so real skips and real push scoping can run before merge. ARCHITECTURE §14 has the steps and the limits of each proof.

- **AC-01:** A docs/protocol/skill-only PR runs no T1 gate jobs; `t1 / t1-verdict` succeeds with a recorded scope-skip reason; the PR is mergeable. *Proof:* fixtures; a real docs, protocol and skill change on top of the stand-in main runs only scope and verdict and is green with the reason; a draft PR from it to the real `main` passes `gh pr checks --required`.
- **AC-02:** Any change touching a codebase path runs the full T1 graph (as re-scoped by AC-09). Exception: if `one-method-guard` finds a violation, the scope job fails, no gates run and `t1-verdict` is red until it is fixed (D-031).
- **AC-03:** A mixed docs and code change runs the full graph. This includes a docs-only tip commit on a branch that contains code changes.
- **AC-04:** An unclassifiable diff runs the full graph. Covers every fail-safe row in Background 3, including the empty diff. *Proof:* one fixture per row; on GitHub, full runs for a new branch with a zero `before`, a branch pushed at the stand-in main's own SHA (empty diff), and a manual dispatch.
- **AC-05:** `just t1-evidence` reports a scope-skipped run with a distinct marker and exit code (nan-025 ADR-010 #6078, D-024). Gate 3c cannot cite a scope-skipped run for a code change. *Proof:* `t1-evidence` on the real skipped run gives the scope-skip marker and exit code, and that run is captured as the fixture; on a skipped push to the stand-in main it fails and points to `t1-main-status`; fixtures cover a code HEAD citing a skip and a base mismatch.
- **AC-06:** `t1-verdict` fails on any gate skipped for a reason other than non-code scope, including a failed scope job.
- **AC-07:** Classifier logic is covered by `ci-selftest`, extending the existing fixtures. Every "code" path in Background 1 is asserted as code.
- **AC-08:** A push to `main` follows the same scoping, and a later push cannot displace a pending `main` run. *Proof:* fixtures with `refs/heads/main`; on the stand-in main, a docs-only push is scoped from the real `event.before`, and of three separate pushes (one code push that breaks a cheap gate, then two docs-only pushes while it runs), both docs-only runs finish as green skips before the code run ends red, and none is cancelled. If the code run ends first, the proof is repeated.
- **AC-09:** No `local`-mode suite runs on a macOS or Windows runner; a deliberately mis-declared UDS suite fails the audit set.
- **AC-10:** Every Node test file declares a mode; an undeclared file fails `ci-selftest` or the audit set.
- **AC-11:** The client's local-mode refusal and CI's platform matrix derive from the same declaration; a test fails if they diverge.
- **AC-12:** On a code PR with a warm build cache, T1 takes ≤15 min from run start to `t1-verdict` completion, measured and cited in Gate 3c. Cold-cache runs are recorded separately (D-026).
- **AC-13:** #1051 is closed as not applicable (done 2026-12-23).

Added under D-003 and at scope review:

- **AC-14:** Both carry-ins are applied, and all gating Windows cells are green on image `20261213.340.1` or later.
- **AC-15:** All macOS T1 work, including `latency`, runs in one arm64 job: remote set only, every Node version the macOS cells use today (D-016). It follows the scope gate. If it is queued, unassigned, cancelled or failed, neither `t1-verdict` nor `t1-evidence` waits for it or fails because of it.
- **AC-16:** No UDS success-path test depends on the real 40 ms deadline. Timeout tests keep the real constant.
- **AC-17:** The `pipeline_e2e` tests that depend on a specific vector-search hit (including those in #1097) either assert in setup that each expected seed is reachable, or pass ≥1,000 stress repetitions each (D-018). If setup rebuilds the fixture to reach a seed, a check fails when the loss rate is well above the ~0.7% baseline, so rebuilding cannot hide a regression (D-036).
- **AC-18:** Every T1 job has an explicit timeout, so a hung test fails in minutes and its log names the file.
- **AC-19:** `one-method-guard` runs on docs-only changes, and a violation turns `t1-verdict` red. *Proof:* guard fixtures; a violation canary; a docs-only commit with a retired form on top of the stand-in main runs no gate and is red, naming file and line.
- **AC-20:** Canary branches with a broken MCP response and with a broken install layout each turn `t1-verdict` red through the scope gate (D-022).
- **AC-21:** The state of `main` is read from its newest full run. With a red code push followed by a docs-only push, `main` is reported red (D-023). *Proof:* fixtures for red code then docs, untested code then docs, and every reader state; on the stand-in main, `t1-main-status` passes over a skipped run to the earlier green full run, and reports red after a deliberately broken code push followed by a docs-only push. The real `main` is never broken for this.
- **AC-22:** A macOS job that was skipped, unassigned or cancelled is reported in a run summary as missing, never as passed (D-016). On a docs-only change it reads `missing (not required: non-code change)` (D-028). Each outcome is recorded in a form from which nan-029 can compute a completion rate and flag lapses (D-019, #1068). *Proof:* fixtures per state; a canary whose macOS job never gets a runner is reported missing; the real docs-only run on the stand-in main records `missing` with the non-code reason.
- **AC-23:** When a change touches `.github/**`, `scripts/ci/**` or `justfile`, `t1-evidence` prints a "CI machinery changed" line, and the merge recommendation calls it out (D-033).

## Constraints

- `t1 / t1-verdict` is the only required check and must always report. A workflow-level `paths-ignore` is not acceptable.
- Job steps are `run: just <recipe>`, with no `${{` inside `run:`. Exit codes follow nan-025 ADR-010 #6078 (0 pass/warn, 1 fail, 2 error), plus the scope-skip code D-024 adds.
- Workflow `needs`, `t1-registry.json` and the evidence fixture must change together. nan-025 ADR-014 #6103 requires the fixture to be captured from a real run.
- `check-test-count.js` fails if a file's test count drops, so moving cases between files needs a justified baseline update.
- The client stays zero-dependency and within its size gate.
- Affected nan-025 ADRs, amended: #6064 → #6082 (runner labels, D-008), #6015 → #6078 (verdict, scope-skip exit code), #6048 → #6103 (evidence), #6022 → #6080 (triggers and concurrency), #6047 → #6081 (shared base logic).
- Process text in the six files listed in ARCHITECTURE §5 (protocol, skill, agent and USAGE-PROTOCOL files) must change. The full text there is approved as written (D-032, D-033, D-042) and lands in the same change as the code.
- This feature's own PR touches T1 machinery, so it always runs the full graph plus `negative-proof`. The skip path is therefore proven on the stand-in main (ARCHITECTURE §14).
- Coverage tracking (D-019) and image drift (D-027) are recorded on #1068 (nan-029).
- Open branches get the fix only after updating from `main`.

## Follow-up Validation (not ACs)

These observations need the code on the real `main`. They gate neither the merge nor closing #1080, which closes on merge as normal (D-040, D-041).

- The first full T1 run on `main` is green, and `just t1-main-status` exits 0 there (D-006, Goal 7).
- The first docs-only push to `main` is skipped, and `t1-main-status` passes over it.
- The first real docs-only PR merges on a skipped run.
- Overlapping pushes to `main` all finishing.
- The first fork PR runs through `t1-pr.yml`.
- `t1-macos.yml` can be dispatched manually, which GitHub offers only once the file is on the default branch.

## Open Questions

None. The paid arm64 runner decision left over from scoping (D-020) is closed: not now (D-034). Closed questions:

| # | Closed by | Outcome |
|---|---|---|
| OQ-1 | D-017 | AC-14..19 accepted, AC-15 and AC-17 as amended |
| OQ-2 | D-015, D-016 (replace D-005) | One arm64 job, non-blocking from delivery |
| OQ-3 | D-009, D-018, D-025 | Fix the test setup; root cause tracked in #1099 |
| OQ-4 | D-026 | 15 min applies to warm-cache runs; cold-cache recorded separately |
| OQ-5 | D-010 | No conflict: the guard is a step in the scope job |
| OQ-6 | D-027 | Gap accepted; recorded on #1068 |
| OQ-7 | D-024 | Distinct exit code and marker. Protocol text edits approved in D-032 and D-042 |
| OQ-8 | D-011 | Accepted: these files are code |

## Tracking

GH Issue: #1080. Carries in #1092 (closed). Follow-ups: #1098 (C7 hang), #1099 (C6 product defect). Related: #1097 (C6 test flakes), #1065, #1066, #1067, #1068, #1084.
