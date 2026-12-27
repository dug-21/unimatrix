# nan-033 Pseudocode Overview

GH #1156. Binding order: `DECISIONS.md`, `SCOPE.md`, `SPECIFICATION.md`. Interfaces: ARCHITECTURE section 10. ADRs: #6303, #6308, #6277, #6278, #6309 (nan-033); #6283, #6285, #6288, #6310, #6311 (amended); #6105, #6117, #6234 (unchanged).

## Components

| # | File | Produces | Uses |
|---|------|----------|------|
| C1 | [c1-workflows.md](c1-workflows.md) | `carry` step, outputs, permissions, recipe | C2 |
| C2 | [c2-lookup-entry.md](c2-lookup-entry.md) | `t1-carry.sh`, `t1-carry.js` | C3, C4, C5 |
| C3 | [c3-rule-set.md](c3-rule-set.md) | `t1-source.js` (pure), `t1-source-io.js` | C4, C5 |
| C4 | [c4-run-access.md](c4-run-access.md) | `t1-gh.js`, `t1-runs.js` extensions | - |
| C5 | [c5-path-questions.md](c5-path-questions.md) | `match_paths`, `t1-paths.sh`, `rust-cache-paths.txt` | - |
| C6 | [c6-verdict.md](c6-verdict.md) | third green row, manifest fields | C4 (`parseCarry`) |
| C7 | [c7-evidence.md](c7-evidence.md) | cited source in `t1-evidence` | C3, C4 |
| C8 | [c8-main-status.md](c8-main-status.md) | `unproven-source`, cited source | C3, C4 |
| C9 | [c9-allowlist.md](c9-allowlist.md) | one allowlist line | - |
| C10 | [c10-process-text.md](c10-process-text.md) | two approved texts | C7 marker |
| C11 | [c11-selftests.md](c11-selftests.md) | stub, builders, tests | all scripts |
| C12 | [c12-proof.md](c12-proof.md) | real-run evidence | all |

## Data flow

```
classify ─ code,base ─► t1-carry.sh ─ timeout ─► t1-carry.js ─► findSource ─► gh API, t1-range.sh, t1-paths.sh
                            │ one line in a file: carry JSON (exit 0) or a reason (exit 1)
                            ▼
              GITHUB_OUTPUT carry=<json> ─► job outputs code=carried, carry ─► T1_NEEDS ─► t1-verdict
                                                                                   │
                                              t1-gates.json {outcome, run_attempt, scope.base, carry}
                                                                                   │
t1-evidence / t1-main-status ─► manifestAgrees(…, 'carried') ─► checkShortened ─► checkSource ─► cites the source
```

Only `carry` crosses the lookup boundary. Only `t1-gates.json` and GitHub's API cross from a run to a reader.

## Shared types

```
Carry      {run_id: int >= 1, attempt: int >= 1, sha: 40 hex, decided_attempt: int >= 1}, exactly these keys
RunRow     {databaseId, attempt, status, conclusion, event, headSha, headBranch, treeId, path, repo, headRepo,
            createdAt, startedAt, updatedAt, url}
Job        {id, name, status, conclusion, run_attempt, started_at, completed_at, html_url}   (unchanged)
Attempt    {attempt, status, conclusion, updatedAt, jobs: Job[]}
ctx        {gh, registry, sha, asOfMs, selfId, needsProof}
             sha: commit under test. selfId: current run (lookup) or shortened run (reader).
             t1-source-io.js may memoise the run list and commit facts for one ctx (WeakMap keyed by ctx).
Checked    {ok, reason, source: RunRow, jobs, manifest}
t1-gates.json v2  + run_attempt: int|null, carry: Carry|null; outcome and scope.code gain 'carried'
```

## Error policy

`reader(gate, {onError, timeoutMs})` owns the policy. `onError(check, detail)` never returns: the default is `lib.error` (exit 2), the lookup's throws. C3 and C4 swallow nothing. "Rule not met" is a returned reason; "check cannot be made" is `onError`.

| | Rule not met | Cannot be checked |
|---|---|---|
| Lookup | next candidate, then full run | full run |
| Readers | exit 1 | exit 2 |

## Implementation waves

| Wave | Components | Why |
|---|---|---|
| 1 | C4, C5, C9 (with its SC-19 line) | No dependency among them. C11's `gh-stub.js` extension starts here |
| 2 | C3 | Needs C4 and C5 |
| 3 | C2, C6, C7, C8 | Independent of each other once C3 and C4 exist |
| 4 | C1 | Switches the feature on; needs C2 and C6 |
| 5 | C10, remaining C11 | Test files are written with the component they cover |
| 6 | C12 | Real runs of the finished tip |

**Must land together** (one PR, and no pushed commit with only a part of it): C1, C2, C3, C4, C5, C6, C7, C8. A `carried` run without the verdict row is red; without the readers `main` is never green. C1 must not be pushed before the others. C10 ships in the same PR; it is not needed for a green run.

## File sizes (limit 300 for each script)

`t1-source.js` about 140, `t1-source-io.js` about 240, `t1-carry.js` about 90, `t1-carry.sh` about 80, `t1-paths.sh` about 45, `t1-gh.js` about 190, `t1-runs.js` about 185, `t1-verdict.js` about 235, `t1-evidence.js` about 185, `t1-main-status.js` about 115. If `t1-source-io.js` approaches 300, move the git and script questions (`fetchCommits`, `codePaths`, `pathsTouched`) to their own module.

## Facts measured for this pseudocode (local, 2026-12-27)

- `timeout --kill-after=5 2 node x.js` with a TERM-ignoring grandchild: `timeout` returned 124 at once and **left the grandchildren running**, because node died on TERM and the KILL was never sent. Killing the process group afterwards left none (C2).
- `spawnSync(..., {timeout: 500})` with a TERM-ignoring child returned after 4 s, with `killSignal: 'SIGKILL'` after 0.5 s (C4).
- A bare-directory remote answers a missing SHA with `not our ref <sha>` like GitHub; an unreachable host does not. Both exit 128 (C3, C11).

## Open questions

None blocks wave 1. OQ-P2 (a `t1-paths.sh` error in the lookup) is closed: full run, by ADR-002 and ARCHITECTURE section 6; R-09 scenario 5 is older wording. Each has a default that the pseudocode follows until it is answered.

| # | Question | Default used | Where |
|---|---|---|---|
| OQ-P1 | R-15 scenario 2: only report-only `latency` was re-run, so the source's record says `run_attempt` 1 and the live attempt is 2. The strategy asks for a "defined" result; no source says which | Accept: the attempt is not compared for a `full` record, in lookup and readers alike | C3, C4 |
| OQ-P3 | "Until now" uses the local clock. A reader on a machine whose clock is behind misses the newest failures; only a clock behind the shortened run's creation is detected | `to` = local now, as ADR-002 says | C3 |
| OQ-P4 | Cold-cache warning when no run exists on `event.before` (`[skip ci]`, or older than 7 days) | No warning: ADR-005 speaks of a run that did not succeed | C2 |
| OQ-P5 | `negative-proof-scope.sh` prints git's quoted form of unusual file names today; `change_names -z` gives raw names, printed through `esc_path`. Is that "unchanged output"? | Yes for the outputs, reasons and markers; only such `path:` lines differ | C5 |

Two clarifications of the integration surface, no change of behaviour:
- `fetchCommits(shas)` needs the caller's error policy, which the listed signature has no place for: it is `fetchCommits(shas, gh)`. The first argument and the result are as listed.
- The free row-level part of rule Q2 (status and conclusion) is tested before the content rule, "cheapest first". Only the printed reason can differ from the literal order.
