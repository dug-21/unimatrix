# Agent Report: vnc-051-agent-9-architect

**Task:** amend ADR-002 per D-098; reflect D-095 to D-097 only where ADR-002 or ARCHITECTURE.md contradicts them.

**ADR:** ADR-002 is #6542 (was #6537).

**Files changed:** `architecture/ADR-INDEX.md`, `architecture/ARCHITECTURE.md`, this report.

**D-098 as written in ADR-002:** a repair command is printed only for a directory that, with links resolved, is or lies under `<HOME>/.unimatrix` or `<HOME>/archive`. Links are resolved in `HOME`, but not in the last component. A store base or `archive` that is itself a link gives no limit.

**Interpretation to confirm:** D-098 does not say what happens if `HOME` contains a link (`/home/u` -> `/data/u`). I kept the repair in that case, because the gap in D-098 is about `archive` or the base being "itself a link". A strictly literal configured path would give no command there.

**D-095 to D-097 in ARCHITECTURE.md (ADR-002 did not contradict them):**
- D-095: the owners-differ row said that `chown -hR` never reaches a linked database.
- D-096: the example had "nothing was written" inside the guard's text, and "Error boundaries" named only what is left behind.
- D-097: file lists and locations of the resolver and `repair`.

**Follow-ups outside this task (not changed):**
1. `snapshot/refusals.rs`, `repair()`: `limits` still resolves the base and `archive` fully. It has to join `.unimatrix` and `archive` to the resolved `HOME`.
2. `snapshot/refusals.rs`, `owners_differ()`: with a linked base, `repair` now returns `None`, and the text then says that the store is "outside the store base". That is false for a store in the linked base (compare D-095).
3. `test-plan/store-protection.md` line 68 expects a command for "a base that is itself a link to another disk". It must now be `None`; a linked `archive` needs a case too.
4. `pseudocode/store-protection.md` (`repair`), FR-13, FR-16, AC-44, AC-46, the brief's `repair` comment, and `test-plan/docs.md` describe the D-089 limit without D-098.
5. ADR-003 (#6531) says that `chown -hR` does not reach the target of a linked `unimatrix.db`, without the D-095 condition. Not amended, because the task covers ADR-002 only.
6. D-094 and other artifacts cite #6537. `context_get` resolves it to #6542.

Unimatrix entries consulted: #6537, #6521, #6531

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADRs #6537 and #6521 relevant; #6531 read for the `chown -hR` text
- Stored: entry #6542 "ADR-002: Slug snapshots protect stores with one read-only check that resolves missing link targets, run three times, and refuse when it cannot look" via context_correct

## Follow-up: ADR-003

**ADR-003 is #6543** (was #6531). Requested after the first pass; closes follow-up 5 above.
- D-095: `chown -hR` misses the target of a linked `unimatrix.db` only if that file is outside the store directory, and only then does the error name it.
- D-089, D-098: the limit of ADR-002 applies to `chown -hR`; with a linked store base no command is printed.

Files changed: `architecture/ADR-INDEX.md`, `architecture/ARCHITECTURE.md` (ADR ID only), this report.

Still open: D-094 needs a successor in the register (ADR-002 #6542, ADR-003 #6543). Other artifacts cite #6531; `context_get` resolves it. Follow-ups 1 to 4 are unchanged.

- Stored: entry #6543 "ADR-003: A slug snapshot started as root continues as the server's user, taken from the owner of the store's database" via context_correct

## Follow-up: Gate 3b warning

`architecture/ARCHITECTURE.md` only:
- File list: `plan.rs` and `plan_output.rs` added to C2, `index_source.rs` to C6 (D-105), all three to the modularity table. `Plan`, `plan()` and `bytes_needed` in the Integration Surface now point to `snapshot/plan.rs`. `resolve.rs` and `refusals.rs` were already listed since the first pass.
- `release.yml`: its two test jobs install `strace` (D-099).

No ADR changed. Nothing novel to store -- documentation correction.

## Follow-up: D-110 (free space in local mode)

**ADR-005 is #6552** (was #6527). nan-007 ADR-001 (#6529) is not amended: it says nothing about free space. ADR-006 (#6536) still holds: local mode has no dry run.

**Defined for `--out`:**
- Needed: source database, its WAL and the index files, as in slug mode. Exactly enough is accepted.
- Available: at the resolved directory of `--out`. Refused if either amount cannot be determined (D-061).
- After the refusals that only read, before `vector/` is created. The error ends with what was written (D-103).
- `--dry-run` with `--out` stays a usage error (D-108), so only the real run makes the check.

Files changed: `architecture/ADR-INDEX.md`, `architecture/ARCHITECTURE.md`, this report.

**New signatures in the Integration Surface, not in the code yet:** `bytes_needed(db, vector_dir, index_files)` instead of taking `SlugStorePaths`; `space_refusal(..)` shared by both modes; `run_snapshot_inner(.., free_space)` as test seam.

**Follow-ups outside this task (not changed):**
1. SPECIFICATION.md, ACCEPTANCE-MAP.md and IMPLEMENTATION-BRIEF.md were updated by uni-specification at the same time (FR-20, FR-36, FR-37, AC-22, AC-42). Compared with ADR-005: no contradiction.
2. IMPLEMENTATION-BRIEF.md still cites ADR-005 as #6527 and has the old `bytes_needed` signature.
3. RISK-TEST-STRATEGY.md line 383 (the free-space check "must not reach local mode") and R-12.6.
4. `pseudocode/cli-dispatch.md` line 101. `test-plan/cli-dispatch.md` line 40 expects the opposite: the run fails while writing, without the text about the space.
5. CHANGELOG and the docs for `--out`: a new refusal without an override.
6. D-100 in the register lists ADR-005 as #6527.

- Queried: #6527, #6529, #6536 (read in full)
- Stored: entry #6552 "ADR-005: Snapshot files are created privately by us, synced, and published by a rename that replaces nothing; a list of created paths drives cleanup" via context_correct

## Follow-up: D-116 (link in the HOME path)

**ADR-002 is #6554** (was #6542). ADR-003 (#6543) is not amended: it refers to the limit of ADR-002 and says nothing that contradicts D-116. D-116 settles the "Interpretation to confirm" above, the other way.

**As written:** no repair command if any component of the `HOME` path is a link. `HOME` as configured, made absolute, is compared with its resolved form. A `..` in `HOME` therefore also gives no command; that goes beyond the decision, in the safe direction.

Files changed: `architecture/ADR-INDEX.md`, `architecture/ARCHITECTURE.md`, this report.

**Follow-ups outside this task (not changed):**
1. `snapshot/refusals.rs`, `repair()`: resolves `HOME` and continues. It has to return `None` if the result differs from `base.parent()`. All three checks already pass the base as configured.
2. `snapshot/refusals.rs`, `owners_differ()`: with a link in `HOME` and a real store base it would say that the store is "outside the store base", which is false. It needs a reason of its own.
3. `pseudocode/store-protection.md` (lines 156 and 228) still allows a link in `HOME`; `pseudocode/docs.md` and `docs/client-setup.md` line 188 describe the limit without D-116.
4. SPECIFICATION.md, ACCEPTANCE-MAP.md, the brief, RISK-TEST-STRATEGY.md and the test plan were updated for D-116 by other agents at the same time. Their D-116 text agrees with ADR-002. They cite ADR-002 as #6542.
5. D-112 in the register lists ADR-002 as #6542.
6. D-117: nan-007 ADR-001 (#6529) says that after a failure the command removes only what it created, and ADR-005 (#6552) is similar. Neither names the exception that SQLite itself deletes an existing `<out>-journal` or `<out>-wal`.

- Queried: #6542, #6543 (read in full)
- Stored: entry #6554 "ADR-002: Slug snapshots protect stores with one read-only check that resolves missing link targets, run three times, and refuse when it cannot look" via context_correct

## Follow-up: D-124 (redirected repair) and D-127 (stdout)

**ADR-002 is #6555** (was #6554). Third accepted gap added beside those of D-035: a printed repair, also the `chown -hR` of ADR-003, can be redirected by a link created after it was printed.

Files changed: `architecture/ADR-INDEX.md`, `architecture/ARCHITECTURE.md` (accepted gaps, SR row, ADR ID; "closed stdout" narrowed to a pipe with no reader, D-127), this report.

**Not changed:**
1. ADR-005 (#6552) still says "If stdout is closed, the command exits non-zero". D-127 narrows that to a pipe with no reader.
2. ADR-003 (#6543) says that the error names a linked database's target outside the store directory. D-123 (fix in this PR) is about that hint, so the ADR may need amending once the new text is settled. The same applies to the owners-differ row in ARCHITECTURE.md.
3. D-120 in the register lists ADR-002 as #6554.
4. ADR-002 is close to the entry limit of 8000 bytes (the first attempt, with 8097, was rejected). A further addition needs cuts or a separate ADR.

- Queried: #6554 (read in full)
- Stored: entry #6555 "ADR-002: Slug snapshots protect stores with one read-only check that resolves missing link targets, run three times, and refuse when it cannot look" via context_correct

## Follow-up: ADR-005 for D-127

**ADR-005 is #6556** (was #6552).
- D-127: the stdout error covers a pipe with no reader. A stdout that is closed from the start is opened as `/dev/null` by Rust, so the path is lost without an error.
- Added in the same pass, because the ADR omitted or contradicted settled entries: D-113 (index files whose size cannot be read are left out of the `--out` count) and D-117 (SQLite deletes an existing `<out>-journal` or `<out>-wal`).

Files changed: `architecture/ADR-INDEX.md`, `architecture/ARCHITECTURE.md` (ADR ID; D-113 in local step 6), this report.

Still open: D-120 in the register lists ADR-002 as #6554 and ADR-005 as #6552 (now #6555 and #6556). ADR-003 and the owners-differ row wait for the D-123 text. nan-007 ADR-001 (#6529) does not name the SQLite exception of D-117.

- Queried: #6552, #6545 (read in full)
- Stored: entry #6556 "ADR-005: Snapshot files are created privately by us, synced, and published by a rename that replaces nothing; a list of created paths drives cleanup" via context_correct
