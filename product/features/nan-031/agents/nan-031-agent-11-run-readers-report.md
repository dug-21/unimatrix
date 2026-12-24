# nan-031-agent-11-run-readers Report (C4, build-order step 4)

Not committed, not pushed (as instructed). `crates/**` and `rust-size-baseline.json` not touched, cargo not run.

## Changed
- `scripts/ci/`: `t1-runs.js`, `t1-evidence.js`; new `t1-gh.js`, `t1-main-status.js`, `t1-range.sh`, `ci-machinery.sh`
- `justfile`: `t1-main-status`
- `scripts/ci/test/`: `evidence.test.js`, `prune.test.js` (SC-25); new `evidence-skip.test.js`, `machinery.test.js`, `main-status.test.js`, `fixtures/scope-skip-run.json`
- `scripts/ci/test-support/gh-stub.js` (new): the stub `gh` moved out of `evidence.test.js` and extended
- Six process files: `uni-zero-delivery/SKILL.md`, `uni-validator.md`, `uni-tester.md`, `uni-delivery-protocol.md`, `uni-bugfix-protocol.md`, `USAGE-PROTOCOL.md`

## Tests
- `just ci-selftest`: 359 pass, 0 fail (Node 18 only; CI uses Node 20). 306 before.
- Ten deliberate breaks, nine caught. The tenth, `t1-range.sh` reading the allowlist of `<from>`, cannot change a result: if the two lists differ, the always-code rule already decides.
- `just t1-evidence` on the real, unpushed HEAD: exit 1, no run on HEAD, `CI machinery changed (34 files)` printed first.
- `just one-method-guard`: PASS. Hook-client size gate: not run, no `lib/hook-client` change. No dependency change.
- `just t1-main-status` was not run against the real `main`.

## Process text (RR-60 to RR-63)
- A script took each new text from the brief and put it at the brief's line numbers. A second, separate script then compared the files with the brief using `grep -F`: all 17 texts are present exactly once, 15 as whole lines apart from indentation; the other two (`uni-tester.md:116`, `USAGE-PROTOCOL.md:158`) are the partial replacements the brief asks for. All 17 are also in ARCHITECTURE section 5. The shared rule is present once per file. The old phrases are gone.
- The diff was read in full and holds nothing else.
- `SKILL.md:42`, `uni-validator.md:149`, `uni-tester.md:158` (pre-edit numbers) are unchanged.
- RR-62 search: no consumer missing from ARCHITECTURE section 5.

## Departures from the pseudocode
1. A full run also needs a `t1-gates.json` that agrees with the job list, or it does not pass (1 if it disagrees, 2 if it cannot be downloaded). The pseudocode reads it only for the cache state. Test plan RR-06 ("and the reverse") and RR-07 ("on any run") ask for this. Effect: a green full run whose artifact is missing or expired needs a re-run.
2. `t1-main-status` checks the manifest of each skipped run before passing over it; a contradiction is `incomplete`, a failed download exit 2. Asked for by RR-54 and by ARCH 5 ("proven"), absent from the pseudocode.
3. New `t1-gh.js`, not in the brief's file list: `gh`, registry and manifest access shared by both readers.

## Issues
- The skip fixture is synthetic. To replace it, write the capture to `fixtures/scope-skip-run.json` with the keys `run` (`gh run list` row), `info` (`run_attempt`, `run_started_at`), `jobs` (jobs API rows) and `manifest` (`t1-gates.json`). The tests replace only SHA, run ID and base, reading the originals from the file. The unexpanded matrix job names in it are a guess at GitHub's text; three forms are tested.
- Fixture only: untested code then docs (RR-43), and the fork path (RR-07a to RR-07c), unproven until a real fork PR (E4).
- The macOS lookup test waits for the real 20 s `gh` limit in `t1-macos.js`; `ci-selftest` now takes about 75 s here.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- surfaced #6110 and #6088; binding ADRs read by ID
- Stored: entry #6111 "Testing scripts/ci readers: run a copy of scripts/ci in a fixture repo, and rewrite captured run records by string swap" via context_store

Unimatrix entries consulted: #6103, #6078, #6088, #6101, #6105, #6077
