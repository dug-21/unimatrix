## Gate Bugfix report: bugfix-1112 (#1112, #1117, #1154) - PASS

HEAD `a5ab4be944f11c0329bd78b77f017e4dc556f8b8`. Validated from `git diff main...HEAD`, the issue comments, `DECISIONS.md` D-001 to D-015, and the tester's results (comment 8112502875).

### CI evidence
- `just t1-evidence` (exit 0): `T1-GATE t1-evidence PASS run=52060689075 attempt=1 sha=a5ab4be944f11c0329bd78b77f017e4dc556f8b8 ci_machinery=unchanged`
- CI machinery: `ci_machinery=unchanged`
- `just t1-macos-status`: `T1-GATE t1-macos-status PASS run=52060689054 attempt=1 sha=a5ab4be944f11c0329bd78b77f017e4dc556f8b8` (not part of T1)
- `just ci-pr` was not re-run here. The tester ran it at `5f89e03d`; `5f89e03d..HEAD` changes only files under `product/features/`.

### Checks

| Check | Status | Evidence |
|---|---|---|
| Root cause | PASS | F4: new non-creating `resolve_paths`; both credential commands check before creating. F5: fallible write and flush, so the revoke hint is printed. #1117: exclusive lock on `{data_dir}`, `tokens.lock` never touched (D-008). #1154: `ensure_data_directory` reports each correction on stderr and the launcher copies it to the daemon log; `health` still corrects (D-004) |
| Minimality | PASS | Changes map to the three issues and D-005, D-010, D-011, D-014, D-015. The `store_dirs` edit only shares the warning text |
| Tests catch the bugs | PASS | Built-binary tests for wrong `--project-dir`, closed stdout/stderr, leftover `tokens.lock` (directory, FIFO, dangling link, 0000) and boot warnings (foreground, stdio, daemon, bridge, health); lock timeout and symlink unit tests; two `test_1154_*` init tests |
| `config.toml` owner and mode (D-003) | PASS | `credential_commands_leave_hand_edited_configs_alone`, `the_lock_does_not_block_editing_config_toml`; the `-u 0` case is covered by the dev's container smoke, not by a test on the runner |
| Stubs / unsafe / unwrap | PASS | No added `todo!`, `unimplemented!`, TODO, FIXME, `unsafe` or non-test `.unwrap()` |
| File size | PASS | No touched `.rs` file is over its limit (largest production `project.rs` 469/500; largest test `client_bundle_issue_e2e.rs` 521/1000) |
| Fixtures and xfail | PASS | No JSON or fixture file in the diff; no xfail added; `product/test` untouched |
| ADRs and indexes | PASS | #6322, #6323, #6320, #6321 match the code; ADR-INDEX rows in 1088, 1112 and 1121 match. #6320 and #6321 text still cites #6220, which resolves to #6323 |
| Docs | PASS | The `tokens.json lock open failed` text matches the v0.12.1 source; no link to the old anchor remains |
| Follow-ups | PASS | #1162 to #1169 exist |
| Knowledge stewardship | PASS | Investigator, design reviewer (architect), JS dev and Rust dev comments each have `Queried` and `Stored`/`Declined` with a reason |

### Local-run observation (for the human; not a gate failure)
The single local `just ci-pr` exited 2:
- `rust-test`: `test_large_report_performance` failed on a timing limit (7ms, expected <5ms), in a file the branch does not touch. It passed on re-run and in T1.
- `infra-smoke` and `negative-proof` errored because pytest was missing on the host. Both passed on re-run.

The dev comments also report `test_select_4mib_under_50ms` failing and two `loss_rate_*` tests timing out in a run at host load about 67; they passed in a separate run.

### Non-blocking note
`client-bundle`'s new check uses `data_dir.is_dir()`, which is also false when the caller may not search `~/.unimatrix`. A user in that position is told "no data directory" instead of the access error that `rotate-host-token` now reports. It still fails closed.

### Knowledge Stewardship
- Queried: context_briefing; #6322, #6323, #6320, #6321
- Stored: nothing novel to store -- no gate failure and no recurring pattern


## Delta note: a5ab4be9..59e30ed7 - PASS

HEAD `59e30ed7a523084d6e19dab7768f6cb0ede81ae0`. Commits `24f2e4ee` (security reviewer report) and `59e30ed7` (fix, D-017). This note supersedes the earlier "Non-blocking note": that item is security finding 2, now fixed.

### CI evidence
- `just t1-evidence` (exit 0): `T1-GATE t1-evidence PASS run=52114255425 attempt=1 sha=59e30ed7a523084d6e19dab7768f6cb0ede81ae0 ci_machinery=unchanged`
- CI machinery: `CI machinery unchanged`
- `just t1-macos-status`: `T1-GATE t1-macos-status PASS run=52114255351 attempt=1 sha=59e30ed7a523084d6e19dab7768f6cb0ede81ae0` (not part of T1)
- Developer run (not repeated here): targeted tests 72 passed, 0 failed, 1 ignored; `rust-fmt`, `rust-clippy`, size-ratchet pass; full suite not run locally, covered by T1.

### Checks

| Check | Status | Evidence |
|---|---|---|
| D-017 finding 1 | PASS | Both documented `chown` commands (`docs/client-setup.md:256,263`) use `-h`. Security re-review reproduced the fix in a container as root |
| D-017 finding 2 | PASS | `require_directory`: a stat error other than NotFound reports "cannot access the data directory at <path>: <cause>; nothing was changed". NotFound and non-directory keep the old message. Success condition unchanged; still refuses before any write |
| D-017 finding 3 | PASS | Deferred to #1166 per D-017; comment recorded there per the security re-review |
| Minimality | PASS | Code, test and docs changes map to findings 1 and 2; the rest is reports and the D-017 row |
| Tests | PASS | Unit test on constructed errors and a built-binary symlink-loop test (mint, `--list`, `--revoke`); neither depends on permission bits |
| Stubs / unsafe / unwrap / xfail | PASS | None added in non-test code |
| File size | PASS | `client_bundle/mod.rs` 424/500, `tests.rs` 273, `client_bundle_issue_e2e.rs` 545/1000 |
| Knowledge stewardship | PASS | Developer comment 8121214964 has `Queried` and "nothing novel" with a reason; security re-review has its block |

### Open, non-blocking
- `chown -h` protects only the last path component (low, not introduced here). The security re-review recommends noting it on #1165.
- `product/features/1112/agents/1112-security-reviewer-2-report.md` and this note are uncommitted. A commit touching only `product/features/` moves HEAD; confirm T1 evidence on the final HEAD before merge.

### Knowledge Stewardship
- Queried: context_briefing
- Stored: nothing novel to store -- no gate failure and no recurring pattern
