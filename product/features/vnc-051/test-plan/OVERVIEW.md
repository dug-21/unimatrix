# vnc-051 Test Plan Overview

Sources: RISK-TEST-STRATEGY.md (R-01 to R-21, B-01 to B-12), ACCEPTANCE-MAP.md (AC-01 to AC-51), DECISIONS.md up to D-137, ADRs #6521, #6555, #6543, #6526, #6556, #6536, #6529. "R-05.9" means scenario 9 of R-05. Test names are proposals; the assertions bind.

## Strategy

| Layer | Where | Used for |
|---|---|---|
| Unit | `state_dirs.rs`, `slug_store.rs`, `state_owner_tests.rs`, `unimatrix-vector` tests, `snapshot/*_tests.rs` | Pure rules, resolver, owner check, index check |
| Test (in-process) | `snapshot_tests.rs`, `snapshot/{slug,guards,index_copy}_tests.rs` through `Env` | Failure at each `Stage`, free space, failing sync, retry timing |
| CLI | **New (accepted, D-085)** `crates/unimatrix-server/tests/snapshot_slug_cli.rs` (happy path, naming, parallel, output, local mode, trace) and `tests/snapshot_slug_refusals.rs` (shared refusal table, dry run, root) | Built binary in a child process with its own `HOME`. `CARGO_BIN_EXE_unimatrix` exists only for `tests/`, so these cannot be in the in-crate files |
| MCP harness | `product/test/infra-001/suites/test_lifecycle.py` | Round trip with a real server, real embeddings and `eval run` |
| Image | `snapshot-slug-lib.sh` through `just docker-smoke` | Every criterion with level Image |
| Review | PR, docs | AC-16, AC-22, AC-23 to AC-26 |

Rules for every plan file:

1. A B-row is proven only by its real entry point. A seam test supports it and does not replace it.
2. Every refusal test asserts the specific reason, not only the exit code, and has a success twin on the same fixture without the defect. Otherwise another guard can refuse first and the test is empty.
3. Every refusal and dry-run test compares the whole `HOME` tree before and after: name, type, mode, owner, link target, content (`tree()` helper).
4. Store bases are nested: `<tmp>/.unimatrix`. `HOME`, umask and user change only in child processes.
5. Permission tests have no meaning as root (#5726, #5723). CLI permission tests assert `geteuid() != 0` and fail otherwise. T1 and the dev container run as a normal user.
6. Temporary directories with reduced modes are restored by a guard, so that `TempDir` can remove them.

## Shared fixtures (extend, do not duplicate)

- `Project` in `snapshot_tests.rs`, made `pub(super)`: a store with a database and a saved index of 4 seeded vectors. Add a constructor for a slug store.
- CLI: follow `bin_fixture`/`run_verify_binary` (`tests/verify_integration.rs`) and `seed_slug_store` (`tests/export_integration.rs`). `Home { root, base, archive }` with `seed(slug, marker)`, `run(args) -> (code, stdout, stderr)`, `tree()`. Both CLI files need it, so it goes in `tests/snapshot_common/mod.rs`, like `tests/pipeline_common`.
- Refusal table `CASES: &[Case { name, setup, needle }]` in `snapshot_slug_refusals.rs`: one loop runs every case as a dry run, then as a real run, and compares exit status and reason (AC-33). A new guard adds one row.
- `as_root(cmd)`: runs directly with euid 0, otherwise with `sudo -n env HOME=.. LD_LIBRARY_PATH=.. <cmd>` (sudo drops the environment). If neither works it panics.
- `strace(args)`: panics if `strace` cannot start. No skip path.

## Prerequisites: strace and root (AC-41, AC-49; D-088)

`strace` is installed by `.github/actions/t1-provision/action.yml` and `.devcontainer/Dockerfile`. The AC-49 test elevates with `sudo -n`. `just rust-test` requires both `strace` and passwordless sudo.

| Check | Expected |
|---|---|
| `just rust-test` with a `PATH` without `strace`, and with a stub `sudo` that exits 1 | `T1-GATE rust-test ERROR`, exit 2, names what is missing, before any test is built |
| `just ci-selftest` | Passes, also on a machine without `strace`. `scripts/ci/test/quarantine.test.js` runs the real `rust-test.sh`, and the T1 job `ci-selftest` provisions only Node. So `runRustTest` must put `strace` and `sudo` stubs beside its `cargo` stub, or that gate turns red. Add there: missing `strace`, and failing `sudo -n`, give exit 2 ERROR |
| T1 jobs `rust-test` and `rust-test-arm64` on the PR | Pass, and the AC-41 and AC-49 tests are in `junit.xml` as passed. This is the first proof that hosted runners allow it on both architectures |
| Dev container | `strace` and `sudo -n` work today; the Dockerfile change is reviewed |

The tests themselves also fail without `strace` or root, for runs outside `just`. This is a CI machinery change: name it in the report and at merge, with the `CI machinery` line of `just t1-evidence`.

Other uses of the same root helper: small tmpfs (AC-42 in both modes, R-12.5, R-12.6) and read-only mount (R-08.10). Not `unshare -r`: it maps the caller to uid 0, which would trigger the root path of the command.

## Risk-to-Test Mapping

| Risk | Priority | Plan files | Key test |
|---|---|---|---|
| R-01 | Critical | store-protection, slug-mode, container-proof | Refusal table over all link shapes; dangerous link placed at `Reserved` and `BeforeRename`; mounted store |
| R-02 | Critical | container-proof | One recorded `just docker-smoke` with commit; negative control by hand (D-086). It breaks the shared check functions, not each case: accepted (D-128) |
| R-03 | Critical | saved-index-check, index-copy, OVERVIEW (harness) | `check` agrees with `load`; one CLI test per outcome row; round trip |
| R-04 | High | slug-mode, database-copy, container-proof | Tree comparison after success, refusal, failure; no read-write open |
| R-05 | Critical | server-user, container-proof | Root, foreign and default user in the image; AC-49 trace |
| R-06 | High | files, slug-mode, cli-dispatch | Failure in each stage, both modes |
| R-07 | High | files, database-copy, cli-dispatch | Permanent sqlx regression test; umask 0000 child; URI names |
| R-08 | Medium | slug-mode | Shared refusal table in both forms; refused caller (D-090) |
| R-09 | High | files, slug-mode | SIGKILL; strace order; rename onto an empty directory |
| R-10 | Medium | index-copy | Source replaced during the copy, with short `RetryPolicy` |
| R-11 | Medium | index-copy | Read error against write error, both modes |
| R-12 | High | slug-mode, cli-dispatch, index-copy | Exact limit and small tmpfs in both modes (R-12.6 is a refusal since D-110); space needed or free space unknown, in both modes (D-114); one copy during a retry |
| R-13 | Medium | store-protection, container-proof | Printed repair is executed, then the snapshot succeeds; no command outside the store base and `archive`, or behind one that is a link (D-089, D-098), and none if the `HOME` path contains a link (D-116); no raw control characters from a link target (D-122); conditional hint about a linked database (D-123) |
| R-14 | Medium | cli-dispatch | Caller and archive checks absent in local mode; the free-space check is present (D-110) |
| R-15 | High | dangling-link-error, saved-index-check, slug-resolution | Pure moves with unchanged tests; store state matrix for `export`/`import` |
| R-16 | Medium | slug-resolution, slug-mode | Marker rows; `--project-dir` variants; `HOME` variants |
| R-17 | High | database-copy | Overlapping writer, overlap asserted |
| R-18 | Medium | slug-mode | N parallel processes, repeated |
| R-19 | Medium | slug-mode, index-copy | Exact stdout; stdout without a reader (D-127); closed stderr |
| R-20 | Medium | docs, container-proof | Documented commands executed in the image |
| R-21 | Low | OVERVIEW | `/tmp/archive` absent before and after `just rust-test` |

D-076 has no AC. It is covered only by R-13.11 (store-protection), and the coverage report lists it under R-13.

## AC-to-Test Mapping

| AC | Level | Plan file (primary first) |
|---|---|---|
| AC-01 | Image | container-proof |
| AC-02 | Test | database-copy |
| AC-03, AC-07, AC-09, AC-29, AC-37 | CLI (AC-29 also Test) | slug-mode |
| AC-04, AC-05 | CLI | slug-mode; slug-resolution |
| AC-06, AC-34 | CLI | cli-dispatch |
| AC-08 | Test | slug-mode |
| AC-10 | CLI, Image (d) | store-protection; container-proof |
| AC-11 | CLI | slug-mode |
| AC-12, AC-13, AC-14, AC-27 | Test, CLI | index-copy; saved-index-check |
| AC-15 | CLI, Image | files; cli-dispatch; container-proof |
| AC-16, AC-17, AC-18, AC-22 | CLI, Test, Review | cli-dispatch |
| AC-19 | Test | files; slug-mode; cli-dispatch (with the SQLite exception of D-117) |
| AC-20, AC-40 | CLI, Test | dangling-link-error |
| AC-21, AC-38 | Image | container-proof |
| AC-23, AC-25, AC-26 | Review, grep, Image (AC-23) | docs; container-proof |
| AC-24 | Review, CLI | docs; cli-dispatch |
| AC-28 | Test | database-copy |
| AC-30 | CLI, Image | slug-resolution; container-proof |
| AC-31, AC-32, AC-33, AC-35 | CLI (AC-32 also Image) | slug-mode; container-proof |
| AC-36 | CLI | this file, harness plan |
| AC-39 | CLI | cli-dispatch; slug-resolution |
| AC-41, AC-47 | CLI, Test | files; slug-mode |
| AC-42 | CLI, Test | slug-mode (`--slug`), cli-dispatch (`--out`); index-copy (retry) |
| AC-43, AC-44 | Image | container-proof; server-user |
| AC-45, AC-46 | CLI, Image | store-protection; container-proof |
| AC-48 | CLI | slug-resolution |
| AC-49 | CLI as root | server-user |
| AC-50 | CLI | store-protection |
| AC-51 | CLI, Test, Review | dangling-link-error; database-copy; index-copy; store-protection |

B-rows: B-01, B-02, B-05, B-11 container-proof; B-03, B-04, B-05, B-06, B-11 slug-mode; B-07, B-08, B-12 cli-dispatch; B-09 harness plan and index-copy; B-10 dangling-link-error.

## Integration Harness Plan (infra-001)

No MCP tool, schema or server code changes. The harness checks that shared code did not change, and gives the only round trip with a real server.

| Suite | Why | Command |
|---|---|---|
| smoke | Mandatory minimum | `just infra-smoke` |
| `lifecycle` | Index save and load after a restart (`VectorIndex::load` refactor), data directory setup; holds the new tests | `just infra-suite "lifecycle"` |
| `edge_cases`, `volume` | Restart persistence and a larger index through the moved check | `just infra-suite "edge_cases volume"` |
| `protocol`, `tools`, `security`, `confidence`, `contradiction`, `adaptation` | Not needed: no change behind them | |

New tests in `suites/test_lifecycle.py`:

1. `test_snapshot_slug_round_trip_eval_run` (AC-36, B-09, R-03.1), marked `smoke` so that T1 runs it. Start a server with a temporary `HOME`, store entries and run searches through MCP, and shut down gracefully (this saves the index). Copy the hash store to `<HOME>/.unimatrix/acme` (an unregistered store is valid, D-013). Run `snapshot --slug acme`, `eval scenarios`, then `eval run` on the printed path. Assert: exit 0, results not empty, and seeded entry IDs in them; stderr has no index warning.
2. `test_snapshot_slug_eval_run_after_index_warning` (B-09), not smoke. Same store with the index removed, with entries added after the save, with the checksum lines removed, and with a truncated graph. Assert the matching warning on the stderr of `snapshot`, and the number of entries `eval run` can find: 0, the "searchable" count, all, 0.

If `lifecycle` fails for an unrelated reason, follow USAGE-PROTOCOL.md: GH issue and `xfail`, no fix in this PR.

## Stage 3c Execution Order

1. `test ! -e /tmp/archive`; `just ci-pr`; `test ! -e /tmp/archive` again. If the directory existed before, find its origin; do not delete it blindly.
2. `bash product/test/infra-002/check-workspace-link-smoke.sh`.
3. `just infra-suite` for the suites above.
4. `git status --porcelain` is empty, record `git rev-parse HEAD`, then `just docker-smoke`. The gate also logs the commit and "dirty"; it must match and not be dirty. Keep the lines `ALL GATES PASSED` and `T1-GATE docker-smoke PASS`. Any later code change repeats this step.
5. Run the negative control of container-proof.md by hand; record command, commit and output with the non-zero exit (D-086).
6. After the push, `just t1-evidence` and `just t1-macos-status`.

## Cross-Component Dependencies

- C7 before C6: index-copy tests rely on the agreement of `check` and `load`.
- C9 and C8 before C2: `plan()` needs `CannotExamine` and the stand-in owner.
- The moves in `snapshot.rs` and `persistence.rs` are separate commits in which no test file changes (R-15.2). Check with `git diff --stat <move-commit>^ <move-commit>`.
- Limits: test files 1,000 lines, `main_tests.rs` must not grow. If `snapshot_slug_refusals.rs` gets near the limit, move the root tests to their own file.

## Platform

Linux only. There is no macOS Rust binary and no macOS handling or test for this feature (D-091).

## Closed Questions

| Question | Decision |
|---|---|
| `strace` in CI | D-088: `t1-provision` and `.devcontainer/Dockerfile`; `sudo -n`; required by `just rust-test` |
| CLI test files missing from the brief | D-085: accepted, shared helpers in `tests/snapshot_common/mod.rs` |
| Negative control of the smoke (R-02.3) | D-086: by hand, stub-driven; Gate 3c cites command, commit and output |
| AC-15 under umask 0000 | `main` raises the umask, so the creation code runs in a re-executed test process (R-07.2). Follows the risk strategy; no decision needed |

## Open Questions

None.
