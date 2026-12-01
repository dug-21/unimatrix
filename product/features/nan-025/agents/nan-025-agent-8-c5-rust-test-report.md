# nan-025-agent-8-c5-rust-test — C5 Rust unit tests + quarantine

## Files
- scripts/ci/rust-test.sh, scripts/ci/quarantine.js, scripts/ci/quarantine.json, scripts/ci/nextest.toml
- scripts/ci/test/quarantine.test.js, scripts/ci/test/fixtures/nextest-list.json

## Tests
- `node --test scripts/ci/test/quarantine.test.js`: 25 pass / 0 fail (Q-1..Q-16, incl. stub-cargo exit mapping 0/100/101/3/timeout/doctest/ORT-missing).
- `cargo nextest run -p unimatrix-core --profile ci --config-file scripts/ci/nextest.toml`: 17/17 pass, junit at target/nextest/ci/junit.xml.
- Real-list quarantine probe: one unimatrix-core test quarantined -> 16 run, 1 skipped, absent from junit (RT-2 lib-test half).
- Full-workspace triage (RT-1) NOT run, per instructions.

## Deviations / notes
- ORT check uses `$ORT_LIB_LOCATION/libonnxruntime.so` (default /usr/local/lib) instead of hardcoded path, so the stub test can inject it; junit path honours `CARGO_TARGET_DIR`.
- Added `quarantine.js count` subcommand (stdin list JSON -> testcase count) for override counting, replacing the inline node snippet.
- Q-6: exact match over unique binary-ids cannot yield 2 on a real list; tested via synthetic duplicated suite plus the prefix-collision case (open_ok vs open_ok_twice -> exactly 1).
- cargo-nextest 0.9.152 installed via prebuilt (get.nexte.st). shellcheck not installed; `bash -n` clean.
- Unimatrix unavailable: `Agent registry error: database error: pool timed out while waiting for an open connection`.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing / context_search -- unavailable (pool timeout); ADR content taken from ADR-INDEX.md one-liners + pseudocode.
- Stored: nothing -- server unavailable; candidate pattern: nextest `--config-file` outside .config still writes junit to <target>/nextest/<profile>/.

## Gate 3b rework (iteration 1)
- rust-test.sh: `Q="${QUARANTINE_FILE:-scripts/ci/quarantine.json}"` (default unchanged, exit-2 semantics unchanged).
- quarantine.test.js: runRustTest uses new fixture scripts/ci/test/fixtures/quarantine-empty.json; added override test (invalid override -> exit 2 quarantine; valid 1-entry override -> PASS quarantined=1).
- `node --test scripts/ci/test/`: 153 pass / 0 fail (152 + new test).

Unimatrix entries consulted: none (Unimatrix unavailable: pool timed out while waiting for an open connection).
- `just rust-test` (real path): exit 0, `T1-GATE rust-test PASS quarantined=4 wall_s=38`.
