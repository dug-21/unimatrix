# nan-031 Implementation Brief: T1 scope gate

GH Issue: https://github.com/dug-21/unimatrix/issues/1080

## Source Documents

| Document | Path |
|----------|------|
| Scope | product/features/nan-031/SCOPE.md |
| Decision Register (binding) | product/features/nan-031/DECISIONS.md |
| Scope Risk Assessment | product/features/nan-031/SCOPE-RISK-ASSESSMENT.md |
| Architecture | product/features/nan-031/architecture/ARCHITECTURE.md |
| ADR Index | product/features/nan-031/architecture/ADR-INDEX.md |
| Specification | product/features/nan-031/specification/SPECIFICATION.md |
| Risk Strategy | product/features/nan-031/RISK-TEST-STRATEGY.md |
| Alignment Report | product/features/nan-031/ALIGNMENT-REPORT.md |
| Acceptance Map | product/features/nan-031/ACCEPTANCE-MAP.md |
| nan-025 ADR Index (amended) | product/features/nan-025/architecture/ADR-INDEX.md |

## Goal

Make T1, the only required check on `main` (`t1 / t1-verdict`), run only what the change set and the supported platforms require. A non-code change goes green with a recorded reason and no gate jobs; any other change, or one that cannot be classified, runs the full graph. The #1092 causes of red are resolved or explicitly accepted, and neither a scope-skip nor missing macOS coverage reads as a pass.

## Acceptance Criteria

Text from SCOPE.md. Every AC is proven before merge; none has a part left for later (D-040, D-041). Proof and limits per AC are in ACCEPTANCE-MAP.md. "Stand-in main" is under Stand-in Main below.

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

## Component Map

| Component | Tier | Pseudocode | Test Plan |
|-----------|------|-----------|-----------|
| C1 scope-classifier | hard | pseudocode/scope-classifier.md | test-plan/scope-classifier.md |
| C2 workflow-graph | hard | pseudocode/workflow-graph.md | test-plan/workflow-graph.md |
| C3 verdict-contract | hard | pseudocode/verdict-contract.md | test-plan/verdict-contract.md |
| C4 run-readers | hard | pseudocode/run-readers.md | test-plan/run-readers.md |
| C5 macos-workflow | hard | pseudocode/macos-workflow.md | test-plan/macos-workflow.md |
| C6 provisioning | hard | pseudocode/provisioning.md | test-plan/provisioning.md |
| C7 platform-declaration | hard | pseudocode/platform-declaration.md | test-plan/platform-declaration.md |
| C8 suite-modes-runner | hard | pseudocode/suite-modes-runner.md | test-plan/suite-modes-runner.md |
| C9 uds-test-clock | routine | pseudocode/uds-test-clock.md | test-plan/uds-test-clock.md |
| C10 pipeline-e2e-setup | routine | pseudocode/pipeline-e2e-setup.md | test-plan/pipeline-e2e-setup.md |
| C11 state-test-carry-in | routine | pseudocode/state-test-carry-in.md | test-plan/state-test-carry-in.md |

### Cross-Cutting Artifacts (populated during Stage 3a)

| Artifact | Path | Consumed By |
|----------|------|-------------|
| Pseudocode Overview | pseudocode/OVERVIEW.md | Stage 3b (all agents), Gate 3a |
| Test Strategy + Integration Plan | test-plan/OVERVIEW.md | Stage 3c (tester), Gate 3a, Gate 3c |

### Build Order (ARCHITECTURE section 3)

C2, C3, `t1-registry.json` and the evidence fixture have **one owner**.

1. C6 without the prune (install-action pin first, then the cache output), C11, C9, C10, C7: independent.
2. `t1-runs.js` (C4) first, as a pure move of `select` and `classifyJobs` plus `T1_MAIN`, because the C1 fixtures, C3 and C5 read it. Then C1, then the C6 prune (needs `change-base.sh` and `noncode-paths.txt`) and C8 (needs C7).
3. C2 + C3 + C5 as one change, so workflow `needs` and the registry never disagree. The test that pins the four `main` places lands here.
4. The rest of C4, including `runKind` and `t1-main-status`. Ships in the same PR as the gate (FR-23).
5. Push, capture the full-run evidence fixture from the real run, commit it, push again.

**Do not push between steps 2 and 3.** Until step 3 moves `one-method-guard` to the scope job, it runs in `ci-selftest` after the prune has deleted files it reads, and it exits 2.

## Delivery Instructions (binding)

1. **Commit `product/features/nan-025/architecture/ADR-INDEX.md` with the nan-031 design artifacts.** It carries the amended ADR IDs and is modified, not yet committed.
2. **Run the Stand-in Main steps before merge** and record run IDs with expected and observed markers in `testing/canary-evidence.md`. #1080 closes on merge as normal.
3. **The CI machinery checklist item lands in this same PR.** A delivery primary that loaded `uni-zero-delivery` from `main` will not see it. This feature's merge recommendation must still include the call-out (run the `git diff` in Process File Edits).
4. **For the validator:** AC-23's recommendation call-out is checked by the existing merge checklist. It is not a Gate 3c item. Gate 3c verifies the `CI machinery` line and the consumer text.
5. Post to #1068 the macOS record format from ARCHITECTURE section 2. D-019 and D-027 are already in its body.

## Design-Review and Sign-off Decisions (D-028 to D-043)

| ID | Outcome | Effect on delivery | AC |
|----|---------|--------------------|----|
| D-028 | Docs-only macOS wording stays `missing (not required: non-code change)`; no separate state | Outcome table row 4 | AC-22 |
| D-029 | Reversed by D-041 | None | none |
| D-030 | `negative-proof` also runs on a non-ancestor `before`; adds runs only. Confirmed by D-043 | Shared base logic | AC-07 |
| D-031 | A guard violation on a code change runs no gates; verdict red. Narrows AC-02 | Verdict and guard wiring as built | AC-02, AC-19 |
| D-032 | Process text in six files approved (ARCHITECTURE section 5), same change as the code. Exit 3 accepted only for no-code changes; macOS reported, never waited for; macOS failure still appears in the merge recommendation. The `uni-zero-delivery` "no skipped required jobs" edit is critical | Six-file edit; wording approved as written (D-042) | AC-05, AC-15 |
| D-033 | Residual accepted: a PR can turn its own check green. `t1-evidence` prints a `CI machinery` line and the merge recommendation calls it out. No branch-protection change, no scheduled post-merge check | `ci-machinery.sh`, `machineryLine`, two new `uni-zero-delivery` lines | AC-23 |
| D-034 | No paid arm64 runners now; revisit with nan-027 (#1066) | None | AC-15 |
| D-035 | `compat-matrix`/`headless-smoke` gap to #1065; skill-copy drift to #1067. Recorded on both; no new issues | None | none |
| D-036 | Loss-rate check added: 10,000 builds per rebuilt fixture, fails at 200 (2.0%); 2-point fixtures never rebuilt | `tests/pipeline_seed_rate.rs` | AC-17 |
| D-037 | Sign-off: D-008 source re-cited to D-004, D-011 to SCOPE Background 1. Substance unchanged | None | none |
| D-038 | 5 builds in total (initial + 4 rebuilds) | Rebuild loop limit | AC-17 |
| D-039 | This brief inlines AC and process-file edit text; code lists stay in ARCHITECTURE/SCOPE (pointers below) | None | all |
| D-040 | ACs are development and test criteria, proven before merge. Proposed merge-checklist edits rejected | Those lines are not touched | all |
| D-041 | Reverses D-029: no AC has a later part; later observations are non-gating follow-up validation; #1080 closes on merge | Stand-in main proofs | AC-01, 04, 05, 08, 19, 21, 22, 23 |
| D-042 | D-032/D-033 six-file wording approved as written, including `just t1-macos-status` at `uni-bugfix-protocol.md:347` | Copy the text exactly | AC-05, AC-15, AC-23 |
| D-043 | D-030 confirmed | None | AC-07 |

### Code lists (exact pointers, D-039)

| List | Location |
|---|---|
| Non-code allowlist | SCOPE.md Background 1, "Recommended non-code allowlist" |
| `CODE_ROOTS`, allowlist file format | ARCHITECTURE section 4 |
| `ALWAYS_CODE` | ARCHITECTURE section 5, "CI machinery line", and section 11 |
| Suite-mode exceptions and expected `local` files | ARCHITECTURE section 7 |
| Vector fixtures and build limits, job timeouts | ARCHITECTURE section 8 |
| macOS outcome table and step limits | ARCHITECTURE section 2 |

## Resolved Decisions

Register entries are in DECISIONS.md. ADRs live in Unimatrix.

| Decision | Resolution | Source | ADR (Unimatrix ID) |
|----------|-----------|--------|--------------------|
| macOS isolation | Own workflow `t1-macos.yml`: one arm64 job plus always-run reporter; never part of the T1 run | D-004, D-015, D-016, D-028, D-034 | ADR-001 (#6094) |
| Scope gating | All-or-nothing; fail-safe allowlist over the cumulative diff; CI machinery always code; no override; guard runs in the scope job | AC-01..08, D-010, D-031 | ADR-002 (#6101) |
| Allowlist decay | Gate jobs delete allowlisted files first; exit 2 and delete nothing if the list matches a file under `CODE_ROOTS` | SR-06 | ADR-003 (#6099) |
| Platform support | `lib/platform-modes.js` drives client refusals, test guards and CI cell check; `shim-entry.js` stays literal, parity-tested | AC-11 | ADR-004 (#6071) |
| Suite modes | Each Node test file declares `local` or `remote`; audit with reasoned exception table | AC-09, AC-10 | ADR-005 (#6072) |
| State of `main` | `just t1-main-status`: newest full run, no fallback, no untested code after it | D-023 | ADR-006 (#6088) |
| Hung tests | 180 s per file, optional suite deadline, `timeout-minutes` at most 30 on every job | AC-18 | ADR-007 (#6086) |
| Warm or cold | Warm only on exact rust-cache key hit in `build` | D-026 | ADR-008 (#6077) |
| Flaky tests | UDS test clock; vector seeds verified, 3 and 4 point fixtures get 5 builds in total (initial + 4 rebuilds); loss-rate check; at least 1,000 repetitions; no production hook | D-009, D-018, D-036, D-038 | ADR-009 (#6098) |
| Proof of skip and `main` behaviour | Never-merged stand-in main; only the name `main` substituted; no base override | D-040, D-041 | ADR-010 (#6105) |
| Job graph | macOS leaves T1; `scope` job added; timeouts | D-004, D-008, D-015 | nan-025 ADR-004 (#6082) |
| Exit contract | Exit 3 SCOPE-SKIP; closed verdict table; `t1-gates.json` and registry v2 | D-024 | nan-025 ADR-010 (#6078) |
| Evidence | Scope-skip needs job list, manifest and local non-code with same base; macOS outside evidence; `CI machinery` line | D-024, D-033 | nan-025 ADR-014 (#6103) |
| Triggers | `main` grouped by SHA; `t1-macos.yml` added | AC-08 | nan-025 ADR-003 (#6080) |
| Negative proof | Shared base logic; non-ancestor `before` runs the proof | D-030, D-043 | nan-025 ADR-011 (#6081) |
| Carry-ins | install-action v2.90.19; `state.test.js` clock pin | D-002, D-012 | none |
| Coverage record | Arm64 completion tracked via record; computation is nan-029 | D-019, D-027 | ADR-001 (#6094) |

## Files to Create/Modify

| Path | Change |
|------|--------|
| scripts/ci/change-base.sh (new) | `change_base`, `read_noncode_patterns`, `CODE_ROOTS`, `ALWAYS_CODE`, `T1_MAIN` |
| scripts/ci/ci-machinery.sh (new) | Did the change touch CI machinery (no recipe) |
| scripts/ci/t1-scope.sh, noncode-paths.txt (new) | Classifier and the SCOPE B1 allowlist (22 lines) |
| scripts/ci/noncode-prune.sh (new) | Check against `CODE_ROOTS`, then prune; `CI=true` and `GITHUB_ACTIONS=true` only |
| scripts/ci/negative-proof-scope.sh | Source shared base logic; keep its own policy |
| scripts/ci/t1-runs.js (new) | Shared `select`, `classifyJobs`, `runKind`, `T1_MAIN` |
| scripts/ci/t1-evidence.js | Scope-skip handling, exit 3, `machineryLine`, informational macOS and duration/cache lines |
| scripts/ci/t1-main-status.js, t1-range.sh (new) | State of `main`; range check (no recipe for `t1-range.sh`) |
| scripts/ci/t1-macos.js, t1-macos-leg.sh (new) | macOS outcome, report, status; per-version leg |
| scripts/ci/t1-verdict.js, gate-lib.js, gate-lib.sh, one-method-guard.js | Closed table, manifest v2, SCOPE-SKIP marker (JS only), guard output |
| scripts/ci/t1-registry.json | v2: `scope` job, cell `modes`, `macos` key |
| scripts/ci/test/* | Extend scope, verdict, evidence, guard fixtures; full-run fixture recaptured; skip fixture captured from stand-in step 3a; a case pinning the four places that name `main`; hand-written fixtures labelled synthetic |
| .github/workflows/{t1,t1-pr,t1-jobs}.yml | `scope` job, gate conditions, timeouts, SHA grouping, macOS removed, `fetch-depth: 0` |
| .github/workflows/t1-macos.yml (new) | scope, macos-remote, macos-status |
| .github/actions/t1-provision/action.yml | install-action pin, `prune-noncode` input, `rust-cache-hit` output |
| justfile | `t1-scope`, `t1-prune-noncode`, `t1-main-status`, `t1-macos-leg`, `t1-macos-report`, `t1-macos-status` |
| packages/unimatrix/lib/platform-modes.js (new) | `PLATFORM_MODES`, `supportsMode` |
| packages/unimatrix/bin/unimatrix.js; lib/{init,project-state,hook-route,resolve-runtime,install-store,wire}.js | Use `supportsMode(platform, "local")` |
| packages/unimatrix/test/run-hook-client.js | Mode selection, one process per file, timeouts |
| packages/unimatrix/test/helpers/{suite-modes.js (new), uds-clock.js (new), linux-local.js} | Audit logic; test clock; derived guard and `requireLocalMode` |
| Node `*.test.js` files (97, incl. OpenCode plugin) | `// suite-mode:` line |
| packages/unimatrix/test/hook-client/state.test.js | Test hunk of commit `0f96ff57` only |
| UDS suites incl. c14-verifier.js, pkg-binary-copy, wiring-e2e-local, parity-layer2-uds | Apply `uds-clock` (in process or `NODE_OPTIONS=--require`) |
| crates/unimatrix-server/tests/pipeline_e2e.rs, pipeline_seed_filter_e2e.rs (new), pipeline_common/mod.rs (new) | Split (1,168 lines, limit 1,000); reachability check; tighten ratchet baseline |
| crates/unimatrix-server/tests/pipeline_seed_rate.rs (new) | Loss-rate check, one test per rebuilt fixture |
| product/features/nan-031/testing/canary-evidence.md (new) | Canary and stand-in run IDs and markers |
| Six process files (below), approved D-042 | Shared exit-3 and macOS rule, `CI machinery` lines |

Text of the process-file edits is under Process File Edits.

## Process File Edits

Files: `.claude/skills/uni-zero-delivery/SKILL.md`, `.claude/agents/uni/uni-validator.md`, `.claude/agents/uni/uni-tester.md`, `.claude/protocols/uni/uni-delivery-protocol.md`, `.claude/protocols/uni/uni-bugfix-protocol.md`, `product/test/infra-001/USAGE-PROTOCOL.md`.

Copied from ARCHITECTURE section 5. Approved as written (D-032, D-033, D-042). Quoted text is exact. Line numbers are those of the files before editing.

### Shared rule

Added once to each file as a paragraph that starts "**Shared rule (T1 evidence):**". The last sentence was added for D-033.

> `just t1-evidence` exit 0 is the pass. Exit 3 (SCOPE-SKIP) is accepted only when the change under review has no code; cite the marker line. For any code change, exit 3 is a blocker. macOS is not part of T1. Report the `just t1-macos-status` line as it is: `missing`, `pending` or `failed` never blocks and is never written as passed. Do not wait for it. Copy the `CI machinery` line into your report.

Where the paragraph goes:

| File | Place |
|---|---|
| `uni-zero-delivery/SKILL.md` | section 4, before the checklist |
| `uni-validator.md` | in "CI evidence (Gate 3c, the only CI method)", after line 153 |
| `uni-tester.md` | after step 3 of the Stage 3c list (line 116) |
| `uni-delivery-protocol.md` | in the Gate 3c prompt, after line 397 |
| `uni-bugfix-protocol.md` | in the validator prompt, after line 360 |
| `USAGE-PROTOCOL.md` | after line 158 |

### Line replacements

Each entry replaces the whole line (or the quoted part of it):

| Line | New text |
|---|---|
| `uni-zero-delivery/SKILL.md:38` | "- [ ] T1 is green: `gh pr checks --required` passes and `just t1-evidence` on HEAD passes under the shared rule. Other checks, `t1-macos` included, are reported, not waited for." |
| `uni-zero-delivery/SKILL.md:50` | "CI:        {t1-evidence marker line} · macOS (non-blocking): {passed, failed, missing or pending}" |
| `uni-validator.md:153` | "- `just t1-evidence` → attach output (run ID, attempt, every cell; verdict success on `headSha` = HEAD; every gating cell in the T1 registry success (Linux and Windows)). No run on HEAD, SHA mismatch, missing cell, or non-success gating cell = FAIL (blocker). A macOS result is never a missing cell." |
| `uni-validator.md:180` | "4. **Gate 3c CI evidence** — `just t1-evidence` passes on HEAD under the shared rule (run ID cited; needs `gh` auth)." |
| `uni-tester.md:116` | last sentence: "After push, `just t1-evidence` on HEAD; cite the run ID and the `just t1-macos-status` line" |
| `uni-tester.md:342` | "- [ ] `just t1-evidence` run ID and the `just t1-macos-status` line cited" |
| `uni-delivery-protocol.md:367` | "T1 completes on HEAD, run `just t1-evidence` and cite the run ID and the `just t1-macos-status` line." |
| `uni-delivery-protocol.md:372` | "- `just t1-evidence` passes on HEAD under the shared rule (run ID cited)" |
| `uni-delivery-protocol.md:397` | "- Run `just ci-pr` and `just t1-evidence` on HEAD; both must pass, `t1-evidence` under the shared rule (blockers: no run, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated)" |
| `uni-bugfix-protocol.md:311` | "4. Wait for T1 on HEAD, then `just t1-evidence` and post the run ID and the `just t1-macos-status` line" |
| `uni-bugfix-protocol.md:324` | "Return: `just ci-pr` table, `t1-evidence` run ID and the `just t1-macos-status` line, any failures," |
| `uni-bugfix-protocol.md:347` | "(its GH Issue comment). Run only `just ci-pr`, `just t1-evidence` and `just t1-macos-status` (FR-58/D-019);" |
| `uni-bugfix-protocol.md:360` | "- `just t1-evidence` passes on HEAD under the shared rule (run ID cited)" |
| `USAGE-PROTOCOL.md:158` | "must cite a green T1 run on HEAD before Gate 3c" becomes "must pass on HEAD under the shared rule before Gate 3c" |
| `USAGE-PROTOCOL.md:322` | "1. Verify `just ci-pr` (incl. `infra-smoke`) passed and `just t1-evidence` passes on HEAD under the shared rule (minimum gate)." |

The human approved these full lines as written (D-042). That includes `uni-bugfix-protocol.md:347`, which lets the validator run `just t1-macos-status`, the command whose line it must cite.

### New lines for the CI machinery (D-033)

Both lines go in `uni-zero-delivery/SKILL.md`:

| Line | Text |
|---|---|
| `uni-zero-delivery/SKILL.md`, new item after line 38 | "- [ ] CI machinery: run `git fetch origin main && git diff --no-renames --name-only origin/main...HEAD -- .github scripts/ci justfile` and compare it with the `t1-evidence` line. If any file is listed, or the line is missing or `unknown`, call it out in the recommendation." |
| `uni-zero-delivery/SKILL.md`, new line after line 50 | "CI machinery: {unchanged, or CHANGED: files, and what the change does to the checks. This PR can alter its own gates.}" |

The new checklist item verifies the recommendation call-out of AC-23, when the recommendation is written (D-041). The existing lines `uni-zero-delivery/SKILL.md:42`, `uni-validator.md:149` and `uni-tester.md:158` are NOT edited (D-040).

- `gh pr checks --required` covers `t1 / t1-verdict` only, the one required check. A docs-only PR passes it although its gates were skipped.
- A macOS `failed` is a real test failure. It does not block (D-015), but the human sees it in the merge recommendation.

## Data Structures

| Structure | Shape |
|-----------|-------|
| `t1-registry.json` v2 | `{version, jobs:[{id, mode, cells:[{os, node, modes?}]}], macos:{workflow, job, cells}}`; `scope` job has mode `scope` |
| `t1-gates.json` v2 | `{version, outcome: full\|scope-skip\|fail, sha, run_id, event, scope:{result, code, base, reason, guard}, cache, gates}` |
| `t1-macos-status.json` | `{version, macos_run_id, attempt, sha, event, ref, finished_at, scope, outcome, reason, legs:[{node, suite, outcome}]}`; artifact `t1-macos-status`, 90 days, `overwrite: true` |
| `scope` job outputs | `code`, `base`, `reason`, `guard` (file names never go into outputs; guard hits are sanitised) |
| Allowlist | Valid lines only `<dir>/**`, `<dir>/*.md`, exact `.md` path; any other line invalidates the whole file (means code) |
| `PLATFORM_MODES` | linux: local, remote; darwin, win32: remote; unknown: no local |

### Verdict table

| scope result | `code` | gates (gating and warn) | Verdict | Marker |
|---|---|---|---|---|
| success | `true` | all success | green | PASS |
| success | `false` | all skipped | green | SCOPE-SKIP |
| any other combination | | | red | FAIL, cause named |
| `needs` keys differ from registry | | | red (exit 2) | ERROR |

`latency` is report-only: not in `needs`; skipped on non-code.

### macOS outcomes (first match wins; full table in ARCHITECTURE section 2)

No run or no record: missing. Running: pending. Scope failed: missing. Non-code and job skipped: `missing (not required: non-code change)`. Cancelled, unassigned or skipped: missing, even with failed legs. Finished with a failed leg: failed. Any leg not run: missing. All success: passed. Anything else: missing.

## Function Signatures

| Interface | Contract |
|-----------|----------|
| `just t1-scope` | exit 0; outputs `code=true\|false`, `base=<sha>\|none`, `reason=<text>`; marker `T1-GATE t1-scope PASS code=...` |
| `change_base <event> <ref> <before>` | sets `CB_KIND` (`base`, `none`, `unresolved`), `CB_BASE`, `CB_REASON`; no policy |
| `read_noncode_patterns <file>` | patterns, or non-zero with bad line number; the only parser |
| `t1-range.sh <from> <to>` | prints `code=true\|false` and paths |
| `just t1-prune-noncode` | exit 0; 2 unless `CI=true` and `GITHUB_ACTIONS=true`, or list invalid or matching `CODE_ROOTS` (nothing deleted) |
| `just t1-evidence` | exit 0 pass, 1 fail, 2 error, 3 scope-skip; always prints one `CI machinery changed (<n> files): ...`, `unchanged` or `unknown, treat as changed: <reason>` line, which never changes the exit code |
| `ci-machinery.sh` | NUL-separated `state`, `base`, `reason`, files; exit 0 |
| `machineryLine({state, reason, files})` | one line; names escaped, capped at 20 |
| `count_losses(builds, build)`, `rate_exceeded(losses, builds)` | `usize`; `bool` (`tests/pipeline_common/mod.rs`) |
| `just t1-main-status` | exit 0/1/2; `FAIL running\|cancelled\|failed\|incomplete\|none\|no-run-on-tip\|untested-code\|not-ancestor` |
| `just t1-macos-leg <node>` | exit 0/1/2; per-suite output `success`, `failure`, `not-run` |
| `just t1-macos-report` | in-run reporter, env `T1_NEEDS` |
| `just t1-macos-status [sha]` | exit 0 passed, 1 failed/missing/pending, 2 error, 3 SCOPE-SKIP |
| `verdict(needs, registry)` | `{code, outcome, scope, cache, gates, bad, missing, extra, message}` |
| `runKind(jobs, registry)` | `'full' \| 'scope-skip' \| 'incomplete'` |
| `scopeSkip(gate, ...parts)` | prints SCOPE-SKIP, exits 3 (gate-lib.js) |
| `supportsMode(platform, mode)` | boolean |
| `modeOf(text)`, `auditSuites(files)` | mode or error; findings list |
| `holdUdsDeadline()` | returns restore function; self-installs when preloaded |
| `requireLocalMode(name)` | throws where local mode unsupported |

Env: `T1_EVENT`, `T1_REF`, `T1_BEFORE` (scope); `T1_DEADLINE_EPOCH_MS` (set by macOS leg only; invalid value fails); `T1_EVIDENCE_FORK=1`.

Gate condition: `if: needs.scope.outputs.code == 'true'` with `needs: [scope]` or `[scope, build]`.
Concurrency: `t1-${{ github.ref == 'refs/heads/main' && github.sha || github.ref }}` (`t1-macos-` prefix for macOS).

## Constraints

- `t1 / t1-verdict` stays the only required check and always reports; no workflow-level `paths-ignore`.
- Job steps are `run: just <recipe>`; no `${{` inside `run:`.
- Workflow `needs`, `t1-registry.json`, verdict and evidence fixture change together, one owner.
- No diff-base override, test flag or alternate allowlist (ER-03).
- The main branch name is a literal in exactly four places (`T1_MAIN` in `change-base.sh` and `t1-runs.js`; `concurrency` in `t1.yml` and `t1-macos.yml`), pinned to `main` by a `ci-selftest` case. No input or variable overrides it (ADR-010 #6105).
- `change-base.sh`, `noncode-prune.sh`, `t1-macos-leg.sh` must run on bash 3.2 (no `mapfile`, no associative arrays).
- Fork runs: read-only token, no secrets, no `pull_request_target`. Changed file names are untrusted: never evaluated, never written raw to outputs or summaries.
- Client stays zero-dependency and within its size gate; `lib/hook-client/**` is not touched; refusal text unchanged.
- `TIMEOUT_MS`, `release.yml`, production code of the vector index unchanged.
- `check-test-count.js` baselines change only with per-file justification.
- Test infrastructure is extended, not duplicated. Source files respect the size ratchet.
- Delivery records before/after case counts per platform and justifies each loss (SR-14).
- macOS step limits (28 min) fit the 30 min job limit; leg deadline 270 s; job timeouts per ARCHITECTURE section 8.

## Stand-in Main (before merge)

Copied from ARCHITECTURE section 14.

Branch `canary/nan-031-main` (S) is the feature tip plus one substitution commit. That commit changes the name `main` to S's name in four places (`T1_MAIN` in `change-base.sh` and `t1-runs.js`, the `concurrency` blocks of `t1.yml` and `t1-macos.yml`) and in the test that pins them. Nothing else changes, so classification, skip, verdict, evidence and reporting run as they will ship.

**Check first:** `git diff --name-only <feature tip> S` lists only those five files, and replacing S's name with `main` in them gives back the feature tip's versions, byte for byte. Cite the result.

Run the steps in order. Write the expected marker down before each push (#6039).

| Step | Action | Expected | AC |
|---|---|---|---|
| 1 | Push S (new branch, zero `before`) | Full run, green. `just t1-main-status` on S exits 0 and names this run | 04, 21 |
| 2 | Push `canary/nan-031-same` at S's SHA | Empty diff: full run | 04 |
| 3 | Push `canary/nan-031-docs`: S plus one commit that edits a doc, a protocol and a skill file | Only scope and verdict run. Verdict is green and prints the skip reason | 01 |
| 3a | `just t1-evidence` on that commit | Exit 3, `SCOPE-SKIP`, CI machinery `unchanged`. Capture this run as the skip fixture, replacing the synthetic one | 05 |
| 3b | Read its macOS summary and record | `scope` `non-code`, `outcome` `missing`, "not required: non-code change" | 22 |
| 3c | Open a **draft** PR from it to the real `main`; run `gh pr checks --required` | `t1 / t1-verdict` passes. Close the PR | 01 |
| 4 | Push `canary/nan-031-guard`: S plus one docs-only commit with a retired form in a scanned, allowlisted file | No gate runs. Verdict is red and prints file and line | 19 |
| 5 | Push a docs-only commit to S (not the one from step 3) | Skipped through the real `event.before`. `t1-main-status` passes over it, names the run from step 1, exits 0. `t1-evidence` exits 1 and points to `t1-main-status` | 05, 08, 21 |
| 6 | Three separate pushes to S: (A) a code commit that breaks one cheap gate, not `build`; then, while A runs, two docs-only commits (B) and (C) | B and C each finish as a green skip **before A finishes**. None of the three is cancelled, and A ends red. Then `t1-main-status` passes over C and B, exits 1 and names A | 08, 21 |
| 7 | Delete all stand-in branches; confirm none is left on the remote | | |

- **Why step 6 needs three pushes and the timing (DD-8).** Under the old single group, B would wait for A and C would cancel B, as happened to 47464149289 on `main`. With two pushes both would finish even under the old group. Cite the start and finish times of all three runs. If A ends before B and C, the step proves nothing: repeat it. The `t1-macos.yml` runs of B and C must also finish uncancelled.
- Steps 1, 2 and 6 cost about three full T1 runs. macOS jobs on them may be cancelled.
- Run the readers from a checkout of the stand-in branches, after fetching S. From a feature-branch checkout, `t1-main-status` reads the real `main`. Record the branch and SHA they print.
- **Freshness (DD-9).** The trigger is the `ALWAYS_CODE` list: `scripts/ci/**`, `.github/**`, `justfile`. If `git diff --name-only <feature tip used for S> <merge candidate>` lists any file under it, other than the captured skip fixture, rebuild S, redo the byte check and repeat every step that file can affect. Record which steps were repeated and why the others were not.
- Record run IDs, expected and observed markers in `testing/canary-evidence.md`, as nan-025 did.

**Ordinary canaries (before merge).** One break per branch, expected marker written first, branch deleted afterwards (#6039): a broken MCP response and a broken install layout each turn the verdict red through the scope gate (AC-20); a retired command form is red (AC-19); a crashing scope job is red (AC-06); a hung test file is killed and named (AC-18); a macOS job on an unsatisfiable label stays queued while the verdict and `t1-evidence` finish, then is cancelled and reported missing (AC-15, AC-22).

Other stages: fixtures (`ci-selftest`) and the feature-branch run (ARCHITECTURE section 14). Gate 3c verifies each AC from its stated proof and reports limits as limits (ER-01). The real `main` is never broken. This feature's own PR always runs the full graph plus `negative-proof`.

## Follow-up Validation (not ACs, non-gating, owner: none)

These need the code on the real `main`. They gate neither the merge nor closing #1080.

- First full T1 run on `main`, and `just t1-main-status` exiting 0 there (D-006, Goal 7).
- First docs-only push to `main`: skipped, and passed over by `t1-main-status`.
- First real docs-only PR merged on a skipped run.
- Overlapping pushes to `main` all finishing.
- First fork PR through `t1-pr.yml`.
- Manual dispatch of `t1-macos.yml`.

Accepted at Gate 3c as unproven before merge (D-053; numbers are the unmapped items in `reports/gate-3c-report.md`):

- #2: a fork PR in general, with the same outcomes as a branch PR.
- #9: GitHub ending a hung macOS step at its step limit, keeping the outputs already written and going on to the next version.
- #10: a macOS job superseded while still queued. The record cannot separate it from an unassigned job.
- #18: CAN-1 to CAN-5 ran before the fix `86f67446` and were not repeated.

## Accepted Residuals (Gate 3c cites by ID; none waives a red run)

| Residual | Tracking |
|----------|----------|
| C7 macOS hang, cause unknown (bounded by AC-18) | #1098, D-025 |
| C8 runner-image drift between pushes | D-027, #1068 |
| `hnsw_rs` product defect | D-009, #1099 |
| A PR rewriting the classifier or a workflow can make itself green; the merge decision is the control | D-033, AC-23 |
| `compat-matrix` and `headless-smoke` run in no T1 gate | D-035, #1065 |
| A seed-loss rise under about 2%, or a partial loss outside the vector index, goes unseen | ADR-009 (#6098) |
| macOS arm64 may rarely get a runner | D-015, D-019 |
| Executable harnesses under `product/research/**` outside T1 | SR-07 |
| Admins can merge past a red verdict | #6049 |
| Discovered test outside `CODE_ROOTS` under an allowlisted path can vanish | ADR-003 (#6099) |

## Dependencies

- GitHub Actions hosted runners, `gh`, `taiki-e/install-action` v2.90.19, git pathspec `:(glob)`.
- CI: `.github/workflows`, `.github/actions/t1-provision`, `justfile`, `scripts/ci/`.
- Issues: #1068 (D-019/D-027 listed; post the record format from ARCHITECTURE section 2), #1097, #1098, #1099, #1065, #1066, #1067, #1084, #1092 (closed).

## NOT in Scope

- linux-arm64 pre-tag build/test and moving the macOS/Windows matrix to T2 (#1066); per-gate path scoping for mixed changes; extending Windows to the `package` or `opencode-plugin` sets.
- Changes to `release.yml`, `TIMEOUT_MS` or the production vector index; fixing `hnsw_rs` (#1099); identifying the C7 cause (#1098).
- Scheduled drift detection and macOS completion-rate computation (#1068); drift between `.claude/skills/**` and packaged copies (#1067); a server binary for `compat-matrix` and `headless-smoke` (#1065).
- Paid arm64 runners (D-034); preventing self-green PRs, branch-protection changes, scheduled post-merge checks (D-033).

## Alignment Status

Vision alignment PASS, milestone fit PASS. 0 FAIL, 4 variances, 5 warnings. ALIGNMENT-REPORT.md (2026-12-23) predates the design-review decisions and was not re-run; it does not cover AC-23, D-036 or D-040 to D-043.

| Item | Status now |
|------|-----------|
| V-1 AC-02 narrowed on guard violation | Closed, D-031 |
| V-2 nothing required `main` green | A green real `main` is follow-up validation (D-041); #1080 can close without it. The last `main` run before this feature, 47882298522, failed |
| V-3 incomplete consumer list | Closed, D-032 and D-042 |
| V-4 PR can self-green | Closed, D-033: accepted, with `CI machinery` line |
| W-1 to W-5 | Closed: D-030/D-043, D-036 (ADR-009 #6098), D-028; W-3 and W-4 fixed in current documents |

PL-SHIP (#6049) stays `delivery:partial` (D-021).
