# C11 state-test-carry-in (JS)

**Purpose:** apply the clock pin in `packages/unimatrix/test/hook-client/state.test.js` as it is (AC-14, D-002, cause C3).

## Change

```
git show 0f96ff57 -- packages/unimatrix/test/hook-client/state.test.js | git apply
```

Take the test hunk only. The same commit also edits `product/features/1092/DECISIONS.md`; leave that out. Do not cherry-pick.

Effect, inside the prune boundary test: save `Date.now`, replace it with a fixed value, compute the cases, write the offset files, call `state.pruneOffsets(dir)`, and restore in `finally`. Assertions on kept and pruned files stay outside the `try`.

C8 later adds the mode comment to line 1 of this file; the hunk does not touch that line.

## Errors

If the hunk does not apply, stop and report. Do not rewrite it by hand.

## Key test scenarios

- The diff of the file equals the hunk of `0f96ff57`.
- `node --test` on the file passes; the static test count is unchanged.
- With a wrapper that advances the clock by 1 s on each `Date.now` call before the pin, the boundary case still passes.
