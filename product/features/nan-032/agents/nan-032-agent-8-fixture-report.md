# nan-032-agent-8-fixture Report (commit D)

Not committed, not pushed. Written 2026-12-26T15:23:46Z.

## Changed
- `scripts/ci/test/fixtures/gh-run-view-jobs.json`: captured from T1 run 51965462602 (commit 31012bbe) with the request and fields of `t1-gh.js` `jobs()`; 45 jobs in API order, values untouched, no `synthetic` key. `jobs[3]` is `rust-test-arm64`, a gating job, as E-2 needs.
- `product/features/nan-032/testing/delivery-evidence.md` (new)

No selftest needed a change. `scope-skip-run.json` untouched.

## Tests
- `just ci-selftest`, Node 18.20.8: 433 pass, 0 fail, 0 skipped. Not run locally on Node 24.
- `just t1-evidence` at 31012bbe: exit 0, PASS.
- Size gate not run: `lib/hook-client/` untouched.

## Evidence
- AC-01, 02, 04, 05, 15: the parts readable from this run hold.
- AC-06: order and provisioned environment hold; the `python3` path is shown only through `pythonLocation`, not printed by `ort-install`.
- The run is of commit C. ACs that name the delivery HEAD need the final run.
- For AC-12: this run had a cold `build-arm64`, so it does not count.

## Commit
- The commit message must cite run 51965462602.
- The test plan says commit D holds one JSON file under `scripts/ci/**`; that holds.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6228 (recapture rule), #6221 (runner check), #6111 (do not repair captured records) applied
- Stored: nothing novel to store -- the capture procedure is in the pseudocode and #6228

Unimatrix entries consulted: #6111, #6221, #6228
