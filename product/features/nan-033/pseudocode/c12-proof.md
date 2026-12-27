# C12 — Proof on real runs

Step ids, expected markers and what each step proves: `test-plan/c12-proof.md`. That file wins if the two differ. This file fixes order, preconditions and failure handling. Evidence: `testing/canary-evidence.md`. Method: #6128, #6105.

## Preconditions

- `just ci-selftest` and `just ci-pr` pass on the tip. Every other component is final, except the captured fixture of P-7.
- Expected markers are committed before each push.
- The human has approved the branch count below before the first canary push (#6128).

**Branches: six.** `canary/nan-033-main`, `-pr1`, `-pr2`, `-key`, `-01-lookup-fails`, `-02-lookup-hangs`.

## Rules for every step

```
write the expected marker; push or act; pin the run by workflow file and SHA
wait until the RUN is completed, latency included; note the time from the end of t1-verdict to the end of the run
record run id, attempt, observed marker, executed and skipped jobs, duration of the carry step
never push to a branch while its run is needed as a source (D-008)
```

## Part 1: this feature's PR

```
P-1  push the implementation                 full run, reason in log and summary; it is the source below
P-2  docs-only commit                        CARRIED source=P-1 (AC-01, AC-03, UA-1)
P-3  second docs-only commit                 CARRIED source=P-1, not P-2 (AC-04)
P-4  just t1-evidence                        exit 0, cites P-1, confirmed_by=P-3
P-5a re-run t1-verdict alone                 red: use "Re-run all jobs" or dispatch T1
P-5b "Re-run failed jobs"                    red, same text
P-5c "Re-run all jobs"                       new lookup, green; t1-evidence exit 0
P-6  dispatch T1 on the same HEAD            full run, no lookup
P-7  code commit: the captured shortened-run fixture (from P-2 or P-3, C11)     full run
P-8  one push, code commit below documents   full run
```

P-9 comes after Parts 2 and 3: Gate 3c on the final docs-only HEAD, with the C10 text applied to a real citation. Repeat it after any later push.

## Part 2: stand-in main

Built from the tip after P-7 or P-8, so that no later code commit makes it stale.

```
S-0  feature tip + one commit replacing the branch name in the five files of #6105; byte check; just ci-selftest green
S-1  push it: full run; just t1-main-status exit 0
S-2  pr1 from S: code commit C1 in crates/, PR against S                        full run, source of S-3 and S-4
S-3  pr1: retired command form in a guarded document, then a commit removing it
       first: verdict red, one-method-guard with file and line, no gate ran     (AC-05)
       second: CARRIED source=S-2 although a newer red run exists               (AC-28)
S-4  gh pr merge <n> --rebase --delete-branch
       CARRIED source=S-2 source_sha=C1; only scope and t1-verdict ran          (AC-02, AC-16, UA-4)
S-5  on a checkout of S's tip: just t1-main-status, just t1-evidence            both exit 0, both runs printed
S-6  docs-only push to S                     SCOPE-SKIP; t1-main-status still answers from S-4, newer_skipped=1
S-7  pr2: one code commit, full run, merge as in S-4                            shortened: plain merge, equal trees (AC-02)
S-8  key: change a Cargo.toml and scripts/ci/model.lock; full run K; merge      merge run full; K had equal content (AC-17)
S-9  clean up
```

**S-4: the PR branch must be gone before the merge run's checkout step.** `fetch-depth: 0` fetches every branch, so a branch that still exists at checkout puts C1 in the clone and the fetch by SHA is not exercised. Evidence:
- time of the deletion and start time of the checkout step;
- no line for the branch in the checkout log;
- the line `fetching <n> commit(s) not in the clone: <shas>` with C1, which `fetchCommits` (C3) writes.

Deleted too late: "Re-run all jobs" on the merge run, and cite that attempt.

The stand-in is never merged into `main`. No pull request of this part targets `main`.

## Part 3: canaries

From a feature tip whose own run is green, one changed file each.

```
CAN-1  01-lookup-fails   `exit 1` at the top of t1-carry.sh
       step red, scope green, guard ran, code=true, every gate runs, verdict PASS
CAN-2  02-lookup-hangs   t1-carry.js starts a child that ignores TERM, then waits forever
       step ends in 120 to 125 s, carried=false with the limit as reason, also in the summary;
       every gate runs, verdict PASS, scope job under 5 minutes (AC-20, UA-5)
```

## Lookup time (UA-2)

From P-1 (miss), P-2 (hit), P-7 (miss with failed runs in the window), S-4 (hit with a fetch). Compare with 15 to 35 s and the 120 s limit; thresholds for reporting are in the test plan.

## Freshness (#6105)

```
changed = git diff --name-only <tip a step used> <merge candidate> -- scripts/ci .github justfile
empty: nothing to do
else:  rebuild the stand-in, repeat S-0 and every step a changed file can affect (Parts 1 and 3 likewise)
       list each step not repeated, with its reason
```

The fixture commit P-7 changes `scripts/ci/test/**` data after P-2 to P-6. The evidence lists **P-2 to P-6 as not repeated**, with this reason: the commit changes only test fixture data, which is read by `ci-selftest` alone and by no script or workflow that those steps exercised. This applies the existing rule of #6105 ("every step that file can affect"); it is not a new exception. The evidence shows the commit's file list. If P-7 or P-8 changes anything else on the always-code list, the reason does not hold and the affected steps are repeated.

## Not proven before merge

The PR body carries the brief's post-merge checklist: AC-25, AC-26, fork PR start (D-035). The evidence also lists as unproven the literal branch name `main` in a live run, and that a dispatch saves evicted caches.

## Failure handling

| Observation | Action |
|---|---|
| P-2 runs in full | Read the reason. HTTP 403 on the record: UA-1 is false; report, do not widen the permission |
| S-4 runs in full because C1 could not be fetched | UA-4 is false, AC-16 fails, part (b) has no benefit; report to the scrum master |
| `parity-layer2-uds` red (#1161) | Known flake; it voids sources with the same code. Re-run until it passes, or dispatch; record both attempts |
| Another marker than expected | Defect, or a register decision; never an edit of the expectation |

## Clean-up (S-9)

Delete all six branches; `git ls-remote --heads origin 'canary/*'` is empty; no canary PR open. Cancel macOS runs of canaries by hand when a step does not need them.
