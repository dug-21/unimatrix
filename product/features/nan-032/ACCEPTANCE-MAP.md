# nan-032 Acceptance Criteria Map

SCOPE.md holds the full AC text. Decisions D-023 to D-037 are applied.

| AC-ID | Description | Verification Method | Verification Detail | Status |
|-------|-------------|--------------------|--------------------|--------|
| AC-01 | Eight single-cell suites run and pass on arm64 with the x64 recipes | shell | `just t1-evidence` rows on delivery HEAD; `run:` lines, flags, condition, timeout equal the x64 jobs; `found=arm64` in all 8 runner lines | PENDING |
| AC-02 | `-arm64` Node suites run on 22 and 24, `latency` has one arm64 cell; `modes: ["local","remote"]` | test | `registry.test.js` (fails on an unregistered client job id); evidence rows; `found=arm64` in 6 gating Node cells; TLS cases executed | PENDING |
| AC-03 | No arch-independent job has an arm64 cell | file-check | Inspect `t1-registry.json` and `t1-jobs.yml`; evidence listing | PENDING |
| AC-04 | arm64 consumers use the arm64 binary of the same run | shell | `binary-verify` PASS in each consumer log; X64 and ARM64 server artifacts in the run; arm64 one is an aarch64 ELF | PENDING |
| AC-05 | Both architectures' rust-test and infra-smoke reports downloadable from one run | shell | `gh run download` of the delivery run; all four non-empty | PENDING |
| AC-06 | arm64 `ort-install` uses the provisioned Python | manual | arm64 log: `setup-python` before `ort-install`, interpreter path is the provisioned one; no extra step on x64 | PENDING |
| AC-07 | A real arm64-only failure turns the verdict red | manual | Canaries K1 (`rust-test-arm64`) and K2 (`node-hook-client-arm64`, Node 22): run ID, red arm64 cell, green x64 counterpart, red verdict; markers committed before push | PENDING |
| AC-08 | Removing an arm64 gating job from `needs`, or a non-success result, makes the verdict non-zero | test | `just ci-selftest`: all 11 ids removed (exit 2) and given `failure`, `cancelled`, `skipped`, `abandoned`, empty, unknown (exit 1) | PENDING |
| AC-09 | Evidence lists each arm64 cell and names a missing or bad one | test | Selftests for missing and failed cells; `just t1-evidence` exits 0 on delivery HEAD with 15 identifiable arm64 rows | PENDING |
| AC-10 | Docs-only change skips arm64; SCOPE-SKIP, exit 0; classifier files unchanged | shell | `git diff` of `t1-scope.sh`, `change-base.sh`, `noncode-paths.txt` empty; scope-skip selftest; canary K5 | PENDING |
| AC-11 | arm64 `latency` failure changes neither verdict nor evidence; unfinished-run rule unchanged | test | E-7 and RR-08 cover the arm64 cell once in the fixture; E-2, E-4, RR-47 pass unmodified; `t1-runs.js` diff empty | PENDING |
| AC-12 | Warm run (both builds) within 15 min, or 20 with the full `negative-proof` | shell | `just t1-evidence` duration line, warm and no `OVER`, on at least two full attempts of final HEAD; selftests for `full_proof` combinations and the line (limits, `OVER`, 17 min both ways, missing fields, negative time) | PENDING |
| AC-13 | `engines.node` is `>=22` in both packages | grep | `"node": ">=22"` in `packages/unimatrix/package.json` and `opencode-plugin/package.json` | PENDING |
| AC-14 | Only Node 22 and 24 set; matrices `['22','24']`, pins `'24'`, `latency` `'22'` | grep | Search `t1-jobs.yml`, `t1-macos.yml`, `t1-provision/action.yml`, `t1-registry.json`; `registry.test.js` | PENDING |
| AC-15 | `just ci-selftest` passes on Node 24 with no fewer tests | shell | Count from T1 log at least the higher of 362 and the delivery-base count; same count on Node 18; empty match exits non-zero | PENDING |
| AC-16 | macOS runs legs 22 and 24 only, wiring suite on both | test | `macos` selftests; `just t1-macos-status` on delivery HEAD is valid or `missing` | PENDING |
| AC-17 | Docs, comments, tests, assertions no longer describe 18/20 as supported | grep | Places in SCOPE Background 6, then `packages/`, `scripts/`, `README.md`, `docs/` | PENDING |
| AC-18 | Run maps to the registry; no earlier x64 or Windows job lost | shell | `just t1-evidence` exit 0 with 45 cells; compare cell list with base commit | PENDING |
| AC-19 | No quarantine, skip or loosening to reach green | shell | `git diff` of `quarantine.json`, nextest settings and test files against delivery base; any exception has a human register row | PENDING |
| AC-20 | A `!:` commit on `main` names the Node >= 22 floor and the drop of 18/20 | shell | Gate 3c: `engines` commit subject equals the brief's text, no other `!:`; after `gh pr merge --rebase`, `git log origin/main --format=%s` holds it once. Closes after merge; until then "inputs verified, closes after merge" | PENDING |
| AC-21 | Devcontainer Node feature pinned to 24 | file-check | `.devcontainer/devcontainer.json`; no rebuild required (D-026) | PENDING |
| AC-22 | macOS leg-22 limits hold | manual | Step limit (300 s) above leg limit (270 s); step limits sum below `timeout-minutes`; measured leg-22 time recorded, or no runner stated | PENDING |
| AC-23 | Dry run cited and predates the first arm64 job-graph commit | manual | Run ID, commit, result per recipe, disposition per failure, suites not repeated with reason; run created before commit C | PENDING |
| AC-24 | Wrong architecture and missing `openssl` fail by name; `scope`, `t1-verdict`, `macos-status` skip `openssl`; `canary/*` saves no Rust cache | test | `tools-check` selftests T-1 to T-12; `found=arm64` in all 14 gating arm64 cells; cache lists of K1, K2, K4 (before close), K5 hold no Rust cache; the dry run does not count. Fork PRs save none (D-036), checked by reading the `save-if` rule | PENDING |
| AC-25 | One purge before the run AC-12 cites; `main` and open PRs untouched | shell | Evidence: list before, open PRs, deleted entries, list after; no other ref remains and no kept entry deleted; `ci-cache` selftests C-9 to C-12 | PENDING |
| AC-26 | A closed PR's caches are deleted (fork and merge-conflict closes excluded, D-037) | manual | K4 draft PR with base set to stand-in main: seed entries listed, PR closed, `pr-cache-clean` run cited, entries gone and nothing else. If no run starts, pending until the first PR closed after merge | PENDING |
| AC-27 | Close workflow never deletes `main` or another open PR's caches; no caches is success | test | `ci-cache` selftests C-1 to C-8 (incl. fork head named `main`, shared head branch), checking delete calls; inspect workflow against SPEC FR-40 | PENDING |
| AC-28 | Cache size and entry count recorded three times | shell | `just ci-cache-usage` with date, SHA, open PRs: before purge, after purge, after merge (posted on #1133; closes the AC) | PENDING |
