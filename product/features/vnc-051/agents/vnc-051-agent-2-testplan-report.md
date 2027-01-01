# Agent Report: vnc-051-agent-2-testplan

**Task:** Stage 3a test plan design, then update for D-084 to D-092.

**Outputs:** `test-plan/OVERVIEW.md` and one plan for each of the 12 components of the brief's Component Map.

## Risk coverage

R-01 to R-21, AC-01 to AC-50 and B-01 to B-12 are mapped in `test-plan/OVERVIEW.md`. Critical: R-01 (store-protection, slug-mode, container-proof), R-02 (container-proof), R-03 (saved-index-check, index-copy, infra-001 round trip), R-05 (server-user, container-proof). D-076 is covered only by R-13.11 in `store-protection.md`.

## Integration suites

`just infra-smoke`; `just infra-suite "lifecycle edge_cases volume"`. Two new tests in `suites/test_lifecycle.py`; the round trip is marked `smoke`. Container evidence: `just docker-smoke` (new recipe).

## Changes for the delivery decisions

| Decision | Plan files |
|---|---|
| D-084 | docs (item 14), container-proof (S-12) |
| D-085 | OVERVIEW |
| D-086 | container-proof, OVERVIEW (step 5) |
| D-087 | index-copy (plain file, full 10 s), slug-mode (line breaks, pipe without reader) |
| D-088 | OVERVIEW (Prerequisites), server-user |
| D-089 (ADR #6537; AC-44, AC-46) | store-protection, server-user, container-proof (S-08 d), docs |
| D-090 (ADR #6536; AC-32) | server-user, slug-mode, store-protection |
| D-091 | OVERVIEW (Platform) |
| D-092 | None needed |

## Findings

1. **D-088 can break the `ci-selftest` gate.** `scripts/ci/test/quarantine.test.js` runs the real `rust-test.sh`. The T1 job `ci-selftest` provisions only Node, so a new `strace` requirement fails there unless the test stubs `strace` and `sudo`. The file must change together with `rust-test.sh`.
2. That hosted runners allow `strace` with `sudo -n` on both architectures is not verified. The first T1 run is the proof.
3. The architect's report says that `pseudocode/store-protection.md` compares user IDs to detect a refused caller. The root case in `server-user.md` (matching IDs) fails with that version.

**Open questions:** none.

**Checked by experiment (dev container):** `strace` as user and under `sudo -n`; tmpfs mount through `sudo -n`. No feature test has been run; this stage only plans.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries, mostly unrelated; used #2676. mcp__unimatrix__context_search -- smoke and root test lessons
- Unimatrix entries consulted: #6521, #6537 (was #6533), #6531, #6526, #6527, #6536 (was #6534), #6529, #6506, #2676, #6438, #5726, #6452, #5180; seen only as search snippets: #5723, #5266, #5192
- Stored: nothing novel to store -- the techniques used are already recorded (#6452, #5726, #6506), and the new ones (strace positive control, prerequisites in `rust-test.sh`) are not yet proven by a run

## Rework 1 (Gate 3a, `reports/gate-3a-report.md`)

| Issue | Change |
|---|---|
| F1 | `slug-mode.md`: `test_vector_as_plain_file` and a `bytes_needed` case; `index-copy.md` refers to it |
| F2 | `server-user.md`: fixture with `archive` 0555 and searchable stores; a row for `archive` 0700, where "store protection" and free space are "not determined"; twins for the right user |
| F3 | `container-proof.md`: name `vol` kept, and how the gate uses it stated |
| F4 | `index-copy.md`: names the seam that the pseudocode has to add |
| W4 | `docs.md`: accepts the directory of the pseudocode |
| W5 | Covered by the `archive` 0700 row |
| D-093 | `server-user.md`, `store-protection.md`, `container-proof.md` (failed switch, missing search permission) |

F5, W1, W2 and W3 are not in the test plan; W2: the plans expect plain `ok`.

**ADR #6536 and the pseudocode (F2):** no contradiction. The ADR says that the other guards still run after a refused caller, and lists free space as undetermined only if the archive path was refused. It does not name the case of a caller who cannot search `archive`. The pseudocode shows "not determined" there, which FR-32 covers.

**For the pseudocode of C12 (F3):** the parent smoke already defines `vol()`, read-only on the shared `$VOL`. If the library defines its own read-write `vol`, it replaces the parent's for every gate. The helper `snap_look` should call the parent's `vol` with `local VOL="$SNAP_VOL"` (only there, not in the gate function, or the `cleanup` trap deletes the wrong volume after `fail`), and the gate should do writes through `docker` directly or a helper with another name; both are covered by the `docker` stub.

- Stored: nothing novel to store -- pseudocode and test plan divergence is already #5667 (gate report)

## Rework 2 (Gate 3a)

| Issue | Change in `test-plan/server-user.md`, "Refused caller in the dry run" |
|---|---|
| F6 | Root row: `archive` is owned by root too, with the reason |
| W6 | Every row states its own setup, no "As above"; rows are numbered |

Other rows, read against `pseudocode/slug-mode.md` and `pseudocode/store-protection.md`: rows 1 and 3 (`owner` is `required`, the test user, so rule 2 passes; in row 3 the search of `archive/<slug>` fails and stops both checks) and rows 4 and 5 (rule 3 on `archive`; store rules and free space still run) give the expected results. No other error of this class found. This is a comparison of documents, not a test run.

- Stored: nothing novel to store -- fixture correction for this feature only

## Correction in Stage 3b

`dangling-link-error.md` said that a missing `vector` is created 0700. Wrong: `state_dirs::create` uses 0755 minus the umask, and only the data directory itself is set to 0700 (`ensure_private`). Corrected from the code at HEAD (AC-40: unchanged behaviour). The row for a real directory now says what the correction is.

`saved-index-check.md`: `\` counts as a separator in `names_other_directory` on every platform, as in the pseudocode. ADR #6526, the specification and ARCHITECTURE.md say "path separator" or "outside the index directory", without a rule per platform.

## Alignment with D-095 to D-098 (ADR-002 is now #6542)

| Decision | Change |
|---|---|
| D-095 | `server-user.md`, `container-proof.md` S-08 (e): database linked inside and outside the store directory |
| D-096 | `store-protection.md` "What was written", `slug-mode.md` |
| D-097 | `store-protection.md`: bash for repair tests, unresolvable target, only missing permissions named; `container-proof.md` S-12: shell of the image |
| D-098 | `store-protection.md`: linked base gives no command (was: command), linked `archive` added; `server-user.md`, `docs.md`, `OVERVIEW.md` |

To confirm:
1. **D-097 "the image's own shell":** the unimatrix image has none. The plan reads it as: documented commands run unchanged, and where one needs a shell, it is that of the busybox image.
2. `docs.md` now expects the docs to say that no command is printed behind a linked base or `archive`, and to recommend a bind mount. ADR #6542 states this; AC-23 does not list it. If it is not wanted, drop that check.
3. A link in `HOME` itself keeps the repair, as the architect read D-098.

`snapshot/refusals.rs` and `guards.rs` in the work tree already follow D-098 (read, not run).

- Unimatrix entries consulted: #6542
- Stored: nothing novel to store -- the rule is in ADR #6542

## Alignment with D-110 (ADR-005 is now #6552)

- `cli-dispatch.md`: the expectation that a low-space `--out` fails while writing is replaced by a section of refusal tests: small tmpfs with retry, exact limit, unknown space, text about what was written, order. Failing while writing stays covered as "the disk fills up after the check".
- `OVERVIEW.md`: R-12, R-14 and AC-42 mapping; ADR IDs (#6552, and #6543 for ADR-003 per D-100).
- `docs.md`: item 9 covers `--out` too.

Findings:
1. RISK-TEST-STRATEGY.md still contradicts D-110 in R-12.6 ("no pre-check"), R-14.2 ("with little space: no new refusal") and the integration risk "Slug-only and shared steps". Not changed here.
2. `testing/RISK-COVERAGE-REPORT.md` and the cited `just docker-smoke` and T1 runs are older than this code change. The affected parts have to be repeated after the implementation.
3. At the time of reading, `snapshot.rs` had no free-space check yet, so the new tests have no code to run against.

- Unimatrix entries consulted: #6552
- Stored: nothing novel to store -- the rule is in ADR #6552

## Alignment with D-114 and D-115

- D-115, `cli-dispatch.md`: outdated R-12.6 note removed. RISK-TEST-STRATEGY.md now matches D-110, so finding 1 of the previous section is closed.
- D-114, "cannot determine the space needed": `test_out_needed_space_unknown` in `cli-dispatch.md`, `test_needed_space_unknown` in `slug-mode.md`, R-12 mapping in `OVERVIEW.md`. Names and setup match the tests in the work tree (read, not run).
- Finding 3 of the previous section is closed: `snapshot.rs` has the free-space check.

- D-113 (index files that cannot be read are left out of the space count in local mode): row for the existing `test_out_with_unsearchable_vector` added to `cli-dispatch.md`.

- Unimatrix entries consulted: none in this round
- Stored: nothing novel to store -- the plan follows existing decisions

## Alignment with D-116 and D-117

| Decision | Change |
|---|---|
| D-116 | `store-protection.md`: a link in the `HOME` path now gives no command (was: command), new CLI row with twins; `server-user.md`: same for `chown -hR`; `docs.md`, `OVERVIEW.md` R-13 |
| D-117 | `cli-dispatch.md`: AC-19 exception for `<out>-journal` and `<out>-wal`; `files.md`, `OVERVIEW.md` AC-19 |

This replaces point 3 under "To confirm" of the D-095 to D-098 section (a link in `HOME` keeps the repair).

Findings, not changed here:
1. AC-19 in the specification, ACCEPTANCE-MAP.md and SCOPE.md does not state the D-117 exception. R-06.3 in RISK-TEST-STRATEGY.md still says that existing files survive a failure.
2. `repair()` in `snapshot/refusals.rs` resolves links in `HOME` and still prints a command. D-116 needs a code change, and then new gate runs.
3. ADR #6542 was not amended yet when read ("links are resolved in HOME"). The plans cite D-116; the ADR ID in `OVERVIEW.md` has to change if the ADR gets a new one.
4. `docs/client-setup.md` line 188 says "one reached through a link"; it does not name a link in the `HOME` path.

- Unimatrix entries consulted: #6542, #6545
- Stored: nothing novel to store -- the SQLite behaviour is in #6545, the rule belongs in ADR-002

## Texts aligned with the tests after Gate 3c

- `slug-mode.md`, `test_needed_space_unknown`: setup is a linked database whose `-wal` name is too long, not a `-wal` that links to itself. My earlier statement that the setup matched is outdated: the test was changed since.
- `cli-dispatch.md`, `test_failed_database_copy_is_cleaned_up`: asserts only the unrelated file and `<out>-shm` (D-117).
- Kept: the expectation that `<out>-shm` survives a failure during the write. No test does this end to end (Gap 1 in RISK-COVERAGE-REPORT.md).

- ADR-002 is now #6554 (D-116): ID updated in `OVERVIEW.md` and `store-protection.md`. The ADR also gives no command for a `HOME` path with `..`; added to the repair table.

- Unimatrix entries consulted: #6554
- Stored: nothing novel to store -- text corrections only

## Alignment with D-121 to D-128

| Decision | Change |
|---|---|
| D-122 | `dangling-link-error.md`: hostile target name; row in the table of `slug-mode.md` |
| D-123 | `server-user.md`: conditional hint about the target of a linked database |
| D-126 | `cli-dispatch.md`: `test_out_disk_that_fills_up` with an existing `s.db-shm` |
| D-127 | `slug-mode.md`, `OVERVIEW.md` R-19: stdout is a pipe with no reader |
| D-125, D-128 | `testing/RISK-COVERAGE-REPORT.md`: recorded as accepted; stale note on two plan texts removed. `OVERVIEW.md` R-02: D-128 |

The rows for D-122, D-123 and D-126 were written from the decisions and the security report, before the code. The wording for D-123 follows the recommendation of the security report.

Findings, not changed here:
1. Gap 1 in RISK-COVERAGE-REPORT.md stays until the test of D-126 exists and has run.
2. RISK-COVERAGE-REPORT.md, Gap 3 and the AC-26 row say that no PR exists. The security report names PR #1247, so AC-26 can be checked now.
3. D-122: `missing_link_target` is also used by `--out`, `export`, `health` and the server. A fix only in slug mode leaves the raw target in their output. The plan asserts slug mode only.

- Unimatrix entries consulted: none in this round
- Stored: nothing novel to store -- the plan follows existing decisions
