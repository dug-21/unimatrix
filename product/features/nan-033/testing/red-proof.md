# Red proof (NFR-04): nan-033

Commit under test: `d735eaa14fa162e9e98f039e76a8a2ebd2005214`. Method: `test-plan/c11-selftests.md`. Each row removes or weakens one rule in a private copy of `scripts/`, `.github/` and `justfile`, and runs the named tests there; no test was changed. The runner refuses a patch whose text does not occur exactly once.

Unmutated control: every named test green, exit 0. Mutated: every row below has exit code 1 and red tests for the rule. "Red" counts failed tests of all tests that carry the ID.

| RP | Rule removed | File:line | Patch (old -> new) | Red of tests per ID | False green printed |
|---|---|---|---|---|---|
| 01 | head repository check | t1-source.js:28 | `if (!row.repo \|\| row.headRepo !== row.repo)` -> `if (false)` | SQ-01 3/11, CY-04 1/37 | `T1-GATE t1-carry PASS carried=true` |
| 02 | workflow path check | t1-source.js:27 | `if (row.path !== WORKFLOW)` -> `if (false)` | SQ-01 3/11, CY-04 1/37 | `T1-GATE t1-carry PASS carried=true` |
| 03 | event check of the source | t1-source.js:29 | `if (row.event !== 'push' && row.event !== 'workflow_dispatch')` -> `if (false)` | SQ-01 7/11, CY-04 3/37 | `T1-GATE t1-carry PASS carried=true` |
| 04a | wrapper event check | t1-carry.sh:31 | `[ "${T1_EVENT:-}" = push ] \|\| full_run "event is not push"` -> `(removed)` | CY-02 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 04b | wrapper T1_BASE check | t1-carry.sh:32 | `[[ "${T1_BASE:-}" =~ ^[0-9a-f]{40}$ ]] \|\| full_run "no base sha"` -> `(removed)` | CY-02 1/2 | none: `t1-paths.sh` refuses the empty base, so the run stays full. Second guard; the test sees the `gh` calls |
| 04c | event in the step condition (YAML) | t1-jobs.yml:54 | `&& github.event_name == 'push'` -> `(removed)` | WK-04 1/1 | none: the wrapper checks the event again (RP-04a). The test pins the text |
| 05a | conclusion of the source | t1-source.js:36 | `if (row.conclusion !== 'success') return 'latest` -> `if (false) return 'latest` | SQ-02 5/24, CY-04 2/37 | `T1-GATE t1-carry PASS carried=true` |
| 05b | runKind = full | t1-source.js:42 | `if (runKind(jobs, registry) !== 'full')` -> `if (false)` | SQ-02 12/24, SQ-03 4/4, CY-07 1/1 | none: the blocker check (RP-06) and the record check (RP-07) refuse it too. RP-05c removes all three |
| 05c | runKind = full, and classifyJobs and record check with it | t1-source.js:42, t1-source.js:43, t1-source.js:77 | `if (runKind(jobs, registry) !== 'full')` -> `if (false)`; `if (classifyJobs(jobs, registry).blockers.length)` -> `if (false)`; `if (!manifestAgrees(manifest, row, 'full'))` -> `if (false)` | SQ-02 15/24, SQ-03 4/4, CY-07 1/1 | `T1-GATE t1-carry PASS carried=true` |
| 06 | classifyJobs blockers | t1-source.js:43 | `if (classifyJobs(jobs, registry).blockers.length)` -> `if (false)` | SQ-02 1/13 | the lookup returned the source (run 5) |
| 07a | record: outcome | t1-runs.js:166 | `g.outcome !== kind \|\|` -> `(removed)` | SQ-05 6/28, CY-04 2/37, EK-03 2/36 | `T1-GATE t1-carry PASS carried=true` |
| 07b | record: sha | t1-runs.js:168 | `: g.sha !== run.headSha)` -> `: false)` | SQ-05 3/28, CY-04 1/37, EK-03 1/36 | `T1-GATE t1-carry PASS carried=true` |
| 07c | record: run_id | t1-runs.js:166 | `\|\| String(g.run_id) !== String(run.databaseId)` -> `(removed)` | SQ-05 3/28, CY-04 1/37, EK-03 1/36 | `T1-GATE t1-carry PASS carried=true` |
| 07d | record: not downloadable | t1-source-io.js:150 | `if (found.error) return refuse(lib.oneLine(found.error), { unreadable: true });` -> `if (found.error) return { ok: true, reason: null, source: row, jobs, m ...` | SQ-05 4/28, CY-04 1/37, EK-03 1/36 | `T1-GATE t1-carry PASS carried=true` |
| 08 | t1-range.sh result | t1-source-io.js:136 | `if (!sameCode(ctx, row.headSha)) return refuse('code differs');` -> `(removed)` | CY-05 10/10, CY-06 1/2, EK-03 1/36 | `T1-GATE t1-carry PASS carried=true` |
| 09 | always-code list | change-base.sh:160 | `if [ -s "$out" ]; then CL_KIND=always-code` -> `if false; then CL_KIND=always-code` | CY-05 1/10 | `T1-GATE t1-carry PASS carried=true` |
| 10a | missing source commit | t1-source-io.js:135 | `if (isMissing(ctx, row.headSha)) return refuse('source commit does not exist'); ⏎   if (!sameCode(ctx, row.headS ...` -> `if (!isMissing(ctx, row.headSha) && !sameCode(ctx, row.headSha))` | SQ-04 6/10, CY-20 2/4, EK-09 0/1, EK-03 2/36 | `T1-GATE t1-carry PASS carried=true` |
| 10b | missing source commit, equal tree id only | t1-source-io.js:135 | `if (isMissing(ctx, row.headSha)) return refuse('source commit does not exist'); ⏎   if (!sameCode(ctx, row.headS ...` -> `const sameTree = row.treeId === ctx.gh.run('git', ['rev-parse', `${ctx ...` | SQ-04 3/10, CY-20 0/4, EK-03 1/36 | `T1-GATE t1-carry PASS carried=true` |
| 11a | age limit | t1-source.js:71 | `if (!(asOfMs - start <= MAX_AGE_MS)) return 'older than 7 days';` -> `(removed)` | SQ-06 1/2, SQ-30 1/1, SQ-31 1/1 | the lookup returned the source (run 5) |
| 11b | age from the last gate start, as the run start of a partial re-run is | t1-source.js:55 | `every(Number.isFinite) ? Math.min(...times)` -> `every(Number.isFinite) ? Math.max(...times)` | SQ-06 1/2, SQ-30 1/1 | the lookup returned the source (run 5) |
| 11c | missing time accepted | t1-source.js:69 | `if (start === null) return 'a gate job has no usable start time';` -> `if (start === null) return null;` | SQ-06 1/2, SQ-32 1/1 | the lookup returned the source (run 5) |
| 12 | start in the future | t1-source-io.js:165 | `if (j.ok && j.start > ctx.asOfMs) j = refuse('gate start is in the future');` -> `(removed)` | SQ-33 1/1 | the lookup returned the source (run 5) |
| 13 | search for disqualifying runs | t1-source-io.js:145 | `if (bad) {` -> `if (false) {` | SQ-08 3/3, CY-04 1/37, EK-04 1/1, MK-04 2/2 | `T1-GATE t1-carry PASS carried=true` |
| 14a | failed gate in cancelled and unfinished runs | t1-source.js:88 | `return groups.flat().some((j) => j.conclusion && !HARMLESS.has(j.conclusion));` -> `return false;` | SQ-11 1/1 | the rule returned "met" |
| 14b | only `failure` recognised there | t1-source.js:88 | `j.conclusion && !HARMLESS.has(j.conclusion)` -> `j.conclusion === 'failure'` | SQ-11 1/1 | the rule returned "met" |
| 15 | default class for unknown conclusions | t1-source.js:90 | `return !groups.every((list) => list.length && list.every(isSkipped));` -> `return attempt.conclusion === 'failure' && !groups.every((list) => lis ...` | SQ-12 1/3, SQ-13 1/1 | the rule returned "met" |
| 16 | per-attempt judgement (latest only) | t1-source.js:110 | `return attempts.some(` -> `return attempts.slice(-1).some(` | SQ-20 3/3, SQ-21 3/3, SQ-23 1/1, CY-08 1/2, EK-05 3/4 | `T1-GATE t1-carry PASS carried=true` |
| 17a | "older" by creation, not end | t1-source-io.js:112 | `!(Date.parse(r.updatedAt) < sinceMs)` -> `!(Date.parse(r.createdAt) < sinceMs)` | SQ-14 1/1 | the lookup returned the source (run 5) |
| 17b | `<=` for `<` | t1-source.js:110 | `endOf(a, registry) < sinceMs` -> `endOf(a, registry) <= sinceMs` | SQ-34 1/1 | the rule returned "met" |
| 17c | missing end read as old | t1-source.js:110 | `endOf(a, registry) < sinceMs` -> `!(endOf(a, registry) >= sinceMs)` | SQ-13 1/1, SQ-36 1/1 | the rule returned "met" |
| 18a | total_count check | t1-gh.js:132 | `if (unique !== first.total \|\| all.length !== first.total) return` -> `if (false) return` | RA-03 1/2, RA-04 1/1, CY-09 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 18b | run itself in the list | t1-source-io.js:85 | `if (!rows.some((r) => r.databaseId === ctx.selfId)) return` -> `if (false) return` | CY-09 1/2, EK-18 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 18c | unique ids | t1-gh.js:132, t1-gh.js:140 | `if (unique !== first.total \|\| all.length !== first.total)` -> `if (all.length !== first.total)`; `if (new Set(all.map((r) => r.databaseId)).size !== all.length) return` -> `if (false) return` | RA-03 0/2, RA-04 1/1, CY-09 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 19 | paging (page 1 only; count check removed too, else it refuses) | t1-gh.js:126, t1-gh.js:132 | `n <= Math.ceil(first.total / PAGE)` -> `n <= 1`; `if (unique !== first.total \|\| all.length !== first.total) return` -> `if (false) return` | CY-09 2/2 | `T1-GATE t1-carry PASS carried=true` |
| 20a | fetch error read as missing | t1-source-io.js:45 | `if (!r.error && new RegExp(`(^\|\\s)not our ref ${sha}(\\s\|$)`).test(text)) missing` -> `if (true) missing` | RA-12 1/1, CY-20 1/4 | none: `source commit does not exist` is refused as well. The wrong reason is what the test sees |
| 20b | fetch error read as fetched | t1-source-io.js:46, t1-source-io.js:50 | `else return gh.fail('fetch', lib.oneLine(` -> `else if (false) return gh.fail('fetch', lib.oneLine(`; `if (!missing.includes(sha) && !hasCommit(gh, sha)) return` -> `if (false) return` | RA-12 1/1 | none in the lookup: `t1-range.sh` then fails on the unknown commit. `fetchCommits` answers "present" |
| 21 | missing commit of a failed run read as other code | t1-source-io.js:119 | `if (!equal && !gone && !sameCode(ctx, row.headSha)) continue;` -> `if (!equal && (gone \|\| !sameCode(ctx, row.headSha))) continue;` | RA-11 1/2, CY-20 1/4 | `T1-GATE t1-carry PASS carried=true` |
| 22a | needsProof check | t1-source.js:78 | `if (needsProof && manifest.full_proof !== true)` -> `if (false)` | CY-13 1/2, EK-07 3/37, EK-08 1/9, SQ-07 8/8 | `T1-GATE t1-carry PASS carried=true` |
| 22b | `null` accepted | t1-source.js:78 | `manifest.full_proof !== true` -> `manifest.full_proof === false` | SQ-07 7/11, CY-04 2/37, EK-03 2/36 | `T1-GATE t1-carry PASS carried=true` |
| 22c | t1-paths.sh error read as "no" | t1-source-io.js:60 | `if (r.error \|\| r.status !== 0 \|\| rest.pop() !== '') return gh.fail(check, `${script} failed`);` -> `if (r.error \|\| r.status !== 0 \|\| rest.pop() !== '') return [];` | CY-13 1/2, EK-08 1/9 | `T1-GATE t1-carry PASS carried=true` |
| 22d | t1-paths.sh error read as "needed" | t1-source-io.js:60 | `if (r.error \|\| r.status !== 0 \|\| rest.pop() !== '') return gh.fail(check, `${script} failed`);` -> `if (r.error \|\| r.status !== 0 \|\| rest.pop() !== '') return ['x'];` | CY-13 1/2 | none: a full run, with a wrong reason. This direction is safe |
| 23a | recorded base equal to the commit | t1-source-io.js:198 | `if (base === sha) return` -> `if (false) return` | EK-08 2/9, MK-07 1/1 | `T1-GATE t1-evidence PASS run=5` |
| 23b | recorded base unknown | t1-source-io.js:199 | `if (fetchCommits([base, sha], gh).missing.length) return` -> `if (fetchCommits([base, sha], gh).missing.length && false) return` | EK-08 1/9 | none: `git merge-base` then fails, exit 2 instead of 1 |
| 23c | recorded base not an ancestor | t1-source-io.js:202 | `if (r.status === 1) return 'recorded` -> `if (false) return 'recorded` | EK-08 1/9 | none on a branch: the merge-base check (RP-23d) refuses it too. The test sees the other reason. On the main branch there is no second check: RP-23e |
| 23d | recorded base not the merge-base | t1-source-io.js:209 | `if (found !== sha && found !== base) return` -> `if (false) return` | EK-08 2/9 | `T1-GATE t1-evidence PASS run=5` |
| 23e | recorded base not an ancestor, push to the main branch | t1-source-io.js:202 | `if (r.status === 1) return 'recorded` -> `if (false) return 'recorded` | SQ-41 1/1 | the rule returned "met" |
| 24a | exit status of t1-carry.js | t1-carry.sh:51 | `wait "$pid" ⏎ rc=$?` -> `wait "$pid" ⏎ rc=0` | CY-17 1/1 | `T1-GATE t1-carry PASS carried=true` |
| 24b | shape check | t1-carry.sh:70 | `const c = require(process.argv[1]).parseCarry(require("fs").readFileSync(process.argv[2], "utf8")); ⏎   if (!c)  ...` -> `process.stdout.write(require("fs").readFileSync(process.argv[2], "utf8 ...` | CY-17 1/1 | `T1-GATE t1-carry PASS carried=true` |
| 25a | verdict: `carry` complete | t1-verdict.js:65 | `if (!c) return fail('scope named no complete source');` -> `if (!c) return { code: 0, outcome: 'scope-skip', bad: [], message: 'mu ...` | VK-01 1/3, VK-02 5/5 | `scope-skip`, exit 0, for a shortened run without a source |
| 25b | verdict: base | t1-verdict.js:66 | `if (typeof scope.base !== 'string' \|\| !SHA_RE.test(scope.base)) return` -> `if (false) return` | VK-03 1/1 | `source=5001 attempt=2 source_sha=ccccccccccccccccccccccccccccccccccccc ...` |
| 25c | verdict: event | t1-verdict.js:67 | `if (run.event !== 'push') return` -> `if (false) return` | VK-04 1/1 | `source=5001 attempt=2 source_sha=ccccccccccccccccccccccccccccccccccccc ...` |
| 25d | verdict: gates skipped | t1-verdict.js:63 | `if (ran.length) return` -> `if (false) return` | VK-01 2/3 | `source=5001 attempt=2 source_sha=ccccccccccccccccccccccccccccccccccccc ...` |
| 25e | verdict: scope success | t1-verdict.js:79 | `scope.result === 'success' && scope.code === 'carried'` -> `scope.code === 'carried'` | VK-01 1/3, VK-06 1/1 | `T1-GATE t1-verdict CARRIED source=5001` |
| 26 | verdict: attempt equality | t1-verdict.js:69 | `if (c.decided_attempt !== run.run_attempt) {` -> `if (false) {` | VK-05 1/2 | `T1-GATE t1-verdict CARRIED source=5001` |
| 27a | earlier attempt ran a gate (rule) | t1-source.js:117 | `if (!jobs.length \|\| ![...gateJobs(jobs, registry).values()].flat().every(isSkipped)) return true;` -> `if (!jobs.length) return true;` | SQ-26 1/1, CY-10 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 27b | missing earlier attempt | t1-source.js:117 | `if (!jobs.length \|\| ![` -> `if (![` | SQ-26 1/1, CY-10 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 27c | lookup does not ask about earlier attempts | t1-carry.js:52 | `if (attempt > 1 &&` -> `if (false &&` | CY-10 1/2 | `T1-GATE t1-carry PASS carried=true` |
| 28 | reader: record attempt equal to the live attempt | t1-source-io.js:220 | `if (m.run_attempt !== run.attempt \|\| carry.decided_attempt !== run.attempt)` -> `if (false)` | EK-12 2/6 | `T1-GATE t1-evidence PASS run=5` |
| 29 | `t1-evidence` acts on checkSource | t1-evidence.js:116 | `if (!res.ok) {` -> `if (!res.ok && res.source) { ⏎     Object.assign(res, { jobs, manifest:  ...` | EK-03 35/36 | `T1-GATE t1-evidence PASS run=5` |
| 30a | `t1-main-status` acts on checkShortened | t1-main-status.js:44 | `if (!res.ok) lib.fail(` -> `if (!res.ok && !res.source) lib.fail(` | MK-03 1/1 | `T1-GATE t1-main-status PASS run=5` |
| 30b | `t1-main-status` stops at a shortened run | t1-main-status.js:89 | `if (s.state !== 'scope-skip') {` -> `if (s.state !== 'scope-skip' && s.state !== 'carried') {` | MK-03 1/1 | `T1-GATE t1-main-status PASS run=1` |
| 31 | cache-key check on the main branch | t1-carry.js:56 | `if (onMain) { ⏎     const keys` -> `if (false) { ⏎     const keys` | CY-11 11/12 | `T1-GATE t1-carry PASS carried=true` |
| 32 | T1_REGISTRY ignored by the lookup | t1-carry.sh:45 | `unset T1_REGISTRY GH_REPO GH_HOST` -> `unset GH_REPO GH_HOST` | CY-03 2/2 | `T1-GATE t1-carry PASS carried=true` |
| G1 | `timeout` removed | t1-carry.sh:49 | `timeout --kill-after=5 "$limit" node` -> `setsid node` | CY-14 3/3 | not a green case: the step did not end at its limit |
| G2 | kill of the process group | t1-carry.sh:55 | `kill -KILL -- "-$pid" 2>/dev/null \|\| :` -> `(removed)` | CY-14 3/3 | not a green case: a live process id was left |
| G3 | `lib.error` in the lookup path | t1-carry.js:43 | `, onError: unanswered }` -> `}` | CY-15 2/2 | not a green case: the reason was the marker `T1-GATE t1-carry ERROR`, not a sentence |

## Notes

- **IDs named in the plan that stay green for one row**, each beside other red IDs of the same row: EK-09 in 10a (its cases are a fetch that works and a remote that is unreachable; a missing commit is EK-03's row), CY-20 in 10b (no case with an equal tree id; SQ-04 and EK-03 have it), RA-03 in 18c (it tests `total_count`; RA-04 and CY-09 test repeated ids).
- **RP-09 was green at first.** No CY-05 case failed without the always-code list, because the real allowlist matches none of those paths. A CY-05 case with an allowlist that exempts its own change was added in `ad34ae79`; it prints the false green. SC-15 to SC-17 cover the same rule in the classifier.
- **RP-23e had no test.** SQ-41 was added in `f79fc6a4`.
- **RP-11b, RP-19, RP-23e, RP-27c and RP-04b, 04c, 05c** are additions or adjusted patches. 11b takes the latest gate start, which is what the run start of a partial re-run amounts to. 19 also removes the count check, because that check alone already refuses a missing page.
- The rows of the developers' reports (`agents/`) that are not in this table were not repeated. Gate 3b repeated 14 of them.
- Red on real runs: P-5a and P-5b (attempt), S-3 (guard), in `canary-evidence.md`.
