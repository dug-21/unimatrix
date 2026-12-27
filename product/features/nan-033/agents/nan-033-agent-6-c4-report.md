# nan-033 C4 run access — agent report (nan-033-agent-6-c4)

## Files (not committed)
- `scripts/ci/t1-gh.js` (185 lines): `reader(gate, {onError, timeoutMs})`, `exec`, `fail`, `runRows`, `allJobs`, `attempts`, bounded `manifest`
- `scripts/ci/t1-runs.js` (182 lines): `gateIds`, `parseCarry`, `manifestAgrees` kind `carried`; exports `SHA_RE`, `VERDICT`
- `scripts/ci/test/source.test.js` (new, 292 lines): RA-01 to RA-09, RA-15, RA-16
- `scripts/ci/test/fixtures/rerun-run.json` (new): capture of run 52004967031, both attempts
- `scripts/ci/test-support/gh-stub.js`: exports `stubGh`; nothing else changed

## Tests
- `source.test.js`: 15 pass, 0 fail
- `just ci-selftest`: 464 pass, 0 fail; no existing test edited
- `just size-ratchet-gate`: PASS (covers `.rs` files only, #6020)
- Seen red with the guard removed (11 mutations, one at a time): SIGKILL, limit on `manifest`, limit on `auth`, unique-id check, changed `total_count`, repeat across ranges, attempt number, manifest size, link check, `carry` in a full or scope-skip record, push-only event (run and record check removed together). Not yet in `testing/red-proof.md`.

## Open points
1. RA-10 to RA-14 are not written. They test `fetchCommits`, which is in `t1-source-io.js` (C3, wave 2). The C3 agent must add them, with the CHK of GitHub's real text for an unknown SHA.
2. RA-02 says every member throws. `manifest()` returns `{error}` on a failed or timed-out download, as the pseudocode says; C3 turns it into a refusal or `fail`. The test asserts that.
3. Run 52004967031 is older than the registry change of #1133, so `runKind` gives `incomplete` for its green attempt 2. SQ-22 cannot use the capture with today's registry as it is.
4. `source.test.js` has about 200 lines left below 500. If the SQ cases need more, split by subject and keep the IDs.
5. `hang` in `gh-stub.js` never ends. RA-02 uses its own child that ignores TERM and ends after 15 s, so a missing limit is red and does not block CI (#6314).

## Added beyond the pseudocode
- `runRows` with an unusable range and `attempts` with an unusable count end in `fail`. Otherwise the first ends in an uncaught `RangeError` and the second returns an empty list.

## Checked on GitHub
- Field names of the raw run and attempt objects match `toRow` and `attempts` (runs 52036905797, 52004967031).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6242 (paged lists), #6244 (explicit test file list); ADRs read: #6308, #6277, #6285, #6020
- Stored: entry #6314 "Test spawnSync time limits with a child that ignores TERM but ends by itself" via context_store
