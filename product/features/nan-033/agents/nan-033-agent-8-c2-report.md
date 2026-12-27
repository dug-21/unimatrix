# nan-033-agent-8-c2: C2 lookup entry

## Files (not committed)
- `scripts/ci/t1-carry.sh` (new, 75 lines), `scripts/ci/t1-carry.js` (new, 80 lines)
- `scripts/ci/test/carry.test.js` (new, 284 lines): entry, result, time limit, failures (CY-01, 02, 03, 14 to 19, 22, 23, 24, 26, 29)
- `scripts/ci/test/carry-rules.test.js` (new, 266 lines): source rules, fetches, histories (CY-04 to 09, 20, 21, 27, 28)
- `scripts/ci/test/carry-push.test.js` (new, 161 lines): earlier attempts, cache keys, cold caches, negative proof (CY-10 to 13, 25)
- Shared, additive: `scripts/ci/test-support/gh-stub.js` (about 440 lines): `failText`, `latencyRerun()`, `SELF`, `carryRepo()`

## Results
- `just ci-selftest`: 777 pass, 0 fail, three runs in a row (92 to 115 s, 16 cores, with the C6 to C8 edits in the tree)
- `just size-ratchet-gate`: PASS. `just one-method-guard`: PASS. shellcheck is not installed; not run.
- CY-14: with a 2 s limit every case ended after 2 s and before 10 s (asserted), and no recorded process was alive.

## For C1
- The recipe `t1-carry` does not exist yet. `carryRepo()` appends it to the fixture's copy of the `justfile` if it is missing. Once C1 has added it, the real one is used; remove the fallback (`RECIPE`) then, so that a missing recipe is red.

## Findings
1. **Fixture race, fixed here, open elsewhere.** The first commit of about 70 files starts git's detached repack. `git clone --bare` of that directory then sometimes fails (`hardlink different from source`), and `before()` fails. 18 of 80 runs under load; 0 of 160 after turning `maintenance.auto` off before that commit. `source-lookup.test.js`, `evidence-carry.test.js` and `verdict-carry.test.js` also turn it off only after `repo({files})`. `source-lookup` did not fail in 60 runs; the other two were not measured. One fix for all is in `repo()` of `git-fixture.js`; not made, because that file is not mine.
2. The CY-03 registry without gates, as the plan has it, can never give a hit: the rules refuse it for other reasons. The test uses a decoy in which the failed gate is `report-only`; it turns red without the `unset`.
3. CY-28: a source created more than 7 days ago is refused as "no earlier run in 7 days". A second, synthetic row isolates the age rule.
4. EK-15 and MK-10 build their own latency-only re-run instead of the shared record that the plan asks for; `latencyRerun()` can replace both.
5. `ci-selftest` has a 5 minute limit on a 4-core runner. The carry files start several hundred processes. Time on the runner not measured.

## Not covered
- The 30 s limit per call is not shown through `t1-carry` (it would need a 30 s test). RA-02 covers it in `t1-gh.js`.
- CHK R-04 s7 needs the real runs.

## Red proof (NFR-04)
Each rule was removed or weakened alone in a copy of `scripts/` and the matching CY cases were run. The unchanged control was green, all 32 others red, and no red came from a failed hook. An earlier round was discarded: its directory was shared with another agent's run. At most six tests are listed per rule, long names are cut.

| Rule removed or weakened | Red tests |
|---|---|
| event guard | CY-02 events and commits that are never looked up make no gh call |
| base guard | CY-02 events and commits that are never looked up make no gh call |
| GITHUB_SHA guard | CY-02 events and commits that are never looked up make no gh call |
| GITHUB_OUTPUT unset guard | CY-19 GITHUB_OUTPUT unset or not writable: exit 0, and nothing claims a shortene |
| missing command guard | CY-15 a missing command: full run |
| limit only lowered | CY-18 the limit can only be lowered, and KILL follows after 5 s |
| --kill-after | CY-18 the limit can only be lowered, and KILL follows after 5 s |
| time limit | CY-14 a hanging gh: full run within the limit, and no process is left; CY-14 a hanging git fetch: full run within the limit, and no process is left; CY-14 a child that keeps the result file and stderr of the lookup open |
| process group kill | CY-14 a hanging gh: full run within the limit, and no process is left; CY-14 a hanging git fetch: full run within the limit, and no process is left; CY-14 a child that keeps the result file and stderr of the lookup open |
| result file instead of `$( )` | CY-14 a hanging gh: full run within the limit, and no process is left; CY-14 a hanging git fetch: full run within the limit, and no process is left; CY-14 a child that keeps the result file and stderr of the lookup open |
| unset T1_REGISTRY | CY-03 no variable, commit text or branch name shortens a run that must be full; CY-03 the repository of the clone is asked, whatever the environment names |
| unset GH_REPO | CY-03 the repository of the clone is asked, whatever the environment names |
| unset GH_HOST | CY-03 the repository of the clone is asked, whatever the environment names |
| exit code of the lookup | CY-17 the wrapper publishes nothing but one valid line after exit 0; CY-16 unusable answers and a crash of the lookup: full run |
| one line | CY-17 the wrapper publishes nothing but one valid line after exit 0 |
| shape check | CY-17 the wrapper publishes nothing but one valid line after exit 0 |
| output write failure | CY-19 GITHUB_OUTPUT unset or not writable: exit 0, and nothing claims a shortene |
| reason escaped | CY-17 the wrapper publishes nothing but one valid line after exit 0 |
| summary | CY-04 SQ-01 Q1 fork head repository: full run; CY-04 SQ-01 Q1 other workflow: full run; CY-04 SQ-01 Q1 event pull_request: full run; CY-04 SQ-01 Q1 event schedule: full run; CY-04 SQ-01 Q1 event pull_request_target: full run; CY-04 SQ-02 Q2 run failed: full run (+32) |
| stdout is the answer only | CY-12 the previous push to the main branch did not succeed: warned once, still s |
| error is a full run | CY-13 a path question that cannot be answered: full run, also with a proven sour; CY-09 a run list that is not complete proves nothing; CY-20 any other fetch failure: full run, never "does not exist"; CY-15 gh fails at any step: full run; CY-15 a missing command: full run; CY-16 unusable answers and a crash of the lookup: full run (+1) |
| call limit and onError | CY-15 gh fails at any step: full run; CY-15 a missing command: full run |
| ADR-003 earlier attempt | CY-10 an earlier attempt that started a gate, or is not listed: full run, whatev |
| ADR-005 cache keys | CY-11 **/Cargo.toml changed by a push to the main branch: full run although a so; CY-11 **/Cargo.lock changed by a push to the main branch: full run although a so; CY-11 **/.cargo/** changed by a push to the main branch: full run although a sou; CY-11 **/rust-toolchain changed by a push to the main branch: full run although ; CY-11 **/rust-toolchain.toml changed by a push to the main branch: full run alth; CY-11 justfile changed by a push to the main branch: full run although a source  (+5) |
| ADR-005 main only | CY-11 **/Cargo.toml changed by a push to the main branch: full run although a so; CY-11 **/Cargo.lock changed by a push to the main branch: full run although a so; CY-11 **/.cargo/** changed by a push to the main branch: full run although a sou; CY-11 **/rust-toolchain changed by a push to the main branch: full run although ; CY-11 **/rust-toolchain.toml changed by a push to the main branch: full run alth; CY-11 justfile changed by a push to the main branch: full run although a source  (+5) |
| cache keys against the source, not base | CY-11 **/Cargo.toml changed by a push to the main branch: full run although a so; CY-11 **/Cargo.lock changed by a push to the main branch: full run although a so; CY-11 **/.cargo/** changed by a push to the main branch: full run although a sou; CY-11 **/rust-toolchain changed by a push to the main branch: full run although ; CY-11 **/rust-toolchain.toml changed by a push to the main branch: full run alth; CY-11 justfile changed by a push to the main branch: full run although a source  (+5) |
| needsProof | CY-13 a change that needs the negative proof needs a source that has it; CY-25 a push of two commits, the first of which touches T1 machinery: the proof ; CY-04 SQ-07 Q7 HEAD needs the proof, full_proof false: full run; CY-04 SQ-07 Q7 HEAD needs the proof, full_proof null: full run; CY-04 SQ-07 Q7 HEAD needs the proof, full_proof undefined: full run |
| needsProof base: last commit only | CY-13 a change that needs the negative proof needs a source that has it; CY-25 a push of two commits, the first of which touches T1 machinery: the proof  |
| decided_attempt | CY-10 a shortened run is run again: the source is chosen anew |
| cold cache warning | CY-12 the previous push to the main branch did not succeed: warned once, still s |
| run number check | CY-02 a run id or attempt that is no number: full run |
| source judged at now | CY-01 a document commit on a full run: on a branch and as a push to the main bra |

The rules inside `findSource` were seen red in C3 (nan-033-agent-7-c3-report.md).

## Shared scratchpad
Agents of this wave share one scratchpad, and another agent's `mut.py` replaced mine there. I ran that script once by mistake (03:20), with its default arguments replaced by names it does not know. It uses the directories `m<i>` in the scratchpad. A C7 mutation run from about 03:12 to 03:21 may have been disturbed and should be repeated if its report relies on it.

While removing leftover fixtures (`/var/tmp/carry-*`) at the end, I also deleted the fixtures of a selftest run that was in progress and not mine. `CY-` failures in that one run are caused by this; repeat it.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 15 entries; used #6303, #6314, #6313, #6318; ADRs read: #6303, #6308, #6277, #6309
- Stored: entry #6324 "Git fixtures: set maintenance.auto=false before the first commit with files, not after it" via context_store
