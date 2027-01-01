# Risk Coverage Report: vnc-051

Date: 2027-01-01. Tested commit: `a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84` (includes D-138). Every run below is on this commit.

Earlier full runs: `93e3f285`, `11cf017d`, `14887a6f`, `788ab854`; `a2db8e6c` without the full `ci-pr`. Runs on `9da3a723` and `a86b2d61` were stopped because the code changed; nothing from them is used.

Test names were mapped to risks from the test plans and the test sources; not every assertion was read again. All named tests ran and passed on the tested commit.

## Coverage Summary

"cli", "index", "dry", "refusals", "root" = `crates/unimatrix-server/tests/snapshot_slug_*.rs` (built binary). "image" = `just docker-smoke`.

| Risk | Description | Test(s) | Result | Coverage |
|---|---|---|---|---|
| R-01 | Undetected link or mount | refusals `test_dry_run_and_real_run_refuse_alike` (shared case table), `test_link_loop_does_not_hide_a_dangerous_link`, `test_accepted_trees`; `test_guard_runs_after_creation_and_before_rename`, `test_links_to_the_exact_target`, `test_check_refuses_*`; image AC-10 (d) | PASS | Full (D-035 gaps accepted) |
| R-02 | Image-only behaviour | image; negative control (D-086) | PASS | Full, with R-02.3 as accepted in D-128 |
| R-03 | Operator not told about the index | index `test_index_outcomes_in_both_modes`, `test_round_trip_to_eval_run`; `test_check_agrees_with_load`, `test_searchable_equals_what_search_finds`, `test_index_of_another_project_is_kept_without_a_claim`; lifecycle `test_snapshot_slug_round_trip_eval_run`, `test_snapshot_slug_eval_run_after_index_warning` | PASS | Full |
| R-04 | Store changed without a link | dry `test_stores_are_unchanged`; `test_read_only_never_falls_back`, `test_old_schema_is_not_migrated`; image AC-21 | PASS | Full |
| R-05 | Switch to the server's user | root (5 tests, incl. `test_root_without_known_owner_does_not_switch`); image AC-21, 38, 43, 44 | PASS | Full |
| R-06 | Cleanup too much or too little | `test_failure_at_each_stage`, `test_undo_*` (6), `test_failed_cleanup_names_what_is_left`, `test_sidecars_created_later_are_removed_and_older_ones_survive`, `test_failed_database_copy_is_cleaned_up`; older `-shm` during a failed write (D-126): `test_out_disk_that_fills_up`, cli `test_out_retry_after_failure` | PASS | Full, except the exception accepted in D-117 |
| R-07 | Readable files, SQLite writes elsewhere | `test_vacuum_into_keeps_private_file`, `test_files_are_private_under_umask_0`, cli `test_files_are_private_while_they_are_written`, `test_out_names_are_literal`, `test_out_link_to_missing_database_of_another_project` | PASS | Full |
| R-08 | Dry run and real run disagree | refusals table in both forms, dry (6 tests), root `test_refused_caller_skips_permission_checks`, refusals `test_read_only_filesystem` | PASS | Full |
| R-09 | Incomplete or replaced snapshot | cli `test_sigkill_leaves_only_partial`, `test_sync_order_in_trace` (strace), `test_two_runs_give_two_snapshots`; `test_final_name_taken`, `test_rename_replaces_nothing`, `test_sync_failure_before_and_after_rename` | PASS | Full |
| R-10 | Index retry | `test_compaction_*`, `test_two_compactions*`, `test_source_that_always_changes_ends_at_the_limit`, `test_copy_between_two_renames_waits_for_the_rest`, `test_previous_copy_is_removed_metadata_first`, `test_unverified_index_that_changes_during_the_copy_is_copied_again`, `test_shipped_retry_limits` | PASS | Full |
| R-11 | Read and write errors confused | `test_copy_stream_tells_read_from_write_errors`, `test_failed_write_is_an_error_and_is_undone`, `test_unreadable_vector_directory_is_damage` | PASS | Full |
| R-12 | Full volume | refusals `test_too_little_space`, `test_needed_space_unknown` (D-114), `test_out_too_little_space` (`--out`, real tmpfs, retry after enlarging it); `out_space_tests.rs`: `test_out_free_space_limit`, `test_out_space_unknown`, `test_out_needed_space_unknown` (D-114), `test_out_space_refusal_says_what_was_written`, `test_out_that_exists_is_reported_before_the_space`, `test_out_disk_that_fills_up`; cli `test_out_with_unsearchable_vector` (D-113); `test_bytes_needed`, `test_free_space_limit`, `test_disk_that_fills_up`, `test_retry_with_room_for_one_copy` | PASS | Full |
| R-13 | Needless refusal, misleading text | refusals `test_accepted_trees`, `test_printed_repairs_work`; `test_printed_commands_survive_hostile_names`, `test_no_command_*`; D-116: `test_no_repair_if_home_is_not_its_resolved_path`, refusals `test_no_command_if_a_link_is_above_home` and the two table cases "HOME is a link"; D-122: refusals `test_hostile_target_of_dangling_vector`, `test_missing_link_target_escapes_hostile_names`; D-123: `test_caller_refusals_name_the_users`; FR-40 (D-131 to D-138): index `test_hostile_names_in_sqlite_errors`, `test_quote_hides_nothing_and_stays_correct`, `test_escape_changes_only_deceptive_characters`, `test_escape_shows_invalid_utf8_as_octal`; D-076: table case "a neighbour's link has a target name that is too long"; image AC-45, 46 | PASS | Full, with D-134 accepted |
| R-14 | Local mode changes | cli `test_out_has_no_slug_mode_checks`, `test_out_as_root_does_not_switch_users`, `test_out_retry_after_failure`; `snapshot_tests.rs` | PASS | Full |
| R-15 | Shared code changes behaviour | cli `test_export_and_import_exit_codes_are_unchanged`; `test_find_slug_store_*`, `test_resolve_slug_store_*`, `test_ensure_data_directory_by_state_of_vector`, `test_check_agrees_with_load`; `lifecycle`, `edge_cases`, `volume` | PASS | Full |
| R-16 | Wrong project or place | cli `test_slug_snapshot_holds_named_store`, `test_home_variants`; refusals `test_project_dir_selects_nothing`, `test_unknown_slug_text`; image AC-30 | PASS | Full, except the gap accepted in D-111 (Gaps 2) |
| R-17 | Inconsistent copy | `test_copy_during_writes`, `test_snapshot_during_writes_and_compaction`, `test_copy_reads_the_wal` | PASS | Full |
| R-18 | Parallel runs | cli `test_parallel_runs`; `test_same_millisecond`, `test_parent_removed_by_parallel_run` | PASS | Full |
| R-19 | Lost messages | cli `test_closed_stdout_and_stderr`; `test_stdout_that_cannot_be_written`, `test_closed_stderr_does_not_matter` | PASS | Full |
| R-20 | Docs | Review below; image AC-23 runs the documented blocks | PASS | Full |
| R-21 | Shared test state | `/tmp/archive` absent before and after `just ci-pr` and the suites | PASS | Full |

Entry points: B-01, 02, 05, 11 image; B-03 to 08, 10 to 12 cli, dry and refusals; B-09 lifecycle and index.

## Test Results

### Unit and CLI tests (`just rust-test`)
- 7719 run, 7719 passed, 0 failed, 34 skipped. The doctest step ran 0 tests: the workspace has none. ("doctests 3 passed" in earlier versions of this report was wrong; those were three nextest tests, already in the total.)
- `snapshot_slug_*`: 26 + 6 + 4 + 12 + 5 = 53 passed; `out_space_tests.rs`: 6 passed
- `quarantined=3`: `scripts/ci/quarantine.json` (this branch changes only one reason text, D-118) excludes three tests from this gate. One is `test_ac14_correlated_sweep_non_vacuous` (D-106). See "D-106"

### Integration tests (infra-001)

| Run | Collected | Passed | Failed | xfailed | xpassed |
|---|---|---|---|---|---|
| `just infra-smoke` | 57 | 57 | 0 | 0 | 0 |
| `just infra-suite "lifecycle edge_cases volume"` | 164 | 156 | 0 | 7 | 1 |

- New in `suites/test_lifecycle.py`: `test_snapshot_slug_round_trip_eval_run` (smoke, so also in T1), `test_snapshot_slug_eval_run_after_index_warning`. No existing test was changed, deleted or marked.
- All xfail markers are older than this branch. The xpass is `test_inferred_edge_count_unchanged_by_cosine_supports`; its marker says "no embedding model in CI" and names no issue.

### `just ci-pr`: exit 0, with `codex` off `PATH` (D-119)

All gate rows are PASS, except WARN for `size-ratchet` (11), `deny-advisories` (21) and `deny-licenses` (6). `negative-proof` PASS.

With `codex` on `PATH`, `node-package` fails in this container on one test: `test_wire_codex_not_detected_yields_skipped_leg` uses the real `PATH` and finds the installed `codex`. The `ci-pr` runs on `93e3f285` and `11cf017d`, without the shim, ended with exit 1 for this reason only. The branch changes nothing under `packages/`, and the test passes in T1. Issue: #1158.

How `codex` was removed, for the `ci-pr` command only:

- `codex` is in the same directory as `node`: `N=/usr/local/share/nvm/versions/node/v24.24.0`, `$N/bin`.
- A temporary directory `<shim>/bin` outside the repository got one symlink, to the resolved target, for every entry of `$N/bin` except `codex`: `corepack node npm npx pn pnpm pnpx pnx unimatrix yarn yarnpkg`. `<shim>/lib` links to `$N/lib`.
- In `PATH`, `$N/bin` was replaced by `<shim>/bin`, then `PATH=<new> just ci-pr </dev/null`.
- Check before the run: `which -a codex` printed nothing, and `node` came from the shim.
- Result: `test_wire_codex_not_detected_yields_skipped_leg` passed; `node-package` had 0 failures. Nothing installed was changed.

`ci-pr` and the suites ran with stdin from `/dev/null` (D-118).

pytest was not installed in the container. `just py-deps` was run in a virtual environment outside the repository, and the gates used it through `PATH`.

`build-release`: `sha=a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84 dirty=false`.

`check-workspace-link-smoke.sh`: PASS, exit 0.

### T1 (`just t1-evidence`, exit 0)

```
CI machinery changed (6 files): .github/actions/t1-provision/action.yml, .github/workflows/release.yml, justfile, scripts/ci/quarantine.json, scripts/ci/rust-test.sh, scripts/ci/test/quarantine.test.js
run 53182607471 attempt 1 event push
macOS (not part of T1): FAIL missing run=53182607395 attempt=1 sha=a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84 cancelled before provisioning (unassigned or superseded)
T1-GATE t1-evidence PASS run=53182607471 attempt=1 sha=a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84 ci_machinery=changed
```

macOS (not part of T1): the `FAIL missing` line above is about run 53182607395, which was cancelled before provisioning, so no test ran there. The later run 53189422038 on `e9a9587a` passed (`T1-GATE t1-macos-status PASS run=53189422038 attempt=1 sha=e9a9587a4dbe73e57c080bc7277ffe1c0449ab1f`, checked at Gate 3c). `e9a9587a` differs from `a1c8f0b4` only in files under `product/features/vnc-051/`, so this is a macOS pass for the tested code, D-138 included. `test_sync_order_in_trace` (AC-41) and `test_root_without_known_owner_does_not_switch` (AC-49) passed in the local `junit.xml`. The `strace` change in `release.yml` (D-099) has not run; it runs only at a tag.

### `just docker-smoke`

Exit 0, 19:32 to 19:40 UTC (negative control included), in a separate worktree with a clean `git status`, before and after the run. `DOCKER_CONFIG` pointed to an empty `config.json`.

```
[783-smoke] snapshot gate at commit a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84
[783-smoke] AC-10 (d): store in place of the archive, form: volume-subpath
[783-smoke] snapshot --slug works in the shipped image. PASS snapshot gate
[783-smoke] ALL GATES PASSED — clean image boots HTTP-on and routes the registered slug over HTTPS.
T1-GATE docker-smoke PASS
```

The gate logged AC-01, 10 (d), 15, 21, 23, 30, 32, 38, 43, 44, 45 and 46. No container or `uni-*` volume was left. Gate 8 (nan-021) was skipped, as in every standalone run. Image architecture: x86_64 only.

### Negative control of the smoke (D-086)

- Command: `bash product/test/infra-001/scripts/release-gate-snapshot-slug-logic-test.sh`
- Commit: `a1c8f0b4d7615d50f949a7b0d4c9eadfa7876a84`
- Output: `release-gate-snapshot-slug-logic-test: 38 passed, 0 failed`, exit 0. Each broken case ended non-zero, for example:

```
  ok   (rc=0, expected 0) refused_green
  ok   (rc=1, expected not 0) refused_exit_0
  ok   (rc=1, expected not 0) refused_changed_listing
  ok   (rc=1, expected not 0) private_mode
  ok   (rc=1, expected not 0) repair_missing
  ok   (rc=1, expected not 0) teardown_fail
```

It breaks the shared check functions, not each case of `snapshot-slug-cases-lib.sh`.

## D-106: pre-existing, disposition D-118

- Both faults were reproduced on `main` at `ac711b71` and are not fixed in this PR. Evidence: `agents/vnc-051-agent-10-investigator-report.md`.
- `test_ac14_correlated_sweep_non_vacuous` is quarantined (#833, reason corrected), so it did not run in `just rust-test`, locally or in T1. These green gates are no evidence about it.
- `bridge::tests`: all 9 passed, each in about 0.02 s, with stdin from `/dev/null`. The hang needs an open idle stdin (#1126), so this run does not test for it.
- No bridge test failed in a gate run on this commit; the sweep test did not run. Outside the gates, `cargo test` of the server's lib tests on the merge base with `main` failed on the sweep test in 9 of 14 runs (stdin from `/dev/null`); `agents/vnc-051-agent-16-security-fix-2-report.md` has 4 of 14 for the same code. The delivery leader reports another failure with plain `cargo test` on the D-138 change; not seen by this agent.

## Gaps

1. **R-16.3.** An unset or empty `HOME` is tested only as a dry run with an unknown slug, because a real run would use the tester's own home directory. Accepted in D-111.
2. **AC-51, "failed to open" messages.** Both escape the SQLite error, but no test uses a hostile name there, because SQLite reports names from the schema only at the first statement. Accepted in D-134.

Security findings 5 to 9 (reviews r1 to r4 in `agents/`):

| Finding | State |
|---|---|
| 5. SQLite error texts unescaped | Fixed (D-131), tested in both modes |
| 6. Invisible and reordering characters in `quote` | Fixed (D-132, D-133); runs of spaces accepted |
| 7. Crash of `escape` on SQLite errors that are not UTF-8 | Fixed in `a86b2d61` (D-135). Names ending in `\xC3` and `\xF0` and one with a surrogate, in all three hostile schemas and both modes: `test_hostile_names_in_sqlite_errors`; `test_escape_shows_invalid_utf8_as_octal` |
| 8. More invisible characters | Fixed for all format characters, variation selectors and Hangul fillers (D-136), and for U+034F, U+17B4 to U+17B5, U+180B to U+180D and U+180F (D-138, closes the former Gap 3). Every range: `test_quote_hides_nothing_and_stays_correct`; one character of each added range in an SQLite error: `test_hostile_names_in_sqlite_errors` |
| 9. sqlx-sqlite 0.8.6 panics on such errors in `export`, `import`, `eval scenarios --db` and `serve` | Pre-existing, reproduced on 0.13.2, not fixed in this PR (D-137, #1248). Not tested here |

Closed or accepted since the last report:

- R-12.4, "cannot determine the space needed": closed by D-114, tested in both modes. The former R-12.6 was closed by D-110.
- R-06.3, an older `<out>-shm` during a failed write: closed by D-126, tested on a small tmpfs (index copy and `VACUUM INTO`) and with a file size limit.
- AC-26: PR #1247 is open and has the required closing words.
- AC-47 was narrowed to a pipe with no reader (D-127), which is what the test does.
- AC-19: SQLite deletes an existing `<out>-journal` or `<out>-wal`. Accepted in D-117, which adds the exception to AC-19.
- R-02.3: the negative control breaks the shared check functions, not each new smoke case. Accepted as coverage in D-128.
- Security finding 4: index metadata is read without a size limit, and no test covers a very large file. Accepted in D-125.

Also open, not a test gap: `--dry-run` on the real cloud volume before the first ass-115 snapshot (delivery note 3).

## Observed outside the feature

Searches made less than about one flush interval before a graceful stop are missing from `query_log`: with an immediate stop 0 of 4 rows were written, after 2 s 4 of 4. The server logs "skipping compact: outstanding Store references". The branch changes no code there. The round-trip test waits for the rows. No issue filed.

## Acceptance Criteria Verification

| AC | Status | Evidence |
|---|---|---|
| AC-01 | PASS | image |
| AC-02 | PASS | `test_copy_during_writes`, `test_snapshot_during_writes_and_compaction` |
| AC-03 | PASS | cli `test_slug_snapshot_holds_named_store` |
| AC-04, 05 | PASS | refusals `test_unknown_slug_text` and table; `test_find_slug_store_*`, `test_resolve_slug_store_rejects_*` |
| AC-06, 34 | PASS | cli `test_usage_errors_create_nothing`; `test_snapshot_args_exactly_one_mode` |
| AC-07, 08 | PASS | cli `test_two_runs_give_two_snapshots`, `test_name_is_utc`; `test_name_format_and_order` |
| AC-09, 47 | PASS | cli `test_closed_stdout_and_stderr` and `finished` helper; `test_sync_failure_before_and_after_rename` |
| AC-10 | PASS | refusals table; `test_guard_runs_after_creation_and_before_rename`; (d) image |
| AC-11, 28 | PASS | dry `test_stores_are_unchanged`; `test_read_only_never_falls_back` |
| AC-12, 13, 14, 27 | PASS | index `test_index_outcomes_in_both_modes`; `index_copy_tests.rs`; lifecycle |
| AC-15 | PASS | cli `test_files_are_private_while_they_are_written`, `test_out_success_is_private`; `test_files_are_private_under_umask_0`; image |
| AC-16 | PASS | cli `test_out_refuses_anything_that_exists`; review: files are created only through `create_exclusive` (`create_new`) |
| AC-17, 18 | PASS | cli `test_out_link_to_missing_database_of_another_project`, `test_out_bare_name` |
| AC-19 | PASS | `test_failure_at_each_stage`, `test_failed_database_copy_is_cleaned_up`, `test_disk_that_fills_up`, `test_out_disk_that_fills_up`; `test_out_retry_after_failure`; with the SQLite exception of D-117 |
| AC-20, 40 | PASS | cli `test_dangling_vector_of_the_local_project`; `test_ensure_data_directory_by_state_of_vector` |
| AC-21, 38 | PASS | image |
| AC-22 | PASS | `snapshot_tests.rs`; review: the removed assertions belong to the tests that ARCHITECTURE.md lists; D-110 changed only calls of `bytes_needed` in existing tests |
| AC-23 | PASS | Review of `docs/client-setup.md`, all items present, no `docker cp` in the section; image |
| AC-24 | PASS | Review of `README.md`; cli `test_snapshot_help_describes_slug_mode`, `test_slug_help_names_home_as_the_base` |
| AC-25 | PASS | No hit for `/tmp/eval` or `/var/tmp/rqa` in `docs/`, `README.md`, `product/test/ass-098/README.md`; all four files say to delete the snapshot directory |
| AC-26 | PASS | `CHANGELOG.md` complete; the body of PR #1247 has "Closes #1245", "Closes #1194", "Closes #1204", "Refs #1190" |
| AC-29 | PASS | cli `test_sigkill_leaves_only_partial`; `test_final_name_taken` |
| AC-30 | PASS | refusals `test_project_dir_selects_nothing`; image |
| AC-31, 32, 33, 35 | PASS | dry; refusals table; AC-32 also image |
| AC-36 | PASS | lifecycle `test_snapshot_slug_round_trip_eval_run`; index `test_round_trip_to_eval_run` |
| AC-37 | PASS | cli `test_parallel_runs` |
| AC-39 | PASS | cli `test_snapshot_help_describes_slug_mode`; refusals `test_unknown_slug_text` |
| AC-41 | PASS | cli `test_sync_order_in_trace` |
| AC-42 | PASS | `--slug`: refusals `test_too_little_space`; `test_free_space_limit`. `--out`: refusals `test_out_too_little_space`; `test_out_free_space_limit`, `test_out_space_unknown`. Space needed unknown: refusals `test_needed_space_unknown`, `test_out_needed_space_unknown`. Retry: `test_retry_with_room_for_one_copy`, `test_previous_copy_is_removed_metadata_first` |
| AC-43, 44 | PASS | image; `test_foreign_owners_get_a_chown_that_works`, `test_no_repair_if_home_is_not_its_resolved_path` |
| AC-45, 46 | PASS | refusals table, `test_printed_repairs_work`, `test_no_command_if_a_link_is_above_home`; image |
| AC-48 | PASS | cli `test_export_and_import_exit_codes_are_unchanged` |
| AC-49 | PASS | root `test_root_without_known_owner_does_not_switch` |
| AC-50 | PASS | refusals "HOME 0555 without archive" and its accepted twin |
| AC-51 | PASS | refusals `test_hostile_target_of_dangling_vector`; index `test_hostile_names_in_sqlite_errors`; `test_missing_link_target_escapes_hostile_names`, `test_quote_hides_nothing_and_stays_correct`, `test_printed_commands_survive_hostile_names`; review: the three places in `database.rs` and the one in `index_copy.rs` escape the SQLite error. Gap 2 accepted |
