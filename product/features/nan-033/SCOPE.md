# nan-033 — T1 confirms existing evidence instead of re-running it on already-tested code

Source: GH #1156. Decisions: `DECISIONS.md` (binding, D-001 to D-037; authoritative over this file).

## Problem Statement

T1 runs every suite again when the code and tests are already proven by a passing full run.

1. **Primary (D-002): docs-only commits on a PR.** `t1-scope` diffs against the merge-base with `main` (`scripts/ci/change-base.sh`), so any PR that contains code runs in full on every push, also when the push adds only documents.
2. **Secondary: merge push to `main`.** The merged tree is usually identical to the PR head's tree, and T1 runs in full again.

Affected: every PR author and delivery swarm, and Gate 3c, which needs evidence on each new HEAD.

### Measured cost

Window: 2026-12-24 18:20Z (nan-031 merge) to 2026-12-26 23:58Z, canary branches excluded. "Full" means the gates ran, read from the job list. Classified with the allowlist of that time. Minutes are wall time of the latest attempt.

| Runs | Count | Wall minutes |
|---|---|---|
| Full runs on PR branches | 54 | 649 |
| ... whose code was already covered by an earlier passing full run (docs-only difference) | 17 (31%), 3 of them cancelled | 192 |
| Full runs on `main` | 18 | 216 |
| ... whose tree equals a PR-branch tree that passed | 12 (67%), 1 still running when counted | 159 |

One full run is about 79 runner job-minutes (run 52019048027). Without the 3 cancelled runs, that is 26 avoidable runs, or roughly 34 runner-hours in just over two days if each costs the same. This is an upper bound: the source rules below will send some of them to a full run. A docs-only run takes about 1 to 3 minutes of wall time.

## Target Capability

**PL-SHIP: Proven change delivery** (Unimatrix #6049, `goal:platform`, D-006). This feature lowers the cost of the required check without weakening it. It completes no `done_when` clause, so PL-SHIP stays `delivery:partial`.

## Goals

1. A push to a PR branch that changes only documents since the last passing full run gets a green required check without running a gate.
2. A merge push to `main` whose code content was already proven by a passing full run does not run the gates again.
3. A shortened run only confirms that the earlier evidence is intact. The evidence is always the earlier full run, and every reader names it (D-005).
4. Any change to code or tests, or any doubt, gets a full run (D-003).
5. Retrospective findings (`product/process-findings/**`) count as documents (D-017).

## Non-Goals

- Per-gate scoping, or carrying some gates and running others. It stays all or nothing (nan-031 ADR-002 #6283).
- Changing the required check: `t1 / t1-verdict` stays the only one, with the same name.
- Shortened runs for fork PRs. They keep today's behaviour.
- Changing the cache save rules (nan-032 ADR-003 #6234).
- Shortening `t1-macos.yml`. It is neither the required check nor evidence (D-009).
- Changing which runs are cancelled. A docs-only push still cancels a full run in progress, and the new run is then full (D-008).
- Producing a build for `main` commits. A shortened `main` run builds nothing, so T2 (nan-027 #1066) builds its own candidates (D-019).
- Changing how a fully docs-only PR or push is handled: it stays a scope-skip, exit 3.
- Preventing a PR from weakening its own gates by editing CI machinery. Accepted residual of nan-031 D-033; this feature must not widen it.
- Preventing or detecting runner-image drift (nan-029 #1068).
- Replacing `just ci-pr` or any other local gate.

## Background Research

### 1. The issue's claims, checked

| Claim | Result |
|---|---|
| PR head `b32a0ae0` and `main` `47427756` have the same tree | True: `bf84d43d`. Source run 51987796813; repeat run 52019048027, 16.6 min |
| `main` requires up-to-date branches | True: `strict: true`, only `t1 / t1-verdict` required. `enforce_admins` is off, so direct pushes happen |
| PRs merge by rebase | Partly: squash is enabled too. A squash merge of an up-to-date branch gives the same tree. Merge commits are disabled |
| Merge tree equals the PR head's tree | True for 12 of the 18 full `main` runs in the window. The other 6 were direct pushes (section 6) |
| Running only the build jobs keeps `main`'s Rust cache | **Incomplete.** See section 5 |
| Reuse if the PR head's run "passed in full" | **Conflicts with part (a).** See section 2 |

### 2. Part (a) defeats part (b) unless both use one rule

If the last PR commit is docs-only, the PR head's own run is a shortened run, not a full one. An exact match between `main`'s tree and the tree of a *full* run then fails, and `main` runs in full. Docs-only last commits are the case this feature encourages.

One rule covers both parts: **HEAD differs from the source run's commit by nothing, or only by non-code paths.** For `main`, "nothing" is the usual case.

### 3. Which gates read files listed as non-code

- `t1-provision` deletes allowlisted files before every gate except `scope` and `t1-verdict` (nan-031 ADR-003 #6117). A gate that needs one by name fails in its own PR. A docs-only difference therefore cannot change what a gate reads from the work tree.
- **`one-method-guard` is the exception.** It scans `CLAUDE.md`, `.claude/agents/uni`, `.claude/protocols/uni`, `.claude/rules` and `.claude/skills/uni-*`. It runs in the scope job on every change and must keep running on HEAD in a shortened run.
- Files that look like documents but feed tests (`README.md`, `CHANGELOG.md`, `docs/client-setup.md`, `product/test/**`) are not on the allowlist, so they are code.
- `scripts/ci/**`, `.github/**` and `justfile` are always code. A source run and a HEAD that qualify have byte-identical workflows, scripts, allowlist and registry.
- Known limit, unchanged: files read from git objects instead of the work tree are not protected by the prune. None was found reading allowlisted paths; the search was by path and git command, not exhaustive.

### 4. Inputs to a verdict that are not in the tree

| Input | Effect on a reused verdict |
|---|---|
| Diff base | `negative-proof-scope` uses the merge-base, or `event.before` on `main`. For an up-to-date PR both are the same `main` commit. Docs commits on top of the source do not move the merge-base |
| Base moves | Merging or rebasing `main` into the branch brings its changes into the difference: code means a full run |
| `size-ratchet` | Compares with the merge-base of `origin/main`; warn mode |
| `deny` advisories | Reads the current advisory database; warn mode. A new advisory does not turn it red, but a shortened run will not show it |
| Runner images, Node patch versions (`22`, `24`), npm registry | Float. A long-lived source verdict can hide drift |
| Rust toolchain, just, nextest, cargo-deny, model, Python packages, action SHAs | Pinned in always-code or code paths |
| Rust cache | Built from dependencies. A bad branch cache could still affect a result; see the accepted residual (D-016) |
| Flakiness | A verdict is one sample. `main` run 51679741678 failed on a tree that had passed on its PR (`ci-selftest` MW-25, a timing case). Reuse removes that second sample |

### 5. Cache on `main`

PR branches restore from `main`, never from each other. A full `main` run saves four Rust caches: `t1-release` x64 and arm64, `t1-dev` x64, `t1-clippy` x64, plus the model cache. The build jobs save only the two `t1-release` entries. If a merge changes the cache key (for example `Cargo.lock`) and only the build jobs run, `rust-test`, `deny`, `rust-fmt` and `rust-clippy` start cold on every later PR. A closed PR's own caches are deleted (`pr-cache-clean.yml`).

When the key does not change, a run restores an exact hit and saves nothing, so running the build jobs has no cache benefit.

In the pinned `rust-cache` version the key covers:
- the Rust version and every environment variable starting with `CARGO`, `CC`, `CFLAGS`, `CXX`, `CMAKE` or `RUST` (`RUSTUP_TOOLCHAIN` comes from `rust_pin` in the `justfile`);
- `.cargo/config.toml` and any `rust-toolchain` file;
- the `Cargo.toml` of every workspace member, apart from its version;
- the external packages in `Cargo.lock`.

The model cache has its own key, a hash of `scripts/ci/model.lock`. It counts as a cache-key input too (D-024).

A cache is saved only if its job succeeds, and refs under `canary/` never save one (#6234).

### 6. Allowlist gap

`product/process-findings/**` is not on the allowlist. Retrospective commits write there, and 5 of the 18 full `main` runs in the window (47 min) were caused by it alone. No T1 reader was found. Neither part of #1156 fixes this: the path counts as code. D-017 adds it to the allowlist.

### 7. Platform behaviour that shapes the design

- **Cancellation.** A push to a branch cancels the run in progress on it. A docs-only push during a full run leaves no passing source, so the new run is full. This did not occur in the window without an older usable source.
- **Token.** T1 has `contents: read`. On this public repo, run lists, job lists and artifact lists are readable without a token, but downloading `t1-gates` returns 401. Reading it needs a token, and probably `actions: read` (to be proven on a real run).
- **Nested permissions.** A called workflow cannot hold more permission than its caller grants. If a job in `t1-jobs.yml` asks for `actions: read`, both `t1.yml` and `t1-pr.yml` must grant it, or the run does not start.
- **Tree id.** The runs API returns `head_commit.tree_id`, `head_repository`, `event`, `path` and `run_attempt`, which is enough to find a candidate.
- **Retention.** `t1-gates` is kept 90 days.
- **Commit access.** After a merge the PR head may be on no branch. It must be fetched by SHA, or compared by tree id.
- **Re-runs.** Partial re-runs are normal here: 4 of the full PR-branch runs in the window passed on a later attempt, including #1156's own example source (51987796813). `run_started_at` then moves to the latest attempt, while jobs that were not repeated keep their earlier results and start times.
- **Existing `gh` helper.** `t1-gh.js` ends the process with exit 2 on any `gh` error and sets no time limit. Used unchanged in the scope job, it would turn a lookup problem into a red check.
- **Shared recipe.** `t1-macos.yml` also calls `just t1-scope`. Carry logic placed there would change macOS too.

### 8. What today's readers do with a shortened run

| Reader | Today |
|---|---|
| `t1-verdict` | Fails: `code=true` needs every gate to succeed. Needs a new row in its closed table |
| `t1-evidence` | `runKind` sees every gate skipped and returns `scope-skip`. The manifest or local classification then disagrees: exit 1 |
| `t1-main-status` | Would read it as `incomplete`, so `main` would never be green after a merge |

All three fail safe, so they must change in the same PR.

### 9. Negative proof

`negative-proof` succeeds without running the proof when no CI-machinery path changed against its base. The manifest records this as `full_proof`. The base is not part of the tree, so two commits with the same content can need different answers. A source without the full proof must not stand in for a HEAD that needs it (D-015).

## Proposed Approach

1. The scope job of a T1 push run looks for a **source run**: a qualifying full run whose commit differs from HEAD by nothing or only by non-code paths.
2. If one is proven, all gates are skipped and the verdict is green with a new outcome that names the source. `one-method-guard` still runs on HEAD.
3. If none is proven, or anything fails, is unclear or takes too long, T1 runs in full, as today.
4. On `main`, a push that changes an input of the Rust or model cache key always runs in full (D-007, D-024).
5. Readers check the source run themselves and report *it* as the evidence.

Rationale: the comparison uses the existing classifier and allowlist, so there is one definition of "non-code". A source is always a full run, never another shortened run, so the difference is always measured from code that was actually tested.

### What qualifies as a source run

All of these must hold (D-010, D-011, D-012, D-015, refined by D-020 to D-023):

| Condition | Detail |
|---|---|
| Origin | `t1.yml` in this repository, from a `push` or `workflow_dispatch` event. Never a fork |
| Result | The latest attempt succeeded at full scope, and every gating and warn cell is green in the job list |
| Record | Its `t1-gates.json` is unexpired and agrees with the run |
| Content | Its commit differs from HEAD by nothing or only by allowlisted paths. It need not be an ancestor of HEAD |
| No newer failure | No newer run on the same code, created within the last 7 days (D-030), failed after its gate jobs ran. A run whose latest attempt passed does not count, even if an earlier attempt failed (D-029). If the latest attempt is not a success, its earlier attempts count too (D-026). A failure in the scope job alone, such as a document that breaks `one-method-guard`, does not count (D-021). A newer cancelled run counts only if one of its gate jobs concluded `failure` (D-023). Readers judge this as of now, so a later failure voids the citation (D-022). ARCHITECTURE section 14 lists the accepted refinements of what counts as failed, unfinished and newer (D-026 to D-028); they apply here |
| Age | At most 7 days, from the earliest start among the source's gating and warn jobs, so a partial re-run does not make old results look new (D-020). Readers judge age as of the shortened run, so a citation does not go stale (D-012, D-022). Revisit when nan-029 lands |
| Negative proof | If HEAD needs the full negative proof, the source ran it (`full_proof: true`) |

Trust argument: `.github/**`, `scripts/ci/**` and `justfile` are always code, so a source has the same CI machinery as HEAD. A branch that forged a green source could forge its own HEAD run in the same way. The residual is that of nan-031 D-033, not a wider one.

### Scope boundaries

| In | Out | Why |
|---|---|---|
| Same-repo pushes: PR branches and `main` | Fork PRs | Fork runs test a merge commit and are less trusted |
| T1 | `t1-macos.yml` | Not required, not evidence |
| Whole-run reuse | Per-gate reuse | A dependency map error is a false green |
| Changes to scope, verdict, evidence, main-status, their tests and ADRs | Cache save rules, required check | Constraints of #1156 |
| `product/process-findings/**` on the allowlist | Any other new allowlist line | D-017; extends D-001 |
| Wording at `uni-validator.md:151` and `uni-delivery-protocol.md:398` | Other process text | The only two places that reject a SHA mismatch (D-018) |

### Accepted residuals

- **Branch caches are no longer cross-checked on `main` (D-016).** Today the repeat run on `main` uses `main`'s caches. With reuse, a PR-branch run that passed because of a bad cache from its own branch is not checked again there.
- **No second sample.** A flaky pass is no longer repeated on `main` (section 4).
- **A later flaky failure can turn `t1-main-status` red (D-022)** until the failed run passes on a re-run or T1 is dispatched on `main` (D-029).
- **Late re-runs of old runs are not seen (D-030).** A run created more than 7 days ago that is re-run now and fails on the same code does not disqualify a source.
- **Evicted `main` caches are not saved again by a shortened merge (D-031).** PRs then start cold until T1 is dispatched on `main` by hand. Results stay correct.
- **CI machinery.** A PR can still weaken its own gates (nan-031 D-033). Unchanged.

## Acceptance Criteria

**Shortened run**

- AC-01: On a same-repo PR branch, a push that differs from a qualifying source run's commit only by allowlisted paths runs no gating, warn or report-only job, and `t1 / t1-verdict` is green.
- AC-02: On a push to `main` whose code content equals that of a qualifying source run, only `scope` and `t1-verdict` run, no build job included, and `t1 / t1-verdict` is green. This also holds when the PR head's own run was a shortened run. Exception: if the push changes an input of the Rust cache key (at least Cargo manifests, the lockfile and the toolchain) or `scripts/ci/model.lock`, T1 runs in full (D-007, D-024).
- AC-03: A shortened run records the source run id, attempt and SHA, and its own SHA, in its log, run summary and machine-readable record.
- AC-04: The source is always a full run. A shortened run or a scope-skip is never accepted as a source.
- AC-05: `one-method-guard` runs on HEAD in every shortened run, and a violation makes the verdict red.

**Confidence (D-003)**

- AC-06: Any difference in a path that is not allowlisted, including `.github/**`, `scripts/ci/**`, `justfile` and the allowlist itself, gives a full run. Covered at least for: a test file, a workflow, the allowlist, a rename out of `crates/`, and a code commit hidden below a docs-only tip.
- AC-07: A full run happens, not a red or a green shortcut, when: no source exists; the candidate failed, was cancelled, is incomplete or is still running; a newer run on the same code, created within the last 7 days, failed after gate jobs ran or was cancelled with a failed gate, in any attempt unless its latest attempt passed (D-021, D-023, D-029, D-030), as refined in ARCHITECTURE section 14 (D-026 to D-028); the candidate is older than 7 days, counted from the earliest start among its gating and warn jobs (D-020); its record is missing, expired, malformed or disagrees with its job list; the GitHub API or git fails; or the source commit cannot be read.
- AC-08: A run from a fork, or from any workflow other than `t1.yml`, is never accepted as a source, and neither is a run from an event other than `push` or `workflow_dispatch`. Fork PR runs never take the shortened path.
- AC-09: `workflow_dispatch` always runs in full. No input, label, variable or commit text can force a shortened run or choose its source.
- AC-10: `t1-verdict` is green for a shortened run only if the scope job succeeded, named a complete source, and every gate was skipped. Any other combination is red.
- AC-27: Re-running a shortened run, with "Re-run failed jobs" or "Re-run all jobs", never gives a green check from a source that the current rules would refuse at the time of the re-run.
- AC-28: A newer run that failed only in the scope job, or was cancelled with no failed gate, does not disqualify a source (D-021, D-023).
- AC-19: If `negative-proof-scope` on HEAD says `run=true`, a source without `full_proof: true` is rejected and T1 runs in full. `t1-evidence` makes the same check (D-015).
- AC-20: The source lookup has its own time limit, shorter than the scope job's 5 minutes. When it runs out, T1 runs in full and the check is not red. A test shows this with a lookup that hangs (D-015).
- AC-21: `actions: read` is granted to the scope job only. Every other T1 job keeps `contents: read`, and fork PR runs still start (D-013).

**Readers (D-005)**

- AC-11: For a HEAD with a shortened run, `just t1-evidence` passes only after it has itself checked every condition for a source run. It exits 0, cites the source run as the evidence, lists its cells, and names both SHAs and the confirming run.
- AC-12: `just t1-evidence` fails if any part of that check fails, even if the shortened run is green. This includes a disqualifying run on the same code that came after the shortened run (D-022).
- AC-13: `just t1-main-status` answers from the source run when the newest run on `main` that is not a scope-skip is a shortened run, and prints both runs. A later disqualifying run on the same code makes the answer red until that run passes on a re-run or T1 is dispatched (D-022, D-029). An unproven shortened run is never green and is never passed over in favour of an older run.
- AC-14: Results for full runs and scope-skips are unchanged in all three readers; the existing tests for them still pass unmodified, apart from fixtures that must list a new field.
- AC-22: A source that was within the age limit as of the shortened run does not become too old for the readers later. The other conditions still apply, and its record must be downloadable (D-012, D-022).

**Allowlist and process text**

- AC-23: A change that touches only `product/process-findings/**` and other allowlisted paths is non-code. The path is deleted before gates like every other allowlisted path (D-017).
- AC-24: The wording at `uni-validator.md:151` and `uni-delivery-protocol.md:398` accepts a cited source SHA that differs from HEAD, and still requires a fresh `just t1-evidence` run on the current HEAD. Design drafts it, and it changes only after human approval at design review (D-018).

**Proof before merge**

- AC-15: Part (a) is shown on real runs of this feature's own PR: a full run, then a docs-only commit that is shortened, then a code or test commit that runs in full.
- AC-16: Part (b) is shown on a real stand-in main (method of nan-031 ADR-010 #6105), including a merge whose PR head had a shortened run.
- AC-17: On the stand-in main, a push that changes an input of the Rust or model cache key, `scripts/ci/model.lock` included, runs in full although a source with equal content exists (D-007, D-024).
- AC-18: The affected ADRs are amended in the same change: #6228 (now #6288), #6225 (now #6310), #6101 (now #6283), #6080 (now #6311) and nan-025 ADR-010 #6078 (now #6285). #6234 is unchanged.

**Proof after merge** (recorded as follow-up validation; `canary/` refs cannot show it)

- AC-25: The first real merge that qualifies is shortened on `main`, and `just t1-main-status` answers from its source.
- AC-26: The first real push to `main` that changes a cache-key input, `scripts/ci/model.lock` included, runs in full and saves the Rust or model caches whose key changed (D-007, D-024).

## Constraints

- `t1 / t1-verdict` stays the only required check, with the same name, and must always report.
- No new way to get green on an untested code change (#1156, D-003).
- `needs` of `t1-verdict` must equal the registry's jobs (ADR-010 #6285); a new job needs a registry entry.
- No `pull_request_target`, no secrets, read-only token on every T1 trigger (#6311).
- CI logic runs only through `just` recipes. No `${{` inside `run:`.
- `scripts/ci/change-base.sh` keeps the only allowlist parser and classifier. `t1-range.sh` states that no recipe or workflow may call it; using it in the scope job needs an ADR change.
- The scope job has a 5 minute limit and precedes every full run, so the lookup must be short.
- The macOS scope decision shares `just t1-scope` and must not change (D-009), with one exception: `product/process-findings/**` becomes non-code for macOS too, because the classifier is the same (D-017).
- A full-run evidence check needs `t1-gates.json`, which expires after 90 days.
- Changes to agents, skills or protocols need explicit human approval. Only the two places in AC-24 are in scope.
- This PR changes CI machinery, so `t1-evidence` prints the `CI machinery changed` line on it, also when the run is shortened.

## Open Questions

None open. All ten were decided at scope review.

| Question | Decision | D-id |
|---|---|---|
| OQ-1 What qualifies as a source run? | Option B. A newer failed run disqualifies if its gate jobs ran; a newer cancelled run only if a gate failed in it. Any attempt counts unless the latest one passed, for runs created within 7 days | D-010, D-021, D-023, D-026, D-029, D-030 |
| OQ-2 Must the source be an ancestor of HEAD? | No, content only, together with the negative-proof condition | D-011, D-015 |
| OQ-3 Age limit? | 7 days, from the earliest start among gating and warn jobs. Readers judge age as of the shortened run and newer failures as of now | D-012, D-020, D-022 |
| OQ-4 `actions: read`? | Yes, scope job only; both callers grant it | D-013 |
| OQ-5 Record and reader treatment? | Own `t1-gates.json` with a new outcome naming the source; `t1-evidence` checks the source and exits 0 naming both SHAs; `t1-main-status` judges by the source | D-014 |
| OQ-6 Cache on a shortened `main` run? | No jobs; full run if a cache-key input changed, `scripts/ci/model.lock` included | D-007, D-024 |
| OQ-7 Stop docs pushes from cancelling a full run? | No | D-008 |
| OQ-8 Allowlist `product/process-findings/**`? | Yes, here | D-017 |
| OQ-9 Shorten `t1-macos.yml`? | No | D-009 |
| OQ-10 Edit the process text? | Yes, two places; design drafts, human approves | D-018 |

### For design to settle

Mechanisms only; the outcomes are fixed above.

1. **Negative-proof base on `main` (SR-13).** `t1-evidence` computes it from the merge-base, which is HEAD itself for a commit already on `main`.
2. **Cache-key inputs (SR-10).** Take the full list from section 5; D-007 names only the main ones.
3. **Re-runs of a shortened run (SR-19).** How AC-27 is met, and which moment counts as the time of the shortened run.

## Tracking

GH #1156 (`goal:platform`).
