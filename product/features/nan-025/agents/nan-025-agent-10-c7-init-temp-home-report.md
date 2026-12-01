# nan-025-agent-10-c7-init-temp-home report

## Files
- scripts/ci/init-temp-home.js (new, ~100 lines)
- scripts/ci/init-temp-home-verify.sh (new, ~115 lines)
Not committed (per spawn prompt). justfile untouched; cloud-cycle-lib.sh byte-identical to main (sourced, not copied).

## Tests (LOCAL, release binary rebuilt via `just build-release` at d03d3a21)
- IH-1 `just init-temp-home`: PASS — legs L and C logged, check ids read-back, install-layout, cred-mode, installed-version, home-isolation.
- IH-2 real ~/.unimatrix present: "present, unchanged". IH-3 (HOME pointed at empty tmp): "absent before, absent after".
- IH-4 TMPDIR symlink: PASS (realpath of setup dir).
- IH-5 UNIMATRIX_BINARY unset: exit 2 (`init-temp-home-setup ERROR env`).
- IH-6 no t1-init.* left after success/failure (EXIT trap).
- IH-7 extra <16hex>/remote.json: `FAIL read-back ... ambiguous`. IH-8: `FAIL install-layout`. IH-9: `FAIL cred-mode`. IH-10: `FAIL installed-version`.
- IH-11 sourcing under set -u: no abort (set +u around source; log/fail defined first).

## Deviations / issues
1. home-isolation: pseudocode snapshots the whole real ~/.unimatrix listing + mtime. In this devcontainer the live server and concurrent agents mutate it continuously (false FAIL observed). Implemented: snapshot install.json/bin/pkg (what init writes at top level) + assert neither test project hash dir (projC, projL) appears in the real home. expect.json gains `hashL`.
2. Temp base is `${TMPDIR:-/tmp}`, not RUNNER_TEMP first: initBundle's assertTmpHome requires HOME under os.tmpdir(); RUNNER_TEMP would ERROR.
3. Leg L uses `--project-dir` (supported by bin/unimatrix.js). Installed binary resolved via packageRoot/lib/resolve-runtime PLATFORMS + require.resolve (copyBinaryPackage layout).
4. `just init-temp-home` depends on binary-verify; a stale build-info.json fails it (ERROR sha), expected behavior.

## Knowledge Stewardship
- Queried: context_briefing — Unimatrix unavailable: "pool timed out while waiting for an open connection"; context_get #5990 (ADR-009) succeeded.
- Stored: nothing — Unimatrix write path unavailable (pool timeout). Candidate pattern: "real-home isolation checks must not snapshot all of ~/.unimatrix — a live server mutates <hash>/ dirs; check install.json/bin/pkg + test hash names".
