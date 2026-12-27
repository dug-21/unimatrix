# C11 Selftests, fixtures and the red proof

Risks R-01, R-20. AC-14, NFR-04, NFR-06.

## Extending `gh-stub.js`

| Addition | Used by |
|---|---|
| Run rows for `actions/workflows/t1.yml/runs`: `created` range, `per_page`, `page`, `total_count` (settable to a wrong value), optional duplicate row | RA-03..06, CY-09, EK-18 |
| `attempts/<n>` and `attempts/<n>/jobs`; `jobs?filter=all`; per-record `attempts: [...]` | SQ-20..26, CY-08, CY-10 |
| `carriedRun({sha, id, base, source, ...})`: jobs of the skip fixture, record `carried` | c6, c7, c8 |
| `brokenSources()` | CY-04, EK-03, MK-03 |
| `hang: <step>` for any step, with a grandchild that ignores TERM and writes its process id | CY-14, RA-02 |
| `failWith: {step, text}` with real messages | CY-15 |

Rules:
- Defaults keep every existing test unmodified. A run without `attempts` has one attempt, made from `run` and `jobs`.
- An unknown request ends the stub with exit 1 and `unexpected request`. It must never answer an empty list, which could read as "no newer failure".
- `git` failures come from a real remote (deleted, unknown SHA, closed port). A `git` shim is used only for a hang, a translated text and a failing `diff`.
- Every run goes through `cleanEnv()`. New variables start with `T1_`, so they are scrubbed; `GITHUB_SHA`, `GITHUB_REPOSITORY`, `GITHUB_RUN_ID`, `GITHUB_RUN_ATTEMPT`, `GITHUB_REF`, `GITHUB_EVENT_NAME` and `GH_TOKEN` are set explicitly by each case, because T1 sets them for real.
- The branch name comes from `T1_MAIN`, or the suite is red on the stand-in.
- No test reads an allowlisted path of this repository: T1 has pruned it.
- Files stay under 500 lines. If `carry.test.js` would exceed that, split it by the headings of c2 and keep the IDs.

The captured shortened run replaces the hand-written `carriedRun` data after P-2, as a data-only change. Commit it as the code commit P-7, before the stand-in is built, so that no proof has to be repeated.

## Red proof (NFR-04)

A test that has never been red proves nothing about a false green. Each mutation below removes one rule; the named tests must then fail.

**Method**
1. In a scratch clone of the tip under test, run the named test unmutated: green.
2. Apply one mutation as a patch to the script, never to a test.
3. Run `node --test --test-name-pattern '<ID>' scripts/ci/test/<file>`. Check that the pattern selected at least one test.
4. Required: non-zero exit, `not ok` for the named ID, and the failure is the false green itself (`carried=true`, exit 0 or CARRIED), not a crash or a syntax error.
5. Reset the clone and apply the next one.

If a rule is enforced twice (for example event and `T1_BASE` in the YAML and in the wrapper), each place is mutated alone against its own test. If a mutation stays green, the test is missing or the rule is redundant: fix the test, or record why no test can tell the difference. The developer does this while writing the test; Stage 3c repeats the whole table on the merge candidate.

**Record**: `product/features/nan-033/testing/red-proof.md`, with the commit SHA and one row per mutation: `RP-id | file:line | patch (one or two lines) | test ID | result unmutated | result mutated | the false green printed`. If a later commit changes `scripts/ci/**`, `.github/**` or `justfile`, the table is run again. No mutation script is committed under `scripts/ci`.

| RP | Rule removed | Must turn red | AC |
|---|---|---|---|
| 01 | Head repository check | SQ-01 fork, CY-04 | 08 |
| 02 | Workflow path check | SQ-01, CY-04 | 08 |
| 03 | Event check of the source | SQ-01, CY-04 | 08 |
| 04 | Wrapper's own event check | CY-02 dispatch, `pull_request` | 08, 09 |
| 05 | Conclusion and `runKind` = full | SQ-02, SQ-03, CY-07 | 04, 07 |
| 06 | `classifyJobs` blockers | SQ-02 duplicate, unmapped | 07 |
| 07 | Record: outcome; then `sha`; then `run_id`; then "not downloadable" (four patches) | SQ-05, CY-04, EK-03 | 04, 07, 12 |
| 08 | `t1-range.sh` result | CY-05, CY-06, EK-03 | 06 |
| 09 | Always-code list in the lookup path | CY-05 `scripts/ci`, workflow, `justfile`, allowlist | 06 |
| 10 | Refusal of a missing source commit; then only for an equal tree id | SQ-04, CY-20, EK-09 | 07 |
| 11 | Age limit; then age from the run start instead of the earliest gate; then acceptance of a missing time | SQ-06, SQ-30, SQ-32 | 07 |
| 12 | Start in the future | SQ-33 | 07 |
| 13 | Search for disqualifying runs | SQ-08, CY-04, EK-04, MK-04 | 07, 12, 13 |
| 14 | Failed gate in cancelled and unfinished runs; then only `failure` recognised | SQ-11 | 07 |
| 15 | Default class for unknown conclusions | SQ-12, SQ-13 | 07 |
| 16 | Per-attempt judgement (latest only) | SQ-20, SQ-21, SQ-23, CY-08, EK-05 | 07 |
| 17 | "Older" by creation instead of end; then `<=` for `<` at `T0`; then missing end read as old | SQ-14, SQ-34, SQ-36 | 07 |
| 18 | `total_count` check; then self-in-list check; then unique ids | RA-03, RA-04, CY-09 | 07 |
| 19 | Paging | CY-09 page 2 | 07 |
| 20 | Fetch error read as "missing" for a failed run, and as readable for a source | RA-12, CY-20 | 07, 12 |
| 21 | Missing commit of a failed run read as other code | RA-11, CY-20 | 07 |
| 22 | `needsProof` check; then `null` accepted; then a `t1-paths.sh` error read as "no", and as "needed" (CY-13 with `full_proof: true`) | CY-13, EK-07, EK-08 | 19 |
| 23 | Reader's checks of the recorded base, one patch each | EK-08, MK-07 | 19 |
| 24 | Exit status of `t1-carry.js` in the wrapper; then the shape check | CY-17 | 07, 20 |
| 25 | Verdict: `carry` completeness; base; event; gates skipped; scope success (five patches) | VK-01..04, VK-06 | 10 |
| 26 | Verdict: attempt equality | VK-05 | 10, 27 |
| 27 | Earlier attempt ran a gate; then a missing attempt | SQ-26, CY-10 | 27 |
| 28 | Reader: record attempt equal to the live attempt | EK-12 | 12, 27 |
| 29 | `t1-evidence` calls `checkSource` | EK-03, all rows | 12 |
| 30 | `t1-main-status`: result of `checkShortened`; then stopping at a shortened run | MK-03 | 13 |
| 31 | Cache-key check on the main branch | CY-11, all ten | 02 |
| 32 | `T1_REGISTRY` ignored by the lookup | CY-03 | 09 |

Three rules guard against a wrongly red check or a surviving process. They are mutated the same way: `timeout` removed (CY-14 must exceed its bound), the kill of the process group removed (CY-14 must find a live process), and one `lib.error` left in the lookup path (CY-15 must exit 2).

For real runs the equivalent is a run that is red on purpose: P-5a (attempt), S-3 (guard).

## Regression checks

- REV: `git diff origin/main...HEAD -- scripts/ci/test` on existing files holds only new record fields, the B1 line, PR-11 and the MK block.
- `just ci-selftest` total is at least the count on `origin/main` plus the new tests; record both numbers.
- Run the suite ten times locally and once under CPU load. CY-14 is the only timing test; it fails only on its upper bound. No quarantine for a new test (#6128).
