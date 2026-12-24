# C11 state-test-carry-in — Test Plan

Covers AC-14 (second carry-in); #1092 cause C3. File: `packages/unimatrix/test/hook-client/state.test.js`.

## Checks

- ST-01 (CHK): the `state.test.js` hunk equals that of commit `0f96ff57`, apart from the `suite-mode` line. `git show 0f96ff57 -- packages/unimatrix/test/hook-client/state.test.js` against the feature diff.
- ST-02 (CHK): nothing else from that commit is taken; `product/features/1092/DECISIONS.md` is not in the feature diff.
- ST-03: the boundary test still asserts three files: older than the cutoff pruned; exactly at the cutoff kept; fresh kept. The case count of the file is unchanged.
- ST-04: `Date.now` is restored in `finally`, including when `pruneOffsets` throws. Later tests in the file pass.
- ST-05 (CHK, control): in a scratch copy, make `Date.now` advance by one second on each call. The old version of the test fails; the pinned version passes, because its override replaces the advancing clock. This shows the fix addresses the race.
- ST-06 (R): `state.test.js` is declared `remote`, and runs and passes in all four Linux and all four Windows `node-hook-client` cells on FB-1. Cite with PR-18.

No production change: `lib/hook-client/state.js` has no diff.
