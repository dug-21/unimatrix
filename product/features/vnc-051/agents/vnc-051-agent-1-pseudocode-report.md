# Agent Report: vnc-051-agent-1-pseudocode

**Task:** Stage 3a pseudocode for vnc-051 (GH #1245), then the update for D-084 to D-092.

**Files:** `pseudocode/OVERVIEW.md` and one file for each of the 12 components: cli-dispatch, slug-mode, store-protection, files, database-copy, index-copy, saved-index-check, server-user, slug-resolution, dangling-link-error, docs, container-proof.

## Update for the delivery decisions

| Decision | Change |
|---|---|
| D-084 | `docs.md`: `chown -hR` is the only repair for a root-owned store; "data and tokens are kept" stays |
| D-085 | `OVERVIEW.md`, `container-proof.md`: CLI test files and `snapshot_common` |
| D-086 | `container-proof.md`: hand-run negative control, cited at Gate 3c |
| D-087 | `slug-mode.md`: plain `ok`. The other accepted points were already in the files |
| D-088 | `container-proof.md`: `strace` in `t1-provision` and the devcontainer, prerequisites in `rust-test.sh`, `sudo -n` in the test helper |
| D-089 | `store-protection.md`: `repair(dir, base, commands) -> Option<String>`, limit on resolved paths for every command, also `chown -hR` |
| D-090 | `store-protection.md`, `slug-mode.md`: `check(.., caller_refused)`, separate guard "archive permissions"; the flag is the refusal itself, not a uid comparison |
| D-091 | `server-user.md`, `files.md`: platform-specific handling removed |
| D-092 | None |

## Open points

1. A failed `assume` (no CAP_SETUID) is treated as a refused caller, so the later guards except "archive permissions" still run. ADR-006 does not name this case.
2. ARCHITECTURE.md's dry-run example still shows details on `ok` lines (uid, sizes); D-087 accepts a plain `ok`.
3. If the search permission on `HOME` or `archive` is missing, "store protection" cannot be judged and is "not determined" beside the refused "archive permissions".
4. `scripts/ci/rust-test.sh` is edited for D-088 ("`just rust-test` requires `strace` and passwordless sudo"). The decision names the recipe, not this file.
5. After a refused caller, "cannot examine" results still depend on the current user (agent 5, point 3).

## Gate 3a rework 1

| Issue | Change |
|---|---|
| F1 | `slug-mode.md`: `bytes_needed` counts `NotADirectory` as 0. `index-copy.md`: `NoIndex` only if the metadata file is `NotFound`; a plain-file `vector` is `Unusable`. Scenarios in both |
| F3 | `container-proof.md`: S-05 root dry run, S-09, S-10 with `archive` 0711, S-14; S-13 mount form and the second slug of S-11 aligned; uid 12345 as in the test plan; `strace`, `sudo` and `id` stubs in `quarantine.test.js`. `snap_vol` is replaced by `snap_look` (calls the parent's `vol`) and `snap_change` (writes through `docker`) |
| F4 | `index-copy.md`: `copy_stream(&mut impl Read, &mut impl Write)` |
| W3 | `slug-mode.md`: `name_at(now: SystemTime)` |
| W4 | No change: the test plan now accepts the directory of the pseudocode |
| W1, W2, W5 | Not in the pseudocode |

D-093 accepts open points 1, 3, 4 and 5 above; D-094 confirms the ADR IDs already used. Point 2 (W2) is still open in ARCHITECTURE.md.

For the tester and developer: `local VOL="$SNAP_VOL"` must not be set in the gate function itself. An EXIT trap fired by `fail` sees the locals of the running function (checked with bash), so `cleanup` would delete the gate's volume and leave the parent's. The pseudocode sets it only inside `snap_look`.

Nothing was built or run except that one-line bash check.

## Update for D-095 to D-098, and for C2

| Item | Change |
|---|---|
| D-095 | `store-protection.md`: the sentence about a linked `unimatrix.db` only if its target is outside the repaired store directory |
| D-096 | `store-protection.md`: no refusal says "nothing was written"; `nothing_written`, `after_cleanup`. `slug-mode.md`: which one applies to which failure; `reserve` is called by `execute`, not `build`, so `execute` knows whether `.partial` is this run's |
| D-097 | `store-protection.md`, `OVERVIEW.md`: `resolve.rs`, `refusals.rs`; refusal for unresolvable targets; only the missing permissions are named; `bash -c` in tests |
| D-098 | `store-protection.md`: `repair` limits; also `docs.md`, `server-user.md`. ADR-002 is #6542 |
| One path form | `slug-mode.md`, `files.md`: `execute` resolves `HOME` once and builds `ArchivePaths` from it; everything is recorded in that form. The printed path keeps `HOME` as written |
| Quoting | `files.md`: `undo` prints paths with `guards::quote` |

For the leader:
1. `Created::undo` in `snapshot/files.rs` still prints `'{}'` with `path.display()`. The C2 or C4 developer has to change it to `guards::quote`.
2. `cli-dispatch.md` keeps "nothing was written" in the `--out` "already exists" text, as existing local-mode refusals do. `ensure_data_directory` runs before it and may have created the hash directory. D-096 names C3 only, so I left it.
3. `test-plan/docs.md`, the brief and SPECIFICATION.md may still describe the limit without D-098 (agent 9, follow-ups 3 and 4); not mine.

The pseudocode was compared with the code of C3 and C4 by reading. Nothing was built or run.

Unimatrix entries consulted for this update: #6542

## Update for D-110 (free space in local mode)

Read: D-099 to D-111, ADR-005 #6552, ARCHITECTURE.md, and `snapshot.rs`, `snapshot/plan.rs`, `snapshot/index_source.rs` as built.

| File | Change |
|---|---|
| `cli-dispatch.md` | `run_snapshot_inner(.., free_space)`; check after the refusals that only read and before `vector/` is created; the error ends with what was written. Texts of D-103 and D-104 as built |
| `slug-mode.md` | `bytes_needed(db, vector_dir, index_files)`, shared `space_refusal`; files of D-107 |
| `OVERVIEW.md`, `docs.md` | Component table and flow; `--out` needs the space, CHANGELOG line |

**To confirm:** with the shared `bytes_needed` alone, a project `vector` that cannot be searched (mode 0000) would be refused in local mode: `find_files` returns the metadata name, and its size gives `PermissionDenied`. R-11.3 and D-027 require exit 0 with a warning there. The pseudocode leaves such files out of the count, in local mode only, because the copy cannot read them either. ADR-005 ("if either amount cannot be determined, refuse") does not name this case.

Found by reading; nothing was built or run.

Unimatrix entries consulted for this update: #6552

## Update for D-116 (link in the path of `HOME`)

ADR-002 is #6554. `store-protection.md`: `repair` gives no command if `HOME` as configured differs from its resolved form; text of `owners_differ` and scenarios to match. `docs.md`: the same rule, with the bind mount of D-101. IDs and references in `OVERVIEW.md`, `server-user.md`, `slug-mode.md`. The free-space point of the previous section is settled by D-113 as written.

**Conflict between ADR-002 and the uncommitted code:** the ADR gives no command if `HOME` differs from its resolved form, "also because of `..`". `has_no_link` in `snapshot/refusals.rs` looks only for links, and `test_no_repair_if_the_home_path_contains_a_link` expects a command for `dir/../home`. The pseudocode follows the ADR. D-116 itself names only links. If the code follows the ADR, `owners_differ` needs a true reason for that case, because "contains a link" would be false.

Nothing was built or run. Unimatrix entries consulted for this update: #6554

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 10 entries; useful: #6526, #6498, #6438. `context_search` for patterns: #6435, #6506 and the umask and ownership entries
- Unimatrix entries consulted: #6020, #6521, #6537, #6531, #6526, #6527, #6536, #6529, #6506, #6498, #6435; superseded #6533 and #6534 in the first pass
- Deviations from established patterns: none
