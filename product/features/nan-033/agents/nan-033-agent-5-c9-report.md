# nan-033-agent-5-c9 Report: C9 allowlist line

## Files modified
- `scripts/ci/noncode-paths.txt`: one line `product/process-findings/**` after `product/growth/**`
- `scripts/ci/test/scope.test.js`: SC-19 list `B1`, one changed line (the list shares lines)
- `scripts/ci/test/prune.test.js`: new case PR-11 (AC-23) and two helpers added to the import; existing cases unchanged

## Results
- `node --test scripts/ci/test/scope.test.js scripts/ci/test/prune.test.js`: 113 pass, 0 fail (SC-18, SC-19, SC-23 included)
- Without the new line in `noncode-paths.txt`, PR-11 fails; line restored afterwards
- `just size-ratchet-gate`: PASS
- Reader search: no reader of `process-findings` in `.github`, `scripts`, `packages`, `crates`, `product/test` or `justfile`
- `product/process-findings` holds only non-executable `.md` files
- Hook-client size gate: not run, no file under `packages/` changed. No dependency change

## Issues
- The comment above PR-05 in `prune.test.js` says "the 22 valid ones"; the list now has 23 lines. Left unchanged because existing cases must stay unmodified. No effect on the test.
- Not committed, as instructed.

Unimatrix entries consulted: #6283 (full text); #6117, #6244 (briefing summary only)

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6117 (prune), #6244 (`node --test` needs explicit files); then context_get #6283
- Stored: nothing novel to store -- one allowlist line and one case built from existing fixtures; the rules are already in #6283 and #6117
