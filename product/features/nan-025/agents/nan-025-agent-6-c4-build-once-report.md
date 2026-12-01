# nan-025-agent-6-c4-build-once report

## Files
- scripts/ci/build-release.sh (new)
- scripts/ci/binary-verify.sh (new)
- packages/unimatrix/test/helpers/real-server.js (`UNIMATRIX_BINARY` first; hard-fail if set and missing; fallbacks unchanged)

## Tests (local, test-plan/build-once.md)
Run against a temporary stand-in `scripts/ci/gate-lib.sh` written to the OVERVIEW contract, removed afterwards (C11 owns the real one).
- BO-1 PASS: build-info.json has all 7 keys, toolchain 1.89.0, sha = HEAD
- BO-2 PASS (exit 2 env), BO-3 PASS (exit 2 missing), BO-4 PASS (exec bit restored), BO-5 PASS (exit 2 sha, expected/found), BO-6 PASS (local warning; `CI=1` gives exit 2 dirty), BO-7 PASS (stub prints 0.0.1, exit 2 version)
- BO-8 PASS: `UNIMATRIX_BINARY=/nonexistent` throws the named error; with the var set to the release binary, parity-layer2* + headless-smoke 34/34 pass; with it unset, parity-layer2-uds 16/16 pass

## Timings (`build-release`, RUSTUP_TOOLCHAIN=1.89.0, devcontainer, build.jobs=6)
- Cold (after `cargo clean --release`): 213 s (3m33s)
- Warm: 92 s and 98 s. Not a no-op rebuild: the tree was dirty from concurrent agents' crate edits, so unimatrix-server recompiled. A true no-change warm run will be shorter.

## Issues
- Depends on C11 `scripts/ci/gate-lib.sh` (`gate_*`, `need_cmd`, `gh_escape`, `workspace_version`). The scripts fail until C11 lands it.
- Added `need_cmd node` to both scripts (build-info is written and read with node).
- Scripts `cd` to the repo root so they work from any cwd.
- justfile not touched (owned by C1).

## Knowledge Stewardship
- Queried: context_briefing + context_search (patterns; nan-025 decisions). Used ADR-005 #5986 and gate contract #6015.
- Stored: nothing new. This is a direct implementation of ADR-005 with no new gotchas.
