# nan-025-agent-7-c11-gate-contract — C11 report

## Files
- scripts/ci/gate-lib.sh, scripts/ci/gate-lib.js (shared contract; created first)
- scripts/ci/gate-run.sh, scripts/ci/t1-verdict.js, scripts/ci/t1-evidence.js, scripts/ci/one-method-guard.js
- scripts/ci/test/verdict.test.js, evidence.test.js, guard.test.js
- scripts/ci/test/fixtures/gh-run-view-jobs.json (PLACEHOLDER, see Issues)

## Tests
`node --test scripts/ci/test/`: 96/96 pass. This includes the deny, infra-smoke and quarantine tests that other agents had already written. My files: verdict 11, evidence 12, guard 33.

## Issues
1. **Fixture is a placeholder.** It is schema-faithful: its field set is copied from real run 46706031192, which was in progress when I read it, and it is generated from the registry with every cell set to success. Its `_provenance` key marks it for replacement with a real green T1 capture in Wave 4, as the test plan requires.
2. **gh does not support `attempt` here.** The installed gh rejects `--json attempt` on `run list` and `run view`. t1-evidence reads the attempt through `gh api .../runs/<id> --jq .run_attempt` instead. The pseudocode's field list was adjusted to match.
3. **one-method-guard fails on HEAD with 43 hits.** These are retired forms in protocols, rules and USAGE-PROTOCOL. This is expected until the C12/C13 Wave 4 edits, so GC-1 cannot pass before Wave 4.
4. **ratchet.test.js and scope.test.js were not written.** They are owned by C9 and C8; scope is Wave 3.
5. **Test seams added:** env `T1_REGISTRY` (registry path override, used by t1-verdict and t1-evidence) and an optional `[repo-root]` argument for one-method-guard.
6. Local Node is v18.20.8. CI uses Node 20.

## Knowledge Stewardship
- Queried: context_briefing failed (pool timeout). context_get #6015 (ADR-010) and context_search for patterns returned #5192, #5180 (marker/exit-code gating), which were applied.
- Stored: entry #6026 "gh run list/view --json may lack 'attempt'; read run_attempt via gh api" (pattern).

## Wave 4 update — real fixture
- The fixture is now a real capture of run 46733828603 (sha 2db3de9b825e4b1816a5d019f13cfac6ec7dd3cf, attempt 4, conclusion success): 46 jobs, all success. It came from `gh api --paginate .../runs/<id>/jobs?filter=latest&per_page=100`. The `_provenance` marker has been removed.
- **Defect found and fixed in t1-evidence:** `gh run view --json jobs` stops at 30 jobs, so 16 cells were reported missing. t1-evidence now reads jobs from the paginated jobs API (latest attempt for each job). E-1 now checks that the fixture contains every registry cell (46).
- **Defect found and fixed:** the installed gh has no `--commit` flag. The run list now relies on select() to filter by headSha; a run that is not found still produces a blocker.
- Test results: `node --test scripts/ci/test/` passes 154/154. `just t1-evidence` on HEAD 2db3de9b exits 0 and prints `T1-GATE t1-evidence PASS run=46733828603 attempt=4 sha=2db3de9b…`.
