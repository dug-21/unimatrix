# nan-033 C6 verdict and record: agent report (nan-033-agent-9-c6)

## Files (not committed)
- `scripts/ci/t1-verdict.js` (229 lines): `carried` row, attempt check, `run_attempt` and `carry` in the record, log and summary text, `CARRIED` marker. No API call
- `scripts/ci/test/verdict-carry.test.js` (new, 21 tests): VK-01 to VK-14
- `scripts/ci/test/verdict.test.js`: one line, the two new record fields in the key list of VC-01

## Results
- `verdict-carry.test.js`: 21 pass, 0 fail
- `just ci-selftest`: 698 pass, 0 fail (303 s, with other agents working in the same worktree; includes their files as they were then)
- `just size-ratchet-gate`: PASS (`.rs` files only). `just one-method-guard`: PASS

## Notes
- VK-12 runs `t1-carry.sh` directly: the recipe `just t1-carry` arrives with C1 (wave 4). The test plan names the recipe.
- VK-11 and VK-12 use the C2, C7 and C8 files of this wave. Commit them together, or both tests are red.
- A `carry` beside another code value is red even if malformed; only empty, null or missing counts as absent.
- No change needed in `t1-runs.js` or `gh-stub.js`.

## Red proof (NFR-04)
Each rule was removed or weakened alone in a copy of `scripts/`; `verdict-carry.test.js` was run there. The unchanged copy was green; all 18 changes were red.

| Rule removed or weakened | Red tests |
|---|---|
| every gate skipped | VK-01 (table, each gate), VK-05 (order) |
| `cancelled` accepted as skipped | VK-01 (table, each gate) |
| `abandoned` accepted as skipped | VK-01 (table, each gate) |
| `carry` complete | VK-01 (table), VK-02 (all five), VK-05 (order), VK-13 |
| base is a SHA | VK-03, VK-05 (order), VK-13 |
| base is a string | VK-03 |
| event is `push` | VK-04, VK-05 (order) |
| own attempt known | VK-05 |
| `decided_attempt` equals own attempt | VK-05 |
| equality weakened to "lower" / to "higher" | VK-05 / VK-05 |
| scope result `success` | VK-01 (table), VK-06 |
| no `carry` beside `true` or `false` | VK-01 (table, carry beside another code) |
| exact `code` value | VK-01 (table) |
| `GITHUB_RUN_ATTEMPT` canonical / safe integer | VK-05 / VK-05 |
| `carry` in the record | VK-05, VK-10, VK-11 |
| `run_attempt` in the record | VK-05, VK-07, VK-09, VK-10, VK-11 |

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6318 (mutate a copy of `scripts/` for the red proof, applied); ADRs read: #6285, #6277
- Stored: nothing novel to store -- the technique used is #6318; the rest is the pseudocode as written
