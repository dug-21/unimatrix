# Gate Bugfix Report: bugfix-1119 (#1119, #1118, #1134)

> Gate: Bug Fix Validation
> Date: 2026-12-27
> HEAD: 1c7d2b2bdf3bb9e738e2db7844eed149eb65227a (pushed, equals origin)
> Result: PASS

## Summary

| Check | Status | Notes |
|-------|--------|-------|
| Root causes fixed | PASS | #1119, #1118; #1134 as designed |
| Approved scope (B1-B7, N1, persisted flag, rulings) | PASS | all present |
| D-003 (N7, #6202) | PASS | apart from D-006, D-007 |
| No stubs, unsafe, release failure hook | PASS | none added |
| Minimality; five capped files | PASS | all five shrank |
| Tests / `just ci-pr` | WARN | my run exit 1 on #1170 only (D-013); tester's run on same HEAD exit 0 |
| Would catch original bugs | PASS | tester: 7 integration cases fail on pre-fix binary; damage corpus fails without the check |
| `just t1-evidence` | PASS | run 52120828111, exit 0 |
| xfail hygiene | PASS | no marker added |
| Knowledge stewardship | PASS | investigator, architect, rust-dev, tester |
| Items for the PR | WARN | list below |

## Findings

### Root causes and scope
- #1119: `load` runs `dump_check::check_files` (structure, content for older files, SHA-256) before `hnsw_rs` reads anything; counts are bounded by file size before use. `dump` checks its temp files before publishing.
- #1118: IDs only go up (compaction, load, empty start, import); shared IDs dropped at load; heal and restore go through `insert`, which always takes a new ID.
- #1134: `graph_rebuild_pending` / `graph_rebuild_error` in all three formats; the panic message is not sent to clients.
- B1 save after compaction (`index_compaction.rs`); B2 spawned task; B3 validate on save and norm limit 1.0005; B4 `basename` allowlist and regular files; B5 `empty_for_store` for import and boot fallback, `i64::MAX` cap, checked add; B6 duplicate origin IDs accepted; B7 content check and one re-embedding; N1 first-tick re-embed; `reembed_pending` persisted and cleared only by compaction.
- Later rulings: index files without metadata are a damaged index (4b); entry point must be in the top layer (ADR #6329).

### D-003
`test_every_damage_variant_starts_the_server` runs the corpus through `open_vector_index` in child processes (rust-test, T1). Tester: no panic, exit or abort; every variant with checksums rejected. Accepted: D-006 (older files, small value changes) and D-007 (check-to-read race).

### D-015 (amends D-014)
`graph_rebuild_error` is covered in process by `test_status_report_shows_failed_rebuild` (panic provoked through `VectorConfig::max_elements`, no hook in the release code) plus format tests. No real-binary test, as decided.

### `just ci-pr` (my run, exit 1)

| Gate | Result |
|---|---|
| tools-check, t1-scope, toolchain, toolchain-guard, rust-fmt, rust-clippy, build-release | PASS |
| rust-test | PASS (quarantined=3) |
| infra-smoke | PASS (56/56) |
| init-temp-home, node-wiring-local, contract, node-hook-client, node-package, node-zero-deps, node-size, node-audit-suites, node-test-count, node-wiring-e2e, inference-sites, deny-bans, ci-selftest, one-method-guard, negative-proof | PASS |
| parity-layer2 | FAIL (#1170) |
| size-ratchet / deny-advisories / deny-licenses | WARN (7 / 27 / 6) |

The one failing subtest is `test_frozen_rust_hook_precompact_byte_identical_to_ts_client` (empty output from the frozen Rust hook), the failure accepted in **D-013** and tracked in #1170. The branch changes nothing under `packages/`; parity-layer2 passed in T1 on HEAD, x64 and arm64. Not rerun.

Run with the tester's Python venv on PATH (pytest is not installed system-wide). NOT RUN LOCALLY: Windows cells, arm64 jobs, other Node versions, latency, t1-verdict (all covered by T1 except report-only latency).

The size-ratchet gate is warn-level inside `ci-pr`; T1 `size-ratchet` succeeded and the tester and developer report `size-ratchet-gate` passing.

### T1
- `T1-GATE t1-evidence PASS run=52120828111 attempt=1 sha=1c7d2b2bdf3bb9e738e2db7844eed149eb65227a ci_machinery=changed`
- `CI machinery changed (1 files): scripts/ci/rust-size-baseline.json` (limits only lowered)
- Every gating cell success, Linux and Windows.
- `T1-GATE t1-macos-status PASS run=52120827977 attempt=1 sha=1c7d2b2bdf3bb9e738e2db7844eed149eb65227a` (not part of T1)

### Minimality
Production changes match the three issues and approved design. Extra: `pytest.ini` smoke description, ADR-index updates (D-012). Line counts: `index.rs` 1338 to 1291, `services/status.rs` 4352 to 4288, `server.rs` 4170 to 4145, `response/status.rs` 1709 to 1701, `response/mod.rs` 2165 to 2094. No new non-test `.unwrap()`; `.expect(` hits in `dump_check.rs` are the parser's own method. `sha2` 0.10 is the only new direct dependency.

## Warnings (non-blocking)
- The restore path under a shared ID and `reconstruct_embeddings` itself have no direct test (developer's note; still true in the later reports as far as they state). Both now use `insert` / `empty_for_store`, which are tested.
- #828 has no comment about this change yet; D-011 asks for a note on the PR, and the reviews asked to update #828 (crash between renames now gives an empty index; saves also happen while running).
- No PR exists yet.

## To note in the PR
- #828 (out of scope, D-011), #1170 (D-013), #1178, #1179 (all open)
- Accepted gaps D-006, D-007; D-015
- Release note: one re-embedding per project after upgrade; searches slower and hook context injection mostly pauses while it runs (ADR #6301)

## Knowledge Stewardship
- Queried: context_briefing, context_get #6202, #6329, #6301
- Stored: nothing novel to store -- the only failure is already tracked (#1170)
