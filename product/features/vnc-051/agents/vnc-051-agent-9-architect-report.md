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
