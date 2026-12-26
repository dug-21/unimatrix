# Agent Report: 1121-agent-2-verify (bugfix-1121, Test Execution)

Commit verified: `adb9c13c` (fix `625ba399` plus the test commit below).

**Result: all gates pass and no failure is caused by the fix. One finding needs a decision before #1113 is closed.**

## Finding: store directories are still exposed under umask 0000
Reproduced with the release binary in a throwaway HOME.
- `project register` under umask 0000 creates `~/.unimatrix`, `{slug}/`, `{slug}/vector/` and the data dir's `vector/` as 0777. The hash data dir itself is 0700. Any local user can replace the files in a 0777 directory, including the 0600 `config.toml` and the database.
- When it runs as root (`docker exec -u 0`), `{slug}/`, `vector/` and `unimatrix.db` also stay owned by root (DB 0644). `config.toml` is handed to the server's user correctly. A non-root server probably cannot write to that store; I did not test this.
- D-H11 covers `config.toml` and the model cache only. The fix commit title says "keep state private under umask 0000", which is wider than what the code does.

## Tests added: `test: cover purge under umask 0000 and the load-time model cache warning (#1121)` (`adb9c13c`, pushed)
- New `test_server_warns_when_it_loads_a_writable_model_cache`: a booted daemon logs the WARN with the path and remedy, still loads the model, and leaves the mode alone. A private cache is the control.
- `test_delete_restart_purge_on_a_running_server_under_umask_0000` now purges under umask 0000 and checks that `config.toml` and `tokens.json` are 0600.

| Coverage asked for | Test |
|---|---|
| register, delete under umask 0000 | `register_and_delete_under_umask_0000_write_private_configs`, infra test above |
| model download under umask 0000 (D-H11) | `model_download_under_umask_0000_leaves_no_writable_cache` |
| load-time WARN (D-H12) | `test_cached_writable_models_warn_and_are_still_used`, new infra test |

## Results
| Run | Result |
|---|---|
| `cargo test -p unimatrix-server projects` | 137 + 7 passed |
| `cargo test -p unimatrix-server --test client_bundle_issue_e2e` | 10 passed |
| `cargo test -p unimatrix-embed cache` / `download` | 17 / 6 passed |
| embed `cache_perms` tests as root (owner hand-over is skipped otherwise) | 5 passed |
| `test_purge_safety.py` | 5 passed |
| Workspace link smoke (#878) | pass |
| `just size-ratchet-gate` | PASS |
| `just infra-suite "purge_safety headless_access protocol tools security lifecycle edge_cases"` | 440 collected: 431 passed, 8 xfailed, 1 xpassed, 0 failed |

Not run: suites `volume`, `confidence`, `contradiction`, `adaptation` in full (code not touched), and a real container.

### `just ci-pr`: exit 0
| Gate | Result |
|---|---|
| tools-check, t1-scope, toolchain, toolchain-guard | PASS |
| rust-fmt, rust-clippy, build-release | PASS |
| rust-test | PASS (7355 passed, 34 skipped; 3 quarantined tests) |
| infra-smoke | PASS (47/47) |
| init-temp-home, node-wiring-local, parity-layer2, contract | PASS |
| node-hook-client, node-package, node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e | PASS |
| inference-sites, deny-bans, ci-selftest, one-method-guard, negative-proof | PASS |
| size-ratchet | WARN, 6 findings |
| deny-advisories / deny-licenses | WARN, 27 / 6 findings |

The size-ratchet growth warning on `main.rs` is not from this branch: 2420 lines on main and here.

### T1
- `T1-GATE t1-evidence PASS run=51895442617 attempt=1 sha=adb9c13c3f272b75d026e00b37021199eb470d76 ci_machinery=unchanged`
- `CI machinery unchanged`
- `T1-GATE t1-macos-status PASS run=51895442626 attempt=1 sha=adb9c13c3f272b75d026e00b37021199eb470d76`
- T1 runs on push, so no PR was needed. It took 14.9 min against a 15 min limit. Any new commit needs new evidence.

## Triage
- **`test_ac14_correlated_sweep_non_vacuous`** (#1038, #833): no sign that this branch affects it. The branch changes no eval, vector, search or store-crate code compared with main. The fix agent's 3/12 and 5/12 are too few runs to show a difference. It passed 12 of 12 run alone here, which fits a flake that needs parallel load. It is already in `scripts/ci/quarantine.json`, so it does not gate T1.
- **XPASS** `test_inferred_edge_count_unchanged_by_cosine_supports`: existing marker in a file this branch does not touch. Not changed.
- GH issues filed: none.

Unimatrix entries consulted: #6226, #6219, #6218, #6220, #6224 (full).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_get -- the five ADRs of this fix
- Stored: nothing novel to store -- the umask lesson (check every created path, directories included) was already stored by 1121-agent-1-fix
