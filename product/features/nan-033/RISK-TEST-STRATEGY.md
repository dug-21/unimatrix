# Risk-Based Test Strategy: nan-033

GH #1156. Inputs: `SCOPE.md`, `DECISIONS.md` (D-001 to D-037, authoritative), `architecture/ARCHITECTURE.md`, nan-033 ADRs #6303 (ADR-001), #6308 (ADR-002), #6277 (ADR-003), #6278 (ADR-004), #6309 (ADR-005), `specification/SPECIFICATION.md`, `SCOPE-RISK-ASSESSMENT.md`. `#NNNN` is a Unimatrix entry.

**Proof types.** *Fixture*: `ci-selftest`, driving the real recipe. *Real*: a GitHub run on this feature's PR. *Stand-in*: stand-in main (#6105). *Post-merge*: follow-up, never reported as proven before merge. Expected markers of real runs are written down before the push (#6128).

**Direction of error.** A false green (untested code passes) is High. A red check caused by the lookup is High. An unnecessary full run is Low, unless it is permanent and silent: then the feature has no effect and nobody notices.

**[GAP-n]** marks a point raised by this strategy. All are settled. See "Design Gaps".

## Unproven Assumptions That Need Proof

| ID | Assumption | If wrong | Required proof | Risk |
|---|---|---|---|---|
| UA-1 | `actions: read` allows the `t1-gates` download and the run and job lists from the scope job | Every push runs in full: safe, but no benefit | Real: the first docs-only commit is shortened. That is only possible after a download with this token. Cite the run | R-05 |
| UA-2 | A lookup takes 15 to 35 s | Near 120 s: every full run starts 2 minutes later and lookups end at the limit, with full runs | Real: record the step time of a hit, a miss on a code push, and a miss with several failed runs in the window. Compare with the estimate and the limit | R-06 |
| UA-3 | A fork PR run still starts with the new permission block | Fork PRs never get the required check | Fixture: permissions in all three files. The start itself stays **unproven** until a real fork PR runs; the evidence says so | R-05 |
| UA-4 | The unauthenticated `git fetch origin <sha>` works inside the scope job (`persist-credentials: false`), also for commits on no branch | Every source must be readable, even with an equal tree id. After a merge the PR head is often on no branch, so merges to `main` would run in full: safe, but part (b) has no benefit | Stand-in: delete the PR branch before the lookup of the merge runs; the merge is still shortened. The architecture has shown the fetch only outside the scope job | R-10 |
| UA-5 | A step ended by `timeout` leaves no child that delays the step | The limit does not hold | Fixture with a real hanging grandchild that ignores TERM | R-04 |

## Risk Register

| Risk ID | Risk Description | Severity | Likelihood | Priority |
|---------|-----------------|----------|------------|----------|
| R-01 | A source rule is missing, wrong or bypassed, so untested code gets a green check | High | High | Critical |
| R-02 | A failure on the same code is hidden because only the latest attempt of a run is read | High | Med | High |
| R-03 | The run list is incomplete or stale, so a newer failure is missed | High | Med | High |
| R-04 | A lookup error, hang or partial output makes the check red or selects a shortened run | High | High | Critical |
| R-05 | The permission change stops runs from starting, or does not allow the record download | High | Med | High |
| R-06 | The lookup is slow or always ends in "full run", silently | Med | Med | Medium |
| R-07 | A re-run of a shortened or failed run gives green from an old decision | High | Med | High |
| R-08 | The verdict accepts a contradictory or incomplete `carried` result | High | Med | High |
| R-09 | The negative-proof need is judged from a wrong base, so a source without the proof is accepted | High | Med | High |
| R-10 | An unreadable commit is judged wrongly: a transient fetch error reads as "same code" | Med | Med | Medium |
| R-11 | "Same code" is wrong: hidden code commit, rename, always-code path, or a new classifier definition | High | Low | Medium |
| R-12 | `t1-evidence` cites a source it did not check, or refuses a valid one | High | Med | High |
| R-13 | `t1-main-status` is green on an unproven shortened run, or passes over it | High | Med | High |
| R-14 | Times are misread: age from the wrong job, a source younger than the shortened run, missing times | High | Med | High |
| R-15 | The record belongs to another attempt than the job list, or the source is re-run while cited | Med | Med | Medium |
| R-16 | A cache-key input is missing from the list, so later PRs start cold | Med | Med | Medium |
| R-17 | `main` caches are evicted, or a key-change run failed, and no run saves them again (accepted, D-031) | Med | Low | Low |
| R-18 | A run whose verdict is green is not yet a source, because report-only `latency` is still running | Med | Low | Low |
| R-19 | Shared code changes behaviour elsewhere: `t1-scope`, macOS, `ci-pr`, `negative-proof-scope`, `ci-cache` | High | Low | Medium |
| R-20 | Existing full-run or scope-skip results change in a reader or the verdict | High | Low | Medium |
| R-21 | Untrusted API text, record fields or file names are executed, or forge a marker line | High | Low | Medium |
| R-22 | The new allowlist line hides a test or fixture from every gate | Low | Low | Low |
| R-23 | Proof on the stand-in main is stale, or claims more than it shows | Med | Med | Medium |
| R-24 | Process text and the tool disagree about a differing SHA | Med | Med | Medium |

## Risk-to-Scenario Mapping

### R-01: A source rule is missing, wrong or bypassed
**Severity**: High. **Likelihood**: High: about twenty separate conditions, and gate-integrity claims have been wrong before after review (#4876, #5180).
**Impact**: Untested or failed code is merged with a green required check.

**Test Scenarios**:
1. Per rule Q1 to Q7: a fixture in which only that rule is broken gives a full run in `just t1-carry`. Each test is seen red once with the rule removed (NFR-04).
2. Origin: fork head repository, other workflow path, event `pull_request`, event `schedule`: each refused.
3. Result: failed, cancelled, running, one warn cell red, one cell missing, one duplicate cell, unmapped job: each refused.
4. A shortened run and a scope-skip as the only candidates: full run. Two docs-only commits in a row name the same full run (real).
5. Newer failure: gate failed (refused); gate `timed_out` or an invented gate conclusion in a cancelled run (refused); unfinished run with a failed gate (refused); unfinished run whose gates have no conclusion yet (accepted); only `scope` failed (accepted); cancelled with only `t1-verdict` at `failure` (accepted); cancelled with a failed gate (refused).
6. An older run, created within 7 days, that is re-run later and then fails disqualifies the source (OQ-S1, D-028, D-030).
7. `workflow_dispatch` with a qualifying source, and each caller-settable environment variable: full run.
8. Run conclusion classes (ADR-002): `failure`, `timed_out`, `action_required`, `stale`, `neutral` and an invented value each disqualify if a gate job is not listed as `skipped`, and do not if all are. A run that lists no gate job is in scenario 9.
9. `startup_failure` on the same code, no job listed (GAP-7). `updated_at` before the source's earliest gate start: accepted. After it: refused. No usable `updated_at`: refused. T1 has no `startup_failure` run so far (checked 2026-12-27), so this fixture is labelled synthetic.
10. The sequence of scenario 9: full run, `startup_failure`, document push (full run), next document push (shortened, names the newer full run).
11. Real: a code commit after a shortened run executes every gate.

**Coverage Requirement**: Every row of Q1 to Q7 has its own failing case in the lookup and in the reader, plus the counter-cases of AC-28. Fixtures of cancelled and failed runs come from real runs, not from invented mixes (#6249).

### R-02: A failure is hidden by a re-run
**Severity**: High. **Likelihood**: Med: partial re-runs are normal here, and a new push cancels the run in progress.
**Impact**: If another run were judged by its latest attempt only, this would pass: source S passed. Later, run R on the same code fails a gate. Someone starts "Re-run failed jobs" and then pushes a document, which cancels R. R then reads "cancelled, no failed gate", although the newest completed result is a failure. ADR-002 therefore judges R attempt by attempt when its latest attempt is not a success.

**Test Scenarios**:
1. R: attempt 1 with a failed gate, attempt 2 cancelled before any gate ended: disqualifies.
2. The same with attempt 2 running, and with attempt 2 queued: disqualifies.
3. R: attempt 1 failed, attempt 2 passed: does not disqualify (reading 9, accepted in D-029). A flaky pass can hide a failure this way.
4. R with three attempts: failed, cancelled, cancelled: disqualifies. All three cancelled without a failed gate: does not.
5. The failed attempt ended before S's earliest gate start, and only the later, harmless attempt after it: does not disqualify. Time and result are taken from the same attempt.
6. An earlier attempt that cannot be read: full run in the lookup, exit 2 in a reader.
7. Scenarios 1 to 3 through `just t1-evidence`.
8. Side effect on D-022 blocks (D-029): R fails after a shortened run, so both readers are red. R is re-run: still red while the re-run is unfinished or cancelled, green once it passes, without a dispatch.

**Coverage Requirement**: Every attempt history above runs through `just t1-carry`; scenarios 1 to 3 also through a reader. Fixtures keep the per-attempt conclusions of a real re-run (run 52004967031).

### R-03: Incomplete run list
**Severity**: High. **Likelihood**: Med
**Impact**: A missed newer failure is a false green (SR-04).

**Test Scenarios**:
1. `total_count` larger than the unique ids read: full run in the lookup, exit 2 in the readers.
2. The current run (lookup) or the shortened run (reader) is missing from the list: not proven.
3. The disqualifying run is only on page 2; a duplicate id across pages with a matching row count is still detected as incomplete.
4. A range of 1,000 or more runs is split. Required for readers: they list from 7 days before the shortened run until now. At the measured 139 runs per week, a reader reaches 1,000 after about 6 weeks, inside the 90 days a citation may last.
5. A run created 6 days ago, re-run today and failed, is found.

**Accepted residual (D-030)**: a run created more than 7 days before the moment of judging, re-run now and failing on the same code, does not disqualify a source. No test covers it.

**Coverage Requirement**: Each way to lose a row is a separate case that ends in "not proven".

### R-04: The lookup does not end in one of its two endings
**Severity**: High. **Likelihood**: High if any helper keeps its exit behaviour: `t1-gh.js` exits 2 on any `gh` error today.
**Impact**: Required check red for a reason unrelated to the change, or a shortened run from a half-written answer.

**Test Scenarios**:
1. A real hanging `gh` and a real hanging `git fetch`, each with a grandchild that ignores TERM: the step ends within the limit plus 5 s, exits 0, writes no output, leaves no process.
2. A real non-zero `gh`: HTTP 401, 403, 404, 429, 5xx, and `gh` missing from `PATH`: exit 0, no output, reason printed.
3. Malformed API JSON, empty output, an uncaught exception in `t1-carry.js`, exit 0 with two lines, exit 0 with a wrong shape: no output.
4. Valid output followed by a non-zero exit: no output.
5. `T1_CARRY_LIMIT_S` as `0`, `121`, `abc`, empty: the limit stays 120.
6. An unwritable `GITHUB_OUTPUT`: `code` stays `true`.
7. Slow provisioning plus the full lookup limit stays inside the 5 minute job limit. State the largest scope step time that still fits, about 175 s, against measured values.

**Coverage Requirement**: Exit codes and elapsed time are measured by running the committed wrapper, never argued from its structure (#4876).

### R-05: Permissions
**Severity**: High. **Likelihood**: Med
**Impact**: A caller that does not grant what `scope` asks for blocks every PR, or only fork PRs.

**Test Scenarios**:
1. Fixture on `t1.yml`, `t1-pr.yml` and `t1-jobs.yml`: both callers grant `contents: read` and `actions: read`; only `scope` asks for `actions: read`; no write scope, `secrets` or `pull_request_target`. Red when either grant is removed.
2. Real: a same-repo push starts, and the lookup downloads a record (UA-1).
3. Real: a dispatch on the branch starts and runs in full.
4. The evidence lists the fork PR start as unproven (UA-3), as an item of the PR checklist that the human owns (D-035).

**Coverage Requirement**: UA-1 proven before merge; UA-3 declared open, never implied by scenario 1.

### R-06: Slow or silently useless lookup
**Severity**: Med. **Likelihood**: Med: the time is an estimate; commit fetches and per-run job calls are not in the measured part.
**Impact**: Up to 125 s added to every full run, or no run ever shortened.

**Test Scenarios**:
1. Real: the three step times of UA-2, recorded in the evidence.
2. Fixture with 150 runs, 40 of them failed: count the `gh` and `git` calls. The number must not grow with failures that ended before the source's earliest gate start.
3. Every "full run" ending puts its reason in the step log and the run summary.
4. `gh` calls per lookup stay well below the token's hourly limit when several pushes run at once.

**Coverage Requirement**: Measured times replace the estimate in the evidence. A hit and a miss are both measured.

### R-07: Re-runs
**Severity**: High. **Likelihood**: Med
**Impact**: Green from a source that no longer qualifies, or a real failure turned green by an older source (AC-27).

**Test Scenarios**:
1. "Re-run failed jobs" or `t1-verdict` alone on a shortened run: verdict red with the text that says what to do. Fixture and real.
2. "Re-run all jobs" on a shortened run: new lookup. Source still valid: green (real). Source now too old, and source now disqualified: full run (fixtures).
3. "Re-run all jobs" on a failed full run, with an older qualifying source: full run.
4. The same when the earlier attempt was cancelled with no failed gate, and when an earlier attempt is missing from the list.
5. "Re-run failed jobs" on a normal full run still works: `carry` empty, gates run, verdict PASS.
6. Shortened run re-run with all jobs and now full: readers treat it as a full run, not as shortened.

**Coverage Requirement**: Both re-run kinds on real runs, plus each fixture above.

### R-08: The verdict table
**Severity**: High. **Likelihood**: Med
**Impact**: A partial skip or a missing source reads as green.

**Test Scenarios**:
1. All combinations of `code` (`true`, `false`, `carried`, empty, unknown) × `carry` (complete, empty, malformed) × gates (all success, all skipped, one ran, one `cancelled`, one `abandoned`): only the three rows of the table are green.
2. Each field of `carry` missing or of the wrong type; base missing; event other than `push`; `decided_attempt` lower and higher than the current attempt.
3. Scope job failed because of the guard while `carry` is complete: red, naming file and line.
4. `T1_NEEDS` still equals the registry; no job was added.
5. The output expression in `t1-jobs.yml`: a failed or skipped `carry` step leaves the classifier's value.

**Coverage Requirement**: The full table, generated rather than sampled.

### R-09: Negative-proof base
**Severity**: High. **Likelihood**: Med: the simple method is wrong on `main` (SR-13).
**Impact**: Machinery changes pass without the negative proof.

**Test Scenarios**:
1. HEAD needs the proof; source `full_proof` is `false`, `null` or missing: refused in the lookup and in `t1-evidence`.
2. Reader with HEAD on `main`: base equal to HEAD fails; a recorded `event.before` that touched machinery requires the proof.
3. Recorded base malformed, unreadable, or not an ancestor: fails.
4. Branch with a stale local `origin/main`: fails and names `git fetch origin main`.
5. `t1-paths.sh` error: "needed" in the lookup, exit 2 in readers; never "not needed".
6. The multi-commit push to `main` whose first commit touches machinery and whose last does not.

**Coverage Requirement**: One case per reader on a commit that is on `main`.

### R-10: Unreadable commits
**Severity**: Med. **Likelihood**: Med: deliberately red canary branches are standard here and are deleted afterwards (#6128).
**Impact**: ADR-002 counts a failed run as the same code only if the remote says that its commit does not exist (`not our ref`). If a network error is treated the same way, `t1-main-status` goes red for a reason that does not exist, or every lookup runs in full.

**Test Scenarios**:
1. Source with an equal tree id whose commit does not exist on the remote: refused (AC-07). Full run in the lookup, exit 1 in a reader. The same source with a readable commit: accepted.
2. Source with a different tree and an unreadable commit: refused.
3. Newer failed run with an equal tree id: same code, no fetch needed. With another tree id and its commit gone: counts as the same code; the message names the run and says it could not be read.
4. `git fetch` fails for another reason (unreachable host, authentication, unknown text): exit 2 in a reader, full run in the lookup, never "same code". Git exits 128 in both cases, so the test uses real messages: one from GitHub for a non-existent SHA, one from an unreachable host.
5. `not our ref` for a different SHA than the one asked for: an error, not "missing". A translated git message (other locale) is not misread.
6. A batch fetch with one bad SHA: the others are still fetched one by one.
7. After the lookup or a reader, the clone is not shallow and no ref or `FETCH_HEAD` changed.

**Coverage Requirement**: "Gone" and "could not reach" are told apart in the lookup and in a reader.

### R-11: "Same code"
**Severity**: High. **Likelihood**: Low: the classifier is reused.
**Impact**: A code change is treated as documents.

**Test Scenarios**:
1. One case each: test file, workflow, `scripts/ci/**`, `justfile`, allowlist, rename out of `crates/`, file mode change, submodule or symlink change: full run.
2. Code commit below a docs-only tip: full run.
3. Code changed and changed back to the tested content: shortened.
4. Merge of `main` into the branch that brings code: full run. The same with documents only: shortened.
5. No second allowlist parser or classifier exists.

**Coverage Requirement**: All cases of AC-06 through `just t1-carry`, not only through `t1-range.sh`.

### R-12: `t1-evidence`
**Severity**: High. **Likelihood**: Med
**Impact**: Gate 3c accepts evidence that does not exist (#6288 lists three earlier cases), or blocks a valid PR.

**Test Scenarios**:
1. Real, on the docs-only commit: exit 0; marker with `run`, `attempt`, `sha`, `head`, `confirmed_by`; every source cell listed.
2. A green shortened run whose record names a run that fails one rule, once per rule: exit 1 with the rule named.
3. A disqualifying run that ended after the shortened run: exit 1. A later dispatch on HEAD: exit 0 on the new full run.
4. Read 30 days later: exit 0. Record of the source gone: exit 2, names the dispatch.
5. The record says `carried` but a gate ran, or `run_attempt` differs from the live attempt: exit 1.
6. `T1_EVIDENCE_FORK=1` with a `carried` record: refused.
7. A clone that lacks the source commit: fetched, or exit 2 with the fix named.
8. A checkout from before nan-033 reading a `carried` record fails; it never passes.

**Coverage Requirement**: One case per rule, each with a shortened run that is green in CI.

### R-13: `t1-main-status`
**Severity**: High. **Likelihood**: Med
**Impact**: `main` is reported green although it is unproven, or red without a way out.

**Test Scenarios**:
1. Stand-in: green after a shortened merge, both runs printed.
2. Unproven shortened run with an older green full run behind it: `FAIL unproven-source`; the older run is not used.
3. A later failure on the same code on another branch: red. Dispatch on `main`: green again.
4. A scope-skip on top of a shortened run: passed over; the shortened run is the answer.
5. A code commit without a run after the shortened run: `untested-code`.
6. Source SHA on no branch after a rebase merge: accepted; ancestry is checked on the shortened run's SHA only.

**Coverage Requirement**: Each state change (green, red, cleared) is tested in sequence on one fixture repository.

### R-14: Times
**Severity**: High. **Likelihood**: Med: partial re-runs move `run_started_at` but not the start of unrepeated jobs.
**Impact**: Old results look new, or a source is judged with a meaningless age.

**Test Scenarios**:
1. Partial re-run on day 6: age counts from the oldest gate start, so it expires on day 7.
2. Exactly 7 days, and 1 second more. Warn job oldest, and gating job oldest. `latency` older than both: ignored.
3. A gate job without a usable time: refused.
4. The cited source is re-run completely **after** the shortened run, so its earliest gate start is later than the moment of the shortened run: accepted, the live attempt is cited and the recorded one printed too. If that re-run failed: refused.
5. In the lookup, a gate start in the future: refused.
6. Lookup accepts at 6 d 23 h 59 min, readers run later: still accepted.
7. A failed attempt ended before, exactly at, and after the source's earliest gate start: only "before" does not disqualify.
8. The end of a failed attempt is the latest end of its gate jobs that were not skipped: one gate ended before the source's start, another after: disqualifies.
9. A gate job missing from the list, or without an end time: `updated_at` is used. Before: does not disqualify. After, or not usable: disqualifies.
10. An unfinished attempt whose failed gate ended before the source's start: disqualifies, since it has not finished.
11. S passes, R on the same code fails later, then S is re-run completely and passes: S qualifies. S re-run only in part: refused, because its unrepeated gates keep the old start.

**Coverage Requirement**: Boundary values on both sides, with fixed clocks.

### R-15: Record and attempts
**Severity**: Med. **Likelihood**: Med
**Impact**: `full_proof` or cells of one attempt are combined with the job list of another.

**Test Scenarios**:
1. Source with attempt 1 failed and attempt 2 passed: the record of attempt 2 is read (`overwrite: true` on the upload). Fixture from a real run.
2. Source whose only repeated job is report-only `latency`: `t1-verdict` does not run again, so the record keeps `run_attempt` 1 while the live attempt is 2. The result is defined, and equal in lookup and readers.
3. Source being re-run while a reader looks: not proven, with a message that says "running"; never green.
4. Source re-run and failed: both readers fail.
5. Record with a wrong `run_id`, wrong `sha`, version 1, or not JSON: refused.

**Coverage Requirement**: Every accepted source has a record that provably belongs to the run cited.

### R-16: Cache-key list
**Severity**: Med. **Likelihood**: Med
**Impact**: All later PRs compile cold, or download the model again.

**Test Scenarios**:
1. Each of the ten patterns, changed in a push to `main` with a qualifying source: full run. `scripts/ci/model.lock`, the key of the model cache, has its own case (D-024).
2. The pin test fails when the `rust-cache` SHA changes, or when a file outside the list writes a variable with one of the prefixes to `GITHUB_ENV`.
3. The same changes on a PR branch do not use the list.
4. `event.before` missing, zero, or not an ancestor: full run.
5. Stand-in: a merge that changes an input runs in full although a source with equal content exists (AC-17).
6. Post-merge: the first real key change saves the caches under the new key (AC-26, owner: the human, D-035).

**Coverage Requirement**: Every pattern has a case. A full run on the stand-in never counts as proof that a cache was saved (#6234).

### R-17: Caches lost and not saved again
**Severity**: Med. **Likelihood**: Low: the repository was over GitHub's 10 GB cache limit on 2026-12-26 (#6234), but uses 5.2 GB now (D-031).
**Impact**: Today the next full `main` run saves an evicted cache again. A shortened run does not, so every PR stays cold until a key change or a dispatch, and nothing says so. The cold-cache warning looks only at the run on `event.before`.

**Test Scenarios**:
1. Key-change run on `event.before` failed, then a shortened push: warning in log and summary, with the fix.
2. The same, followed by a second shortened push: no warning, because the run on `event.before` passed. Known limit of the comparison with the previous push (D-007, D-033).
3. Evicted `main` caches, then a shortened merge: accepted without a mechanism (D-031). Check that the two named signs show it: `cache cold` in the duration line of `just t1-evidence` on a PR run, and fewer entries for `refs/heads/main` in `just ci-cache-usage`.
4. Post-merge: a dispatch on `main` saves missing caches. Without this, the named fix is unproven.

**Coverage Requirement**: Scenarios 1 and 2 by fixture; the `cold` line of 3 by the existing duration-line tests; 4 a follow-up beside AC-26.

### R-18: Green verdict, run not finished
**Severity**: Med. **Likelihood**: Low: `latency` is report-only and not in the verdict's `needs`, so the run can stay open after the check is green, for example while a runner is awaited. In the 13 newest successful full runs (read 2026-12-27) `latency` ended 6 to 14 minutes before the verdict.
**Impact**: The author sees green and pushes a document: the open run is cancelled and is no source, so the new run is full. A merge in that window also runs in full. Safe, only slower.

**Test Scenarios**:
1. Verdict green, `latency` running: not a source, reason "still running".
2. The same run cancelled by the next push: not a source, and it does not disqualify older sources.
3. Real: record how long after `t1-verdict` the full run of AC-15 completes. Wait for completion before the docs-only push, and say so in the evidence.

**Coverage Requirement**: Scenarios 1 and 2 by fixture; the measured window is reported. The behaviour follows D-008 and D-010 and is accepted.

### R-19: Shared code
**Severity**: High. **Likelihood**: Low
**Impact**: macOS scoping, `ci-pr` or the negative proof changes without notice.

**Test Scenarios**:
1. `just t1-scope` output is identical before and after for a set of changes, with one exception (D-017): a change that touches only `product/process-findings/**` and other allowlisted paths goes from code to non-code, also for macOS and `ci-pr`. With one code path added it stays code. `t1-macos.yml` and `t1-scope.sh` are unchanged, and the lookup never affects them.
2. `negative-proof-scope.sh` after `match_paths` moved: identical output for hit, none, empty list, unreadable list, git error. Errors still mean `run=true`.
3. `change-base.sh` still runs under bash 3.2 on macOS.
4. `reader(gate)` without options behaves as before: exit 2 on error, no time limit. Checked for `ci-cache.js` too.

**Coverage Requirement**: Existing tests of these files pass without edits, except the approved allowlist in `scope.test.js` (SC-19), which gets the one new line.

### R-20: Existing outcomes
**Severity**: High. **Likelihood**: Low
**Impact**: Current evidence breaks or weakens.

**Test Scenarios**:
1. Existing verdict, evidence and main-status tests pass; their diff contains only the new record fields.
2. A `t1-gates.json` from before this change (no `carry`, no `run_attempt`) still reads as full or scope-skip.
3. `carry` not null in a `full` or `scope-skip` record: refused.
4. `CI machinery` and macOS lines are printed on a shortened run.

**Coverage Requirement**: The test diff is reviewed as part of Gate 3b.

### R-21: Untrusted input
**Severity**: High. **Likelihood**: Low
**Impact**: See Security Risks.

**Test Scenarios**:
1. Branch names, file names and record fields with newlines, `::error::`, `T1-GATE ... PASS`, ANSI codes, `%0A`: escaped, no forged marker, no second output line.
2. `carry` with a SHA such as `--upload-pack=x`, a huge or negative run id, or extra keys: refused before any command uses it.
3. `t1-paths.sh` with an unknown list name or a path: exit 2.
4. An artifact with extra files, or a very large one: only `t1-gates.json` is read, and the call limit applies.

**Coverage Requirement**: Each external field that is printed or passed to a command has one hostile value.

### R-22: New allowlist line
**Severity**: Low. **Likelihood**: Low
**Impact**: A test under `product/process-findings/` would vanish from the gates.

**Test Scenarios**:
1. A change touching only `product/process-findings/**`: non-code; the path is pruned; the code-root check stays green.

**Coverage Requirement**: The case above, and a search that no T1 job reads the path.

### R-23: Stand-in proof
**Severity**: Med. **Likelihood**: Med
**Impact**: Merge on proof that no longer matches the code.

**Test Scenarios**:
1. The byte check of #6105 is recorded; the stand-in has its own full run before any shortened one.
2. After a late change to CI machinery, every affected step is repeated; those not repeated are listed with a reason.
3. AC-25, AC-26, the fork start and the literal `main` are listed as not proven. AC-25, AC-26 and the fork start are in the PR checklist that the delivery session writes and the human confirms (D-035).

**Coverage Requirement**: The evidence file names a run id, the expected marker and the observed marker per step.

### R-24: Process text
**Severity**: Med. **Likelihood**: Med
**Impact**: Gate 3c rejects a correct citation, or accepts any differing SHA.

**Test Scenarios**:
1. The diff at the two places equals the wording in the specification, approved in D-032; nothing else under `.claude/` changed.
2. Gate 3c of this feature runs on a docs-only HEAD, applies the approved wording to real output, and accepts the cited SHA.
3. A differing SHA with a non-zero exit is still a blocker under the new wording.

**Coverage Requirement**: Scenario 2 on this feature's own Gate 3c, after approval.

## Behavioral-Outcome Coverage (from the scope behavioral lens)

Each scenario starts from what the user does. A test of a module beneath it does not discharge the row.

| Outcome (from scope lens) | Entry point | Required scenario |
|---|---|---|
| Green, no gate ran, the earlier full run is named | Docs-only push to a same-repo PR branch | Real: push a docs-only commit after a finished full run. The job list shows only `scope` and `t1-verdict` executed; summary, log and record name run, attempt and SHA (AC-01, AC-03, AC-15) |
| Every gate runs on this HEAD | Push with a code, test or CI change, also below a docs-only tip | Real: push a code commit; then push two commits at once, code below documents. Every cell runs on both HEADs (AC-06) |
| Every gate runs; never red because of the lookup | Push when no source is proven, or the lookup fails or hangs | Real: the branch's first push runs in full with a reason in the summary. Fixture through `just t1-carry`: real failing and hanging `gh`. GitHub's handling of the step is shown by a canary whose lookup is made to fail: gates run, check green (AC-07, AC-20) |
| Green, no gate ran, source named; also behind a shortened PR head | Merge push to `main` | Stand-in: merge a PR whose head run was shortened; only two jobs run, the full run is named (AC-02, AC-16). Post-merge: AC-25 |
| Every gate runs, and later PRs start with a warm cache | Push to `main` that changes a cache-key input | Stand-in: full run although a source exists (AC-17). Warm cache: post-merge only (AC-26); the next PR's `t1-gates.json` says `cache: warm` |
| Red, and names the file | Docs-only push that breaks `one-method-guard` | Stand-in or PR branch: retired command form in a guarded document on top of a qualifying source. Verdict red with file and line. The fixing push is shortened again, which also proves D-021 (AC-05, AC-28) |
| Every gate runs | `workflow_dispatch` of T1 | Real: dispatch on a HEAD that already has a shortened run (AC-09) |
| Starts and behaves as today | Fork PR push | Fixture: permissions, and no lookup on `pull_request`. The start is **not proven** until a real fork PR runs; it is an item of the PR checklist that the human owns (D-035) (AC-08, AC-21) |
| Green only if the source still qualifies; otherwise every gate runs or red | "Re-run failed jobs" and "Re-run all jobs" on a shortened run | Real: both buttons on the docs-only run. `t1-verdict` alone: red with instructions. All jobs: green after a new lookup. Fixtures: source expired, source disqualified (AC-27) |
| Exit 0 citing the full run and both SHAs, after its own check; otherwise non-zero with the reason | `just t1-evidence` | Real: run on the docs-only HEAD. Fixtures through the recipe, one per rule, with a green shortened run (AC-11, AC-12, AC-22) |
| Correct state, both runs printed; unproven is never green | `just t1-main-status` after a shortened merge | Stand-in: green case. Fixtures through the recipe: unproven, later failure, dispatch or passing re-run that clears it (AC-13). Post-merge: AC-25 |
| Accepts the cited SHA, still requires a fresh command run on HEAD | Gate 3c validator | This feature's Gate 3c runs on a docs-only HEAD: the validator runs the command itself and accepts by the approved text (AC-24) |

## Integration Risks

- **Scope job to verdict.** One output carries the whole answer; `code` is derived by an expression in YAML that no fixture executes. Only a real run proves it (R-08 scenario 5).
- **Lookup to `t1-gh.js`.** Every function reachable from the lookup must use the throwing policy; one leftover `lib.error` ends the process (R-04). `manifest()` calls `spawn` directly and needs the time limit too.
- **Shell and Node.** `t1-range.sh` and `t1-paths.sh` answer NUL-separated; empty, cut-off or extra output must be an error (R-09, R-11).
- **Rule set and readers.** The rules are shared, the error policy is not. A test calls the same broken case through all three callers and compares the results (R-01, R-12, R-13).
- **Registry.** Runs are judged by the checkout's registry. After a job is added, an older shortened run on `main` reads as `incomplete`, as full runs do today.
- **Concurrency.** A push cancels the run in progress on its branch, which changes what later lookups see (R-02, R-18).
- **Order of changes.** Verdict, record, both readers and the lookup must land together; a partial change leaves `main` never green.

## Edge Cases

- The same SHA pushed to a second branch: shortened, naming the first run. A canary meant as a fresh sample must be dispatched (#6128 method).
- Two runs on one HEAD: a dispatch and a shortened push. The newest by creation is selected.
- Source equal to HEAD's own SHA; the run is never its own source.
- An empty commit on top of a tested commit: `t1-scope` says code, the tree is equal, so it is shortened.
- A branch rewritten by rebase onto the same `main`: same tree, new SHA.
- `scope` cancelled or timed out: dependants can be listed as `cancelled`, not `skipped` (#6249). "Ran a gate" is then true although nothing ran. Result: one extra full run; test that it is never a red reader on unrelated code.
- Run conclusions other than `success`, `failure`, `cancelled`: `timed_out`, `startup_failure`, `action_required`, `stale`, null. ADR-002 gives each a class (R-01 scenario 8); a run without any job is placed in time by `updated_at` (R-01 scenario 9).
- Push to `main` with `[skip ci]`; direct push to `main`; force push to `main`.
- A run created more than 7 days ago and re-run now: the current run is outside the list, so the result is a full run.
- Matrix jobs that were never expanded, listed by raw name.

## Security Risks

| Component | Untrusted input | Possible damage | Control to test |
|---|---|---|---|
| Lookup (`t1-carry.js`, `t1-source-io.js`) | Run list, job names, artifact content, file names of any same-repo branch | Forged source, log or output injection, git option injection | Shape checks before use, SHAs only from validated fields, escaped printing (R-21) |
| `t1-gates.json` of the source | Written by the run of another branch | Claims `full_proof` or `full` falsely | It must agree with GitHub's job list. A forged writer needs changed CI machinery, which then differs from HEAD (always-code). Residual of nan-031 D-033, not widened |
| Permission `actions: read` | none | Read access to logs and artifacts of a public repository | Scope job only; the token is passed to the `carry` step only; no write scope, no secrets |
| Fork PRs | Whole tree of the fork | Could try to be a source or to use the lookup | Event and head repository are checked from GitHub's data, not from the record |
| `t1-paths.sh` | Two SHAs and a list name | Path traversal through `git show <sha>:<path>` | Two fixed list names; 40-digit SHAs |
| Environment of the lookup | Variables set by a caller | Longer limit, chosen source | Limit can only be lowered; no variable names a source |

**Blast radius.** A compromised lookup can at worst turn one required check green or red; it holds no write token. That is why false-green cases carry the highest priority.

## Failure Modes

| Failure | Required behaviour |
|---|---|
| API error, rate limit, timeout, bad JSON in the lookup | Full run, exit 0, reason in log and summary |
| Lookup limit reached | Same; no process left |
| Record of a candidate missing or malformed | Candidate refused, next one, otherwise full run |
| `carried` with anything missing | Verdict red, cause named |
| Verdict re-run alone | Red: `use "Re-run all jobs" or dispatch T1` |
| Rule not met in a reader | Exit 1, rule and run named |
| Check cannot be made in a reader | Exit 2, fix named; never 0, never "not needed" |
| Later failure on the same code | Both readers red until T1 is dispatched, or until the failed run is re-run and passes (D-029) |
| Caches on `main` possibly cold | Warning with the fix; never red |
| `actions: read` not enough | Every push full, visible in the summary; R-05 blocks merge because AC-15 cannot be met |

## Design Gaps

| Gap | Point | State |
|---|---|---|
| GAP-1 | Failed gate in an earlier attempt of another run | Settled, ADR-002: judged per attempt when the latest attempt is not a success. R-02 |
| GAP-2 | Failed `git fetch` against a commit that does not exist | Settled, ADR-002: only `not our ref` means missing; anything else is an error. R-10 |
| GAP-3 | Cited source re-run completely after the shortened run | Settled, ADR-002: accepted, live attempt cited. R-14 scenario 4 |
| GAP-4 | Evicted `main` caches are not saved again by a shortened merge | Accepted residual, D-031. The fix is a manual T1 dispatch on `main`. Slower PR runs, no effect on correctness. R-17 |
| GAP-5 | Green verdict while `latency` still runs | Settled: stays with D-008 and D-010; no source, full run. R-18 |
| GAP-6 | Classes of run conclusions | Settled, ADR-002 and D-027: closed table with a default. R-01 scenario 8. The 7 to 30 day search was dropped (D-030), residual in R-03 |
| GAP-7 | Failed run that lists no gate job, such as `startup_failure` | Settled, ADR-002 #6308 and D-027: a failed attempt counts unless shown to be older than the source; without gate jobs its `updated_at` is its end; without a usable time it counts. R-01 scenarios 9 and 10, R-14 scenarios 7 to 10 |

### Required scenarios for the readings of ARCHITECTURE section 14

All nine are accepted: 1, 3, 7 and 8 in D-026; 2 and 4 in D-027; 5 in D-028, limited to runs created within 7 days (D-030); 6 and 9 in D-029. A source whose commit is missing is refused also with an equal tree id (D-025, R-10 scenario 1).

| No. | Reading | Required scenario |
|---|---|---|
| 1 | Unfinished newer runs count if a gate has failed | R-01 scenario 5, R-14 scenario 10 |
| 2 | "Failed gate" is any conclusion except `success`, `skipped`, `cancelled` | R-01 scenario 5 |
| 3 | Earlier attempts count when the latest is not a success | R-02 scenarios 1 to 7 |
| 4 | Unknown run conclusions count as failed unless all gates are `skipped` | R-01 scenarios 8 to 10 |
| 5 | "Newer" means not shown to have ended before the source's gates started (stricter, but can also accept more) | R-01 scenario 6, R-14 scenarios 7 to 11 |
| 6 | A source re-run after it was cited is accepted by its live attempt (accepts more) | R-14 scenarios 4 and 5, R-15 scenarios 3 and 4 |
| 7 | A run whose earlier attempt ran a gate is never shortened | R-07 scenarios 3 and 4 |
| 8 | A newer failed run whose commit no longer exists counts as the same code | R-10 scenarios 3 to 5 |
| 9 | A newer run that failed and then passed on a re-run does not disqualify (accepts more) | R-02 scenarios 3, 7 and 8 |

## Scope Risk Traceability

| Scope Risk | Architecture Risk | Resolution |
|-----------|------------------|------------|
| SR-01 | R-14 | D-020; ADR-002 rule 4: earliest gate start |
| SR-02 | R-05 | Both callers grant it; fixture on three files. Fork start stays unproven (UA-3) |
| SR-03 | R-04 | ADR-001: wrapper with two endings, throwing error policy, 120 s limit |
| SR-04 | R-03 | ADR-002 completeness rule over 7 days. Older runs that are re-run: accepted residual (D-030) |
| SR-05 | R-10 | ADR-002: a missing success is refused, a missing failure counts, any other fetch failure is an error |
| SR-06 | R-01 | D-021: failure in `scope` alone does not count |
| SR-07 | R-12, R-13 | D-022: newer failures judged as of now. A passing re-run of the failed run clears the block (D-029) |
| SR-08 | R-01, R-02 | D-023, and unfinished runs with a failed gate. Earlier attempts are judged too (ADR-002) |
| SR-09 | R-15 | Attempt number shown everywhere; lost second sample accepted in SCOPE |
| SR-10 | R-16 | ADR-005: ten patterns with `model.lock` (D-024), and a pin test |
| SR-11 | R-17 | Accepted, with a warning. Eviction is a further case, accepted in D-031 |
| SR-12 | R-22 | Existing prune and code-root checks |
| SR-13 | R-09 | ADR-004: recorded base, checked; base equal to HEAD fails |
| SR-14 | R-01, R-12, R-13 | ADR-002: one rule set, two error policies |
| SR-15 | R-08 | Closed table with one more row; `manifestAgrees` gets the kind `carried` |
| SR-16 | R-19 | Own recipe `t1-carry`; `t1-scope.sh` unchanged. The macOS decision changes only through the allowlist line of D-017 |
| SR-17 | R-11 | #6101 amended (#6283); compared SHAs come only from GitHub's list |
| SR-18 | R-13 | Ancestry on the shortened run's SHA, content for the source |
| SR-19 | R-07 | ADR-003: attempt check in the verdict |
| SR-20 | R-23 | AC-25 and AC-26 are post-merge follow-ups |
| SR-21 | R-12 | Fetch by SHA; exit 2 names the dispatch |
| SR-22 | R-24 | Wording drafted in the specification; approved in D-032; #6265 reviewed after merge |

## Coverage Summary

| Priority | Risk Count | Required Scenarios |
|----------|-----------|-------------------|
| Critical | 2 | 18 scenarios |
| High | 9 | 59 scenarios |
| Medium | 10 | 45 scenarios |
| Low | 3 | 8 scenarios |

The 12 rows of Behavioral-Outcome Coverage are required in addition.
