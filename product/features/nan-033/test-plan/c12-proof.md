# C12 Proof on real runs

Method: #6105 (stand-in main), #6128 (canaries). Record: `product/features/nan-033/testing/canary-evidence.md`, in the form used by nan-031. Risks R-05 to R-08, R-10, R-13, R-16, R-18, R-23, R-24. AC-01 to 06, 09, 11, 13, 15 to 17, 21, 24, 27, 28.

## What every row records

Step, branch, SHA, run id with link, attempt, **expected marker (committed before the push)**, observed marker, jobs executed and skipped (`gh api --paginate .../jobs?filter=latest`), result. Pin a run by workflow file and SHA, never by "latest". A different result is a defect or a register decision, never an edit of the expectation.

Rules for all steps:
- Wait until the **run** is completed, not only the verdict: a running `latency` cell means no source (GAP-5). Record the gap between the end of `t1-verdict` and the end of the run (R-18 s3).
- On branches, do not push while a run that serves as a source is in progress; the push cancels it (D-008).
- For every lookup, record the duration of the `carry` step from the job's step times, with the number of runs in the window and how many of them failed.
- Unrelated reds are listed apart (#1161, #6128 step 6).

## Part 1: this feature's PR

HEAD changes `scripts/ci/**`, so it always needs the negative proof. Each hit below therefore also proves a source with `full_proof: true`.

| Step | Do | Expect | Proves |
|---|---|---|---|
| P-1 | Push the complete implementation; draft PR open | Run starts; `t1-carry PASS carried=false reason=...`; every gate runs; `t1-verdict PASS`. Lookup time = miss | R-05 s2, UA-2, AC-15 |
| P-2 | Docs-only commit (expected-marker table) after P-1 has completed | Only `scope` and `t1-verdict` executed, 31 jobs skipped, `latency` too. `carried=true`; `T1-GATE t1-verdict CARRIED source=<P-1> attempt=<n> source_sha=<P-1 sha> sha=<HEAD>`. Log, summary and `t1-gates.json` agree. Guard ran. Lookup time = hit | AC-01, 03, 15; UA-1 |
| P-3 | Second docs-only commit | `CARRIED source=<P-1>`, not P-2 | AC-04 |
| P-4 | `just t1-evidence` on that HEAD | exit 0; `run=<P-1> ... head=<HEAD> confirmed_by=<P-3>`; every source cell; `CI machinery changed` | AC-11 |
| P-5a | Re-run the job `t1-verdict` alone on P-3's run | red: `scope result is from attempt 1; use "Re-run all jobs" or dispatch T1`; no gate ran. `just t1-evidence` non-zero | AC-27 |
| P-5b | "Re-run failed jobs" on the same run | red again, same text | AC-27 |
| P-5c | "Re-run all jobs" | new lookup, green, `decided_attempt` = the live attempt; `just t1-evidence` exit 0 | AC-27 |
| P-6 | Dispatch T1 on the branch at the same HEAD | full run, no lookup; `just t1-evidence` cites the dispatch with today's marker | AC-09, R-05 s3 |
| P-7 | Code commit: the captured shortened-run fixture (c11) | full, every cell executed. Lookup time = miss with failed runs in the window | AC-06, 15 |
| P-8 | One push of two commits, code below documents | full, every cell executed | AC-06 |
| P-9 | Last: Gate 3c on the final docs-only HEAD. The validator runs `just t1-evidence` | exit 0; accepted by the approved wording | AC-24, R-24 |

P-7 and P-8 use real pending commits where there are any. P-9 is repeated after any later push. Documents written during Gate 3c are themselves a docs-only push, so the validator's last run must be on the HEAD that is merged.

## Part 2: stand-in main

S = `canary/nan-033-main`: feature tip after P-7 or P-8, plus one commit that replaces the branch name in the five files of #6105. Test branches are cut from the current tip of S. Their pull requests have S as base and are merged into S with GitHub's rebase merge, which gives new SHAs as on the real `main`. Nothing from here is merged to `main`.

| Step | Do | Expect | Proves |
|---|---|---|---|
| S-0 | Build S locally | `git diff --name-only <tip> <S>` lists `change-base.sh`, `t1-runs.js`, `main-pin.test.js`, `t1.yml`, `t1-macos.yml`; each is byte-identical after the name is replaced back; `just ci-selftest` green on S | R-23 s1 |
| S-1 | Push S | full (no `before` SHA, no lookup), PASS; `just t1-main-status` exit 0 naming it | base for all steps |
| S-2 | `canary/nan-033-pr1` from S: commit C1, a comment in a `crates/` source file (not a machinery path); PR to S; wait for completion | full, PASS | source for S-3, S-4 |
| S-3 | Same branch, G1: retired command form in a `.claude/rules/` document. Then F1: remove it | G1: no gate runs; verdict `FAIL` naming `one-method-guard: <file>:<line>`. F1: `CARRIED source=<S-2>`, although G1 is a newer red run on the same code | AC-05, 28; D-021 |
| S-4 | Merge PR 1: `gh pr merge <n> --rebase --delete-branch` | Run on S's new tip: only `scope` and `t1-verdict`; `CARRIED source=<S-2> source_sha=<C1>`; PR head F1 had a shortened run | AC-02, 16; UA-4 |
| S-5 | In a checkout of S's tip: `just t1-main-status`; `just t1-evidence` | both exit 0, source S-2 and the confirming run S-4 printed | AC-13; HEAD on main |
| S-6 | Docs-only push to S | `SCOPE-SKIP`; `t1-main-status` still answers from S-4, `newer_skipped=1` | R-13 s4 |
| S-7 | `canary/nan-033-pr2` from S's tip: one code commit, full run, merge as in S-4 | shortened; head and merge trees are equal (plain merge) | AC-02 |
| S-8 | `canary/nan-033-key` from S's tip: a comment in `crates/<x>/Cargo.toml` and a whitespace change in `scripts/ci/model.lock`; full run K; merge | merge run is **full**, `t1-carry PASS carried=false` with the cache-key reason; `git rev-parse <K>^{tree}` equals the tree of S's tip, so K was a usable source with equal content. Record K's id | AC-17 |
| S-9 | Clean up | `git ls-remote --heads origin 'canary/*'` empty; no canary PR open | |

**S-4, the branch must be gone before the checkout step, not only before the lookup.** The scope job checks out with `fetch-depth: 0`, which fetches every branch. If `canary/nan-033-pr1` still exists then, C1 is already in the clone and the fetch by SHA (UA-4) is not exercised. Evidence: time of the branch deletion, start time of the checkout step, no line for the branch in the checkout log, and the lookup's log line that C1 was fetched. If it was deleted too late, use "Re-run all jobs" on the merge run and cite that attempt. If the fetch fails, the run is full: part (b) has no benefit, AC-16 fails, and the step goes to the scrum master.

S-8 changes both kinds of cache-key input in one merge. The proof for each pattern alone is CY-11. A full run here says nothing about saved caches: `canary/` refs save none (#6234).

## Part 3: canaries

Cut from a feature tip whose own run is green; each changes one file.

| Step | Branch | Break | Expect |
|---|---|---|---|
| CAN-1 | `canary/nan-033-01-lookup-fails` | `exit 1` at the top of `t1-carry.sh`, only if `GITHUB_JOB` is `scope` | step red, `scope` job green, guard ran, `code=true`, every gate runs, `t1-verdict PASS`. Proves `continue-on-error` and the output expression |
| CAN-2 | `canary/nan-033-02-lookup-hangs` | `t1-carry.js` starts a child that ignores TERM, then waits forever, only if `GITHUB_JOB` is `scope` | step ends in 120 to 125 s, `carried=false` with the limit as reason, also in the summary; every gate runs; verdict PASS; scope job under 5 min. Proves AC-20 on the runner, UA-5 |

The breaks as they ran. They are limited to the `scope` job because `ci-selftest` runs the same two scripts and would turn the verdict red (D-043).

CAN-1, line 2 of `scripts/ci/t1-carry.sh` (`d582280d`):

```bash
[ "${GITHUB_JOB:-}" != scope ] || exit 1
```

CAN-2, after `'use strict';` in `scripts/ci/t1-carry.js` (`502f9f3b`):

```js
if (process.env.GITHUB_JOB === 'scope') {
  require('child_process').spawn('bash', ['-c', "trap '' TERM; while :; do sleep 5; done"], { stdio: 'inherit' });
  Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0);
}
```

**Branch count: 6.** `canary/nan-033-main`, `-pr1`, `-pr2`, `-key`, `-01-lookup-fails`, `-02-lookup-hangs`. The human approves this number before the first push (#6128); a further branch needs a new approval. About eleven full runs in all (P-1, P-6, P-7, P-8; S-1, S-2, S-7, K and its merge; CAN-1, CAN-2). Cancel macOS runs of canaries by hand.

## Lookup times (UA-2)

| Case | Runs in window / failed | Step time | Estimate |
|---|---|---|---|
| Miss (P-1) | | | 15 to 35 s |
| Hit (P-2) | | | 15 to 35 s |
| Miss with several failed runs (P-7) | | | 15 to 35 s |
| Hit on S, with a fetch (S-4) | | | none |

Above 35 s is reported with its cause. Above 60 s goes to the scrum master, because every full run pays it.

## Freshness (#6105, R-23 s2)

Before the merge recommendation: `git diff --name-only <tip used for S> <merge candidate> -- scripts/ci .github justfile`. If it lists anything, rebuild S, repeat S-0 and every step the change can affect, and list the steps not repeated with a reason. The same comparison applies to Part 1, Part 3 and the red proof.

P-7 commits a data-only test fixture after P-2 to P-6. Those steps are listed as not repeated, with the reason that no workflow, gate or reader loads the file; only `ci-selftest` does, and it runs in P-7. This is the ordinary rule of #6105 ("every step that file can affect"), not a new exception.

## Unproven until after merge

Reported under this heading, never as passed. The delivery session writes the first three into the PR as a checklist; the human confirms them (D-035).

| Item | Why not before | How it is confirmed |
|---|---|---|
| AC-25: first qualifying real merge is shortened, `just t1-main-status` answers from its source | This PR changes cache-key paths, so its own merge runs in full. Needs a later merge | Job list of that `main` run and the command output |
| AC-26: first real cache-key push to `main` runs in full and saves the changed caches | `canary/` refs save no cache | `just ci-cache-usage` before and after; the next PR's record says `cache: warm` |
| Fork PR start (part of AC-21, UA-3) | Needs a real fork | A fork PR on which `t1 / t1-verdict` reports and no lookup ran |
| The literal branch name `main` in a live push run | Replaced on the stand-in | Pinning test and byte check now; AC-25 later |
| A dispatch on `main` saves evicted caches (R-17 s4) | Same as AC-26 | Observed beside AC-26, when someone dispatches |

AC-21 is reported as "proven for same-repository runs, fork start open". This PR's own merge gives a first check: a full run on `main` with the cache-key reason.
