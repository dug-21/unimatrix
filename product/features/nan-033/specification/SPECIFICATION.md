# nan-033 Specification — T1 confirms existing evidence instead of re-running it

Source: `SCOPE.md` (GH #1156). `DECISIONS.md` D-001 to D-037 is binding and wins over this file. Risks: `SCOPE-RISK-ASSESSMENT.md` (SR-xx).
This file states outcomes. Mechanisms are in `architecture/ARCHITECTURE.md` and its ADRs (`architecture/ADR-INDEX.md`).

## Objective

T1 stops re-running gates on code and tests that a passing full run has already proven: first for docs-only commits on a PR (D-002), second for merge pushes to `main`. A shortened run only confirms that nothing but non-code changed since that full run. The evidence is always the full run (D-005). Any change to code or tests, or any doubt, still gets a full run (D-003).

## Domain Models

### Terms

| Term | Meaning |
|---|---|
| **HEAD** | The commit under test: the run's SHA in CI, the local `HEAD` for `t1-evidence` |
| **Non-code path** | A path matched by `scripts/ci/noncode-paths.txt`. `.github/**`, `scripts/ci/**` and `justfile` are always code |
| **Same code** | Two commits whose content differs by nothing, or only by non-code paths. Ancestry is irrelevant (D-011) |
| **Gate job** | A registry job with mode `gating` or `warn`. `scope`, `t1-verdict` and report-only jobs are not gate jobs |
| **Full run** | A T1 run in which every gate job cell ran and succeeded |
| **Scope-skip** | Existing outcome: the whole change set is non-code against its base. No gate ran. Exit 3 in `t1-evidence`. Unchanged |
| **Shortened run** | New outcome: the change set contains code, but a source run with the same code is proven, so no gate runs. Outcome value `carried`. Also called the *confirming run* where it is cited |
| **Moment of the shortened run** | Start of the `scope` job in the run's latest attempt, as GitHub reports it (ADR-003 #6277) |
| **Source run** | The full run that a shortened run names and that readers cite as the evidence |
| **Qualifies** | Meets every row of the qualification table below |
| **Newer** | Said of a failed attempt: not shown to be older than the source. It is older only if it has finished and its end lies before the source's earliest gate start. Its end is the latest end of its gate jobs that were not skipped. If a gate job is missing from the list or has no end time, or none is listed, its end is the attempt's last update (`updated_at`). Without a usable time it counts as newer, and so does an unfinished attempt with a failed gate. Creation order is not used, so a re-run of an older run can count, if that run is within the 7 days of Q6 (D-028, ADR-002 #6308) |
| **Disqualifying run** | A newer run on the same code that voids a source (table row Q6) |
| **Lookup** | The search for a qualifying source in the scope job |
| **Readers** | `just t1-evidence` and `just t1-main-status` |
| **Cache-key input** | Anything that changes the key of a cache that `main` saves for PRs: the Rust caches or the model cache (FR-16) |

### Relationships

- A shortened run names exactly one source run. A source run can support many shortened runs.
- A source is never a shortened run or a scope-skip, so references never chain (AC-04).
- Three outcomes are green: `full`, `scope-skip` and shortened. They are distinct in the verdict, the record and the readers.

### Qualification rules

One rule set, used by the lookup and both readers (SR-14, ADR-002 #6308). Only the error policy differs: the lookup falls back to a full run, the readers exit non-zero.

| # | Rule | Decision |
|---|---|---|
| Q1 | Origin: workflow `t1.yml`, this repository, event `push` or `workflow_dispatch`. Never a fork | D-010 |
| Q2 | Result: the latest attempt completed with success at full scope; every gating and warn cell is green in the job list | D-010 |
| Q3 | Record: its `t1-gates.json` can be read, is well formed, says `full` and agrees with the run and its job list | D-010 |
| Q4 | Content: same code as HEAD | D-011 |
| Q5 | Age: at most 7 days, from the earliest start among its gating and warn jobs. The lookup judges at the time of the lookup; readers judge as of the moment of the shortened run | D-012, D-020, D-022 |
| Q6 | No disqualifying run: no newer `t1.yml` run on the same code, created within 7 days before the moment of judging or later, that (a) failed after gate jobs ran, or (b) was cancelled or is unfinished, with a failed gate job. If its latest attempt is not a success, each of its attempts is judged. A failure in `scope` alone does not count, nor does a run whose latest attempt passed. Readers include failures up to now; the 7 days count back from the moment of the shortened run | D-010, D-021 to D-023, D-026 to D-030 |
| Q7 | Negative proof: if HEAD needs the full negative proof, the source's record has `full_proof: true` | D-015 |

Clarifications. They include the nine readings of `ARCHITECTURE.md` section 14, which the human accepted (D-026 to D-029). Most only add full runs or refused citations. Three can also accept a source that another reading would refuse; they are marked **accepts more**.
- `t1-verdict` runs with `always()` and can conclude `failure` in a cancelled run or a scope failure. It is not a gate job and never disqualifies by itself.
- A commit is *missing* only if the remote says that this SHA does not exist. The missing commit of a newer failed run counts as the same code (SR-05); a source with a missing commit is refused, also when its tree id equals HEAD's (SCOPE AC-07, D-025). Any other fetch failure means that the check cannot be made (FR-19).
- If it cannot be shown that every newer run was seen, the source does not qualify (SR-04).
- "Newer" goes by end time, not creation (see Terms). This can refuse more: an older run that overlaps the source or is re-run later can disqualify it, if it was created within the 7 days of Q6 (D-028, D-030). **Accepts more:** a source that is re-run completely after another run on the same code failed is the later result and qualifies. A partial re-run does not get this, because its unrepeated gates keep their old start.
- An unfinished newer run counts like a cancelled one: only with an already failed gate. D-023 names only cancelled runs.
- In a cancelled or unfinished run, a *failed gate* is any conclusion except `success`, `skipped` and `cancelled`, so `timed_out` counts. D-023 names only `failure`.
- Each attempt of such a newer run is judged with its own conclusion and jobs. A re-run that was cancelled or has not finished does not hide an earlier failure (GAP-1).
- **Accepts more:** a newer run that failed and then passed on a re-run does not disqualify (D-029). A flaky pass can hide a failure this way (SR-09). Side effect: re-running the failed run until it passes also clears a D-022 block, not only a dispatch.
- Every run conclusion other than `success` and `cancelled`, also an unknown one, counts as failed unless every gate job is listed as `skipped` (GAP-6). A `startup_failure` lists no jobs, so it is a failure, placed in time by its last update: it disqualifies the sources before it, and the next full run, or a passing re-run of the failed run, clears it (GAP-7, D-029). D-021 speaks only of runs in which gate jobs ran.
- **Accepts more:** a source that was re-run completely after the shortened run is judged by its live attempt and accepted: it is a newer full pass on the same commit, within the age limit (GAP-3). Accepted in D-029. In the lookup, a start in the future is unusable.
- A run that is green except for a running report-only `latency` cell is not completed and is no source yet. On a branch a docs push cancels it (D-008), and the new run is full (GAP-5).
- If any gate job ran in an earlier attempt of the same run, whatever its result, the run is full. Otherwise "Re-run all jobs" on a failed full run could turn it green from an older source. An earlier attempt that cannot be read counts as one that ran gates (ADR-003).
- A run is never its own source.

## Functional Requirements

### Deciding (scope job)

- **FR-01** The existing scope classification runs first and is unchanged. Only when it says code does a push run look for a source. A fully non-code change stays a scope-skip. (AC-14)
- **FR-02** The lookup has exactly two results: one source proven by Q1 to Q7, or "full run" with a printed reason. No lookup error, timeout or malformed answer can fail the scope job or select a shortened run. (AC-07, AC-20)
- **FR-03** The lookup has its own time limit, below the scope job's 5 minutes. A lookup that hangs ends at that limit with a full run. The limit is 120 s; the environment can only lower it, for tests (ADR-001 #6303). (AC-20)
- **FR-04** With a proven source, no gating, warn or report-only job runs. On `main`, no build job runs either. (AC-01, AC-02)
- **FR-05** "Same code" is decided by the existing classifier and allowlist in `scripts/ci/change-base.sh`. No second definition is introduced. (AC-06)
- **FR-06** `workflow_dispatch` always runs in full. Fork PR runs never do a lookup and behave as today. (AC-08, AC-09)
- **FR-07** No input, label, variable, commit text or other caller-supplied value can force a shortened run or choose its source. (AC-09)
- **FR-08** `one-method-guard` runs on HEAD in every shortened run. A violation makes the verdict red and names the file. (AC-05)
- **FR-09** On `main`, a push that changes a cache-key input runs in full, whatever sources exist. The comparison is with the state before the push. If that state is missing or unusable, the push runs in full. If T1 on the state before the push did not succeed, a shortened run warns in log and summary that `main`'s caches may be cold and names the fix, a T1 dispatch on `main` (SR-11, ADR-005 #6309). (AC-02, AC-17)
- **FR-10** `just t1-scope` as used by `t1-macos.yml` and `just ci-pr` is never shortened: the lookup does not affect them. Their decision is the same as before, with one exception that comes from the allowlist line of D-017 (FR-26): a change that touches only `product/process-findings/**` and other allowlisted paths is non-code there too. (D-009, D-017, SR-16)
- **FR-11** A re-run of a shortened run gives a green check only from a source that qualifies at the time of the re-run (SR-19, ADR-003 #6277). (AC-27)
  - "Re-run all jobs" on a shortened run makes a new lookup: it names a qualifying source or runs every gate.
  - A re-run of a shortened run that does not repeat the scope job, such as `t1-verdict` alone, is red and says to use "Re-run all jobs" or dispatch T1.
  - A run in which a gate job ran in any earlier attempt is never shortened. Partial re-runs of full runs work as today.

### Verdict and record

- **FR-12** `t1-verdict` gets one added row in its closed table: scope succeeded, a complete source is named and every gate was skipped gives green with the new outcome. Every other combination stays red, including: a source named but a gate ran; gates skipped with an incomplete source or none; a source chosen in another attempt than the verdict's; a source named together with a scope-skip. (AC-10)
- **FR-13** A shortened run writes its own `t1-gates.json` with the new outcome. Record, log and run summary all contain the source's run id, attempt and SHA, and the shortened run's own SHA. The record also holds the run attempt, the attempt that chose the source, and the diff base, which readers need for FR-11 and Q7. (AC-03)
- **FR-14** The summary says that no gate ran here and that the evidence is the source run. (AC-03, D-005)
- **FR-15** `actions: read` is granted to the scope job only. Both callers grant what the scope job asks for. All other T1 jobs keep `contents: read`. (AC-21)

### Cache-key inputs

- **FR-16** The cache-key input list is `scripts/ci/rust-cache-paths.txt` (SR-10, D-024, ADR-005 #6309). It covers: `scripts/ci/model.lock`, the key of the model cache; every `Cargo.toml`, `Cargo.lock`, `.cargo/**` and `rust-toolchain` file; the `justfile` (`rust_pin`); every file in CI that puts an environment variable starting with `CARGO`, `CC`, `CFLAGS`, `CXX`, `CMAKE` or `RUST` into a T1 job's environment; and the `rust-cache` step (version and inputs). Whole files are matched: matching too much is allowed, matching too little is not. A test pins the list and the `rust-cache` version it was derived from. (AC-02, AC-17)

### Readers

- **FR-17** For a HEAD with a shortened run, `just t1-evidence` checks Q1 to Q7 itself. It does not rely on the shortened run being green or on its record alone. (AC-11, AC-12)
- **FR-18** On success it exits 0 and prints the source run (id, attempt, SHA, every cell) as the evidence, HEAD's SHA, and the shortened run as the confirming run. The marker line contains both SHAs. (AC-11)
- **FR-19** On any failed check it exits non-zero with the reason (GAP-2, ADR-002 #6308). (AC-12, AC-22)
  - Exit 1, a rule is not met. This includes a commit that the remote says does not exist: a missing source commit is refused, the missing commit of a newer failed run counts as the same code. The message names the fix: dispatch T1.
  - Exit 2, the check cannot be made: a `git fetch` that fails for any other reason (network, authentication, unknown message), a GitHub API error, an incomplete run list, or a source record that cannot be downloaded. For a missing or expired record the message names the fix: dispatch T1.
  - If the source was re-run after it was cited, its live latest attempt is judged and cited, and the recorded attempt is printed too.
- **FR-20** `just t1-main-status` passes over proven scope-skips as today. If the next run is a shortened run, it is the answer: green only if its source qualifies, with both runs printed. An unproven one (`FAIL unproven-source`) is never green and never passed over for an older run. (AC-13)
- **FR-21** The ancestry and untested-code checks of `t1-main-status` apply to the shortened run's SHA. The source is compared by content only (SR-18). (AC-13)
- **FR-22** A disqualifying run that appears after the shortened run makes both readers fail, until a T1 dispatch gives a new full run, or the failed run is re-run and passes (D-022, D-029). (AC-12, AC-13)
- **FR-23** For Q7 the readers use the diff base that the shortened run recorded, after checking it: a readable commit and a strict ancestor of that run's SHA. For a commit not yet on `main` it must also equal the merge-base with `origin/main`. A base that fails these checks, or equals the run's SHA, makes the reader fail; it is never read as "no negative proof needed" (SR-13, ADR-004 #6278). (AC-19)
- **FR-24** Age alone never voids a citation that was valid as of the shortened run. (AC-22)
- **FR-25** Results for full runs and scope-skips are unchanged in `t1-verdict`, `t1-evidence` and `t1-main-status`. The `CI machinery` and macOS lines are still printed. (AC-14)

### Allowlist, process text, ADRs

- **FR-26** `product/process-findings/**` is added to `scripts/ci/noncode-paths.txt`. No other line is added. (AC-23)
- **FR-27** The two process texts are changed exactly as in "Proposed process wording" below, approved in D-032. Delivery applies it. (AC-24)
- **FR-28** ADRs #6228, #6225, #6101, #6080 and #6078 are amended in the same change (now #6288, #6310, #6283, #6311 and #6285). #6234 is not. The amendment of #6101 covers comparing branch content with a proven source, and the caller rule of `t1-range.sh` (SR-17). (AC-18)

## Non-Functional Requirements

| ID | Requirement | Target |
|---|---|---|
| NFR-01 | Lookup time | At most 120 s, plus 5 s to end a hanging process. Pinned by a test |
| NFR-02 | Cost of a shortened run | 2 jobs (`scope`, `t1-verdict`), against about 79 job-minutes for a full run |
| NFR-03 | Cost when no source is found | At most 125 s added to a full run |
| NFR-04 | No false green | Each case in AC-04, AC-06, AC-07, AC-08, AC-10, AC-12, AC-19 and AC-27 has its own test that fails if the rule is removed |
| NFR-05 | Security | Read-only token, no secrets, no `pull_request_target`. API data, record fields and file names are untrusted: validated before use and escaped when printed |
| NFR-06 | Compatibility | Records from before this change stay readable; existing full-run and scope-skip results do not change |
| NFR-07 | Traceability | The source's attempt number is shown wherever the source is cited (SR-09) |

## Acceptance Criteria

IDs and meaning are those of `SCOPE.md`. Verification types: **fixture** (`ci-selftest`), **real** (GitHub run on this feature's PR), **stand-in** (stand-in main, #6105), **review**, **post-merge**.

| AC | Criterion | Verification |
|---|---|---|
| AC-01 | On a same-repo PR branch, a push that differs from a qualifying source only by allowlisted paths runs no gating, warn or report-only job; `t1 / t1-verdict` is green | real: job list of the docs-only commit (AC-15) |
| AC-02 | A push to `main` with the code content of a qualifying source runs only `scope` and `t1-verdict`, and is green; also when the PR head's own run was shortened. Exception: a changed cache-key input gives a full run | stand-in: job lists of both merges; fixture: each input in FR-16 gives a full run, with one case for `scripts/ci/model.lock` (D-024) |
| AC-03 | A shortened run records source run id, attempt and SHA, and its own SHA, in log, summary and machine-readable record | fixture on all three; real: inspect one run |
| AC-04 | A shortened run or a scope-skip is never accepted as a source | fixture: both as the only candidate give a full run, and both readers fail. real: two docs-only commits in a row name the same full run |
| AC-05 | `one-method-guard` runs on HEAD in every shortened run; a violation is red | stand-in: docs-only commit with a retired command form, on top of a qualifying source |
| AC-06 | Any difference in a path that is not allowlisted gives a full run | fixture, one case each: test file, workflow, `scripts/ci/**`, `justfile`, allowlist, rename out of `crates/`, code commit below a docs-only tip. real: the code commit of AC-15 |
| AC-07 | A full run, not a red or green shortcut, for every missing, failed, cancelled, incomplete, running, disqualified, too old, unrecorded or unreadable source, and for every API or git failure | fixture: one case per condition in SCOPE AC-07, plus incomplete run list, partial re-run age, a candidate with only `latency` still running, a missing commit and a fetch that fails for another reason. A missing source commit with a tree id equal to HEAD's is refused (D-025). Failure cases use a real failing command, not only a stubbed result (#4876) |
| AC-08 | A run from a fork, another workflow or another event is never a source; fork PR runs never take the shortened path | fixture per case |
| AC-09 | `workflow_dispatch` always runs in full; nothing can force a shortened run or choose its source | fixture: dispatch with a qualifying source, and each environment variable a caller could set. real: one dispatch on the branch |
| AC-10 | `t1-verdict` is green for a shortened run only if scope succeeded, named a complete source, and every gate was skipped; anything else is red | fixture: table of all combinations, each source field missing in turn, and a source chosen in another attempt |
| AC-11 | For a HEAD with a shortened run, `just t1-evidence` checks every source condition itself, then exits 0, cites the source, lists its cells, and names both SHAs and the confirming run | real: output on this PR's docs-only commit; fixture |
| AC-12 | `just t1-evidence` fails if any part of the check fails, even if the shortened run is green, including a disqualifying run after it | fixture: one case per Q rule, with a green shortened run; missing source commit gives exit 1, failed fetch gives exit 2 |
| AC-13 | `just t1-main-status` answers from the source when the newest run that is not a scope-skip is shortened, and prints both; a later disqualifying run makes it red until a T1 dispatch passes, or the failed run is re-run and passes (D-029); an unproven one is never green and never passed over | stand-in for the green case; fixture for the later failure, the dispatch and the passing re-run that clear it, and the unproven run with an older green full run behind it |
| AC-14 | Full-run and scope-skip results are unchanged in all three readers | existing tests pass unmodified, apart from fixtures that must list a new field; the diff of those tests is reviewed |
| AC-15 | Part (a) is shown on this PR: full run, then docs-only commit shortened, then code or test commit in full | real: three run ids |
| AC-16 | Part (b) is shown on a stand-in main, including a merge whose PR head had a shortened run | stand-in: run ids and the byte check of #6105. The PR branch is deleted before the merge's lookup, and the log shows that the source commit was fetched by SHA |
| AC-17 | On the stand-in main, a push that changes a cache-key input runs in full although a source with equal content exists | stand-in: run id, and the id of the source that was not used |
| AC-18 | #6228, #6225, #6101, #6080 and #6078 are amended in the same change; #6234 is unchanged | review: `ADR-INDEX.md` lists #6288, #6310, #6283, #6311 and #6285 as their current versions |
| AC-19 | If HEAD needs the full negative proof, a source without `full_proof: true` is rejected and T1 runs in full; `t1-evidence` makes the same check | fixture: `false`, `null` and missing, in the lookup and the reader; reader cases with HEAD on `main`, and with a recorded base that equals the run's SHA, is no ancestor, or differs from the merge-base (SR-13) |
| AC-20 | The lookup has its own limit, shorter than 5 minutes; when it runs out, T1 runs in full and the check is not red | fixture with a lookup that really hangs; the test measures that it ends within the limit |
| AC-21 | `actions: read` is granted to the scope job only; every other job keeps `contents: read`; fork PR runs still start | fixture: permissions in all three workflow files. real: a same-repo run starts and reads a record. Fork start stays unproven until a real fork PR runs; the evidence says so, and the human owns it through the PR checklist (SR-02, D-035) |
| AC-22 | A source within the age limit as of the shortened run does not become too old for readers later; the other conditions still apply and its record must be downloadable | fixture: read 30 days later gives exit 0; same with the record gone gives exit 2 and the fix; a source re-run completely after the shortened run gives exit 0 and prints both attempts |
| AC-23 | A change that touches only `product/process-findings/**` and other allowlisted paths is non-code; the path is deleted before gates | fixture on the classifier and the prune, code-root check included; the same classifier result applies to the macOS scope |
| AC-24 | The wording at `uni-validator.md:151` and `uni-delivery-protocol.md:398` accepts a cited source SHA that differs from HEAD and still requires a fresh `just t1-evidence` on HEAD; changed only after human approval | review: approved in D-032; the diff equals the approved text |
| AC-25 | The first real merge that qualifies is shortened on `main`, and `just t1-main-status` answers from its source | post-merge: owned by the human, through the PR checklist (D-035) |
| AC-26 | The first real push to `main` that changes a cache-key input, `scripts/ci/model.lock` included (D-024), runs in full and saves the Rust and model caches under the new keys | post-merge: owned by the human, through the PR checklist (D-035) |
| AC-27 | "Re-run failed jobs" or "Re-run all jobs" on a shortened run never gives green from a source that the rules would refuse at the time of the re-run | fixture: "all jobs" with a source that has since become too old and one since disqualified gives a full run; the verdict alone is red; a full run re-run with an older source present stays full, for an earlier attempt that failed, was cancelled or cannot be read. real: re-run of `t1-verdict` alone (red), then "Re-run all jobs" |
| AC-28 | A newer run that failed only in the scope job, or was cancelled with no failed gate, does not disqualify a source | fixture: both, with `t1-verdict` concluded `failure`; counter-cases disqualify: failed gate, `timed_out` gate, unfinished run with a failed gate, failed attempt followed by a cancelled or unfinished one, unknown conclusion, `startup_failure` after the source or without a usable time, older run created within 7 days, re-run later and failed. Not disqualifying: a failed attempt followed by a passing one (D-029), a run created more than 7 days before that is re-run and fails (D-030), and a failure or `startup_failure` that ended before the source's earliest gate start |

This PR's own merge changes files on the cache-key list, so it runs in full on `main`; AC-25 needs a later merge. AC-25 and AC-26 are never reported as proven before merge (SR-20). The delivery session writes the PR checklist for AC-25, AC-26 and the fork PR start; the human confirms it on the first real runs (D-035). If CI machinery changes after a stand-in proof, the freshness rule of #6105 applies.

## User Workflows

1. **Author adds documents to a proven PR.** Push; `scope` proves the source, `t1-verdict` is green; the summary names the full run. `just t1-evidence` cites that run.
2. **Author pushes code, or no source is proven.** Every gate runs, as today. The scope log says why no source was used.
3. **Merge to `main`.** Proven content: shortened. Changed cache-key input or a direct push with new code: full.
4. **Gate 3c.** The validator runs `just t1-evidence` on the current HEAD and attaches the output. The cited SHA may be the source's.
5. **"Is `main` green?"** `just t1-main-status` prints the shortened run and its source. If a later failure on the same code voids it, dispatch T1 on `main`, or re-run the failed run until it passes.
6. **Someone wants a fresh sample.** Dispatch T1. It always runs in full.
7. **A shortened run hit a runner fault.** Use "Re-run all jobs". Re-running only the verdict stays red.

## Proposed process wording (AC-24, D-018)

Approved by the human as drafted (D-032). Delivery applies it; design edits neither file.

### `.claude/agents/uni/uni-validator.md`, line 151

Current:

```
   - `just t1-evidence` → attach output (run ID, attempt, every cell; verdict success on `headSha` = HEAD; every gating cell in the T1 registry success (Linux and Windows)). No run on HEAD, SHA mismatch, missing cell, or non-success gating cell = FAIL (blocker). A macOS result is never a missing cell.
```

Proposed:

```
   - `just t1-evidence` → run it fresh on the current HEAD and attach output (run ID, attempt, every cell; T1 verdict success on `headSha` = HEAD; every gating cell in the T1 registry success (Linux and Windows)). If the run on HEAD was shortened, the output cites an earlier full run as the evidence. That run's SHA may differ from HEAD: accept it only if the command exits 0 and names HEAD, the confirming run on HEAD and the cited run. No run on HEAD, a cited SHA that differs from HEAD in any other case, missing cell, or non-success gating cell = FAIL (blocker). A macOS result is never a missing cell.
```

### `.claude/protocols/uni/uni-delivery-protocol.md`, line 398

Current:

```
    - Run `just ci-pr` and `just t1-evidence` on HEAD; both must pass, `t1-evidence` under the shared rule (blockers: no run, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated)
```

Proposed:

```
    - Run `just ci-pr` and `just t1-evidence` fresh on the current HEAD; both must pass, `t1-evidence` under the shared rule (blockers: no run on HEAD, SHA mismatch, missing cell, non-success gating cell, `gh` unauthenticated). A cited SHA that differs from HEAD is not a mismatch when `t1-evidence` exits 0 and names HEAD, the confirming run on HEAD and the earlier full run it cites
```

The shared rule itself ("exit 0 is the pass") needs no change. No other text under `.claude/` was found that rejects a SHA difference. Procedure #6265 in Unimatrix says that a rebase voids the citation; it is reviewed after merge (SR-22).

## Constraints

- `t1 / t1-verdict` stays the only required check, keeps its name and always reports.
- No new way to get green on an untested code change (D-003).
- `needs` of `t1-verdict` equals the registry's jobs; a new job needs a registry entry (#6285).
- No `pull_request_target`, no secrets, read-only token on every T1 trigger (#6311).
- CI logic runs only through `just` recipes. No `${{` inside `run:`.
- `scripts/ci/change-base.sh` keeps the only allowlist parser and classifier.
- The scope job keeps its 5 minute limit.
- The trust argument needs `.github/**`, `scripts/ci/**` and `justfile` to stay always-code.
- `t1-gates.json` expires after 90 days. After that a citation fails and T1 must be dispatched.
- This PR changes CI machinery, so `t1-evidence` prints `CI machinery changed` on it, also for a shortened run.
- The main branch name stays a pinned constant in its known places, so the stand-in method works (#6105).
- Agent, skill and protocol text changes only at the two places above, with human approval.

### Accepted residuals (not defects)

Branch caches are not cross-checked on `main` (D-016). A flaky pass gets no second sample on `main`. A later flaky failure can turn `t1-main-status` red until a dispatch or a passing re-run of the failed run (D-022, D-029). A PR can still weaken its own gates (nan-031 D-033). Runner image, npm and advisory drift can be hidden for up to 7 days.

### A re-run of an old run is not seen (D-030)

A run created more than 7 days before the moment of judging, re-run now and failing on the same code, does not disqualify a source. Accepted: it is rare, and a search for such runs costs time in every lookup.

### Cold caches on `main`

- **After a failed or cancelled key-change run (SR-11).** The caches can stay cold until a T1 dispatch. This follows from D-007, which compares with the state before the push. FR-09 adds a warning (D-033).
- **After an eviction (GAP-4). Accepted in D-031.** GitHub evicts caches after 7 days without use, or when storage exceeds 10 GB. Today the next full run on `main` saves them again; a shortened one does not. Effect: slower PR runs, no effect on correctness. Noticed by `cache cold` in `just t1-evidence` on PR runs and by `just ci-cache-usage`. Fix: a manual T1 dispatch on `main`. The design has no mechanism for it.

## Dependencies

- **Changed:** `.github/workflows/t1.yml`, `t1-pr.yml`, `t1-jobs.yml`; `scripts/ci/` scope, verdict, evidence, main-status and shared run/`gh` helpers with their tests; `scripts/ci/noncode-paths.txt`; a new `scripts/ci/rust-cache-paths.txt`; one new recipe in the `justfile`. No Rust crate changes.
- **`t1-gh.js`:** ends the process on any `gh` error and has no time limit, so the lookup cannot use it as it is (SR-03).
- **External:** GitHub Actions REST API (runs, jobs, artifacts), the `gh` CLI, `Swatinem/rust-cache` v2.9.3 (cache-key rules). That `actions: read` is enough to download `t1-gates` is not yet proven on a real run; if it is not, every push runs in full.
- **ADRs:** nan-033 ADR-001 to ADR-005 (#6303, #6308, #6277, #6278, #6309); amended #6283, #6311, #6285, #6288, #6310 (were #6101, #6080, #6078, #6228, #6225); #6234, #6105, #6117 (binding, unchanged).

## NOT in scope

- Per-gate reuse or per-gate scoping.
- Any change to the required check.
- Shortened runs for fork PRs or `t1-macos.yml`.
- Changes to cache save rules or to which runs are cancelled.
- A build for `main` commits (D-019; nan-027 #1066).
- Changes to how a fully docs-only PR or push is handled.
- Preventing a PR from editing its own gates, and detecting runner-image drift (nan-029 #1068).
- Replacing `just ci-pr`.
- Any allowlist line other than `product/process-findings/**`.
- Any process text other than the two lines above.

## Open Questions

Settled:

| Question | Answer | ADR |
|---|---|---|
| OQ-S1 What makes a run "newer"? | When it ended, not when it was created. A failed attempt counts unless it is shown to be older than the source | ADR-002 #6308 |
| OQ-S2 Source re-run after it was cited? | The live latest attempt is judged and cited, the recorded one printed if it differs. The re-run of a full run is always full, so a source never becomes a shortened run. If it no longer passes, the citation fails | ADR-002 #6308, ADR-003 #6277 |
| OQ-S3 Failed cache-key run (SR-11)? | The comparison stays with the state before the push (D-007); a warning makes a cold cache visible | ADR-005 #6309 |
| SR-13 Negative-proof base on `main` | The base the shortened run recorded, after checks | ADR-004 #6278 |
| SR-10 Cache-key inputs | `scripts/ci/rust-cache-paths.txt` | ADR-005 #6309 |
| SR-19 Re-runs, moment of the shortened run | Valid only in the attempt that chose the source; moment is the start of its scope job | ADR-003 #6277 |

None open. Decided at design review: the nine readings (D-026 to D-029), equal tree id (D-025: refused), GAP-4 (D-031), process wording (D-032).
