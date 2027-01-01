# vnc-051-agent-6-specification report

Task: align SPECIFICATION.md and ACCEPTANCE-MAP.md with D-084 to D-092. AC numbering unchanged.

## Changes

| Decision | SPECIFICATION.md | Mirrored in ACCEPTANCE-MAP.md |
|---|---|---|
| D-084 | AC-23 | AC-23 |
| D-089 | FR-13, FR-16, AC-43, AC-44, AC-46 (AC-44 and AC-46 verification: one case each added) | AC-43, AC-44, AC-46 |
| D-090 | FR-32, FR-33, AC-32 (verification: refused caller), AC-35 | AC-32, AC-35 |
| D-085 to D-088, D-091, D-092 | None needed. "macOS" occurs only in the timestamp's file name rule (FR-06, AC-08), which needs no macOS code | - |

## Interpretations

- D-089 is judged on the resolved path, because the printed command uses it (ADR #6533).
- D-089 also covers the `chown -hR` of FR-16: no command if the store directory is a link that leads outside.
- `archive` itself keeps its repair command (FR-10, AC-45).

## Open for uni-architect (ADR-002, ADR-006 amendments)

1. D-089 "under the store base": does an unreadable store base itself get a repair command? The specification uses the decision's wording.
2. D-089 "path and system error" for `HOME`: FR-10, AC-45 and AC-50 require the path and no `chown`. They are compatible and unchanged; ADR-002 prints the path and the missing permission.
3. D-090 "permission checks": FR-10 checks are named in FR-33. Whether the unreadable-entry check (FR-13) is also skipped after a refused caller is not stated in D-090.
4. The specification cites ADR #6533 and #6534. The IDs need updating if the amendments get new ones.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- ADRs #6521, #6533, #6534 relevant; read #6533, #6534, #6531 in full

## Follow-up (after ADR-002 #6537 and ADR-006 #6536)

- FR-32, FR-33, AC-32, AC-35: only the permission checks (whether the server's user may read, write to and search `archive`, `archive/<slug>` and `HOME`) are "not determined" after a refused caller. The other guards, including the link, bind-mount and others-can-write checks of FR-10, still run. AC-32 and AC-35 mirrored in ACCEPTANCE-MAP.md.
- FR-13: the store base and `archive` themselves also get a repair command, as ADR #6537 says.
- IMPLEMENTATION-BRIEF.md: row "Repair for a root-owned store (docs)" matches D-084.
- ADR IDs #6533 -> #6537 and #6534 -> #6536 in SPECIFICATION.md, ACCEPTANCE-MAP.md and IMPLEMENTATION-BRIEF.md.
- The four open points above are closed: 1 by ADR #6537 (repair command, yes); 2 by ADR #6537 (`HOME`: path and missing permission only); 3 by ADR #6536 (FR-13 checks still run); 4 by the new IDs.
- Unimatrix entries consulted: #6536, #6537.

## Follow-up 2 (D-095 to D-098, ADR-002 #6542)

| Decision | Changed |
|---|---|
| D-095 | FR-16, AC-43, AC-44: the error names a linked database's target unless the printed command covers it. AC-44 verification: target inside the store directory |
| D-096 | FR-24: an error after the partial directory was created says what cleanup did. "Nothing is written/created" in FR-01, FR-04, FR-31, AC-06, AC-20, AC-30, AC-32, AC-35, AC-46 and AC-49 concerns dry runs or refusals before creation; unchanged |
| D-097 | None needed |
| D-098 | FR-13, FR-16, AC-43, AC-44, AC-46 (AC-44 and AC-46 verification: linked store base) |

- AC rows mirrored in ACCEPTANCE-MAP.md. IMPLEMENTATION-BRIEF.md: comment on `repair()` and row "Store protection".
- ADR #6537 -> #6542 in the three files.
- Wording checked against `snapshot/refusals.rs` (uncommitted state).
- Unimatrix entries consulted: #6542.

## Follow-up 3 (D-110: free-space check in local mode)

- SPECIFICATION.md: FR-20, FR-36 (new row), FR-37, NFR-06, NFR-08, the introduction of the acceptance criteria, AC-22, AC-42. AC-22 and AC-42 mirrored in ACCEPTANCE-MAP.md.
- IMPLEMENTATION-BRIEF.md: rows "Local mode" and "Files and publication".
- Interpretations: local mode checks the filesystem of the directory that holds `--out`, and also refuses if the free space cannot be determined (D-061). It refuses before creating anything in that directory; it can still have created the project's own missing `vector` directory (D-103).
- Conflict for uni-architect: ADR-005 (#6527) lists the free-space check under "Slug mode only". ADR #6529 (local mode) does not mention the check and does not contradict it. ARCHITECTURE.md line 76 ("Changes in local mode are exactly ..."), RISK-TEST-STRATEGY.md line 383 and test-plan/cli-dispatch.md line 40 still describe local mode without it.
- For the implementer: `bytes_needed` takes `SlugStorePaths`, which local mode does not have; the brief's signature is unchanged.
- Not covered by an AC: a note in CHANGELOG.md (AC-26) and the `snapshot` help that `--out` refuses when space is short.
- ADR-003 is now #6543 (D-100); the three files still cite #6531, which was not part of this request.
- Unimatrix entries consulted: #6527, #6529.

## Follow-up 4 (D-116, D-117, ADR-002 #6554)

| Decision | Changed |
|---|---|
| D-116 | FR-10, FR-13, FR-16, AC-43, AC-44, AC-45, AC-46 (verification: AC-44, AC-45, AC-46). AC-45 and FR-10 were not in the request, but promise the same repair command. Brief: row "Store protection", comment on `repair()` |
| D-117 | FR-24, AC-19 (the unrelated file in its test is not `<out>-journal` or `<out>-wal`). Brief: row "Files and publication" |

- AC rows mirrored in ACCEPTANCE-MAP.md.
- ADR IDs: #6542 -> #6554 in the three files; in SPECIFICATION.md also #6531 -> #6543 and #6527 -> #6552 (D-112).
- Pattern #6545: SQLite deletes these files also when the copy succeeds; `<out>-shm` stays.
- RISK-TEST-STRATEGY.md not touched.
- Unimatrix entries consulted: #6542, #6545, #6554.

## Follow-up 5 (D-121, D-127)

- D-127: FR-08 and AC-47 say "stdout is a pipe with no reader"; AC-47 mirrored in ACCEPTANCE-MAP.md.
- D-121: FR-36 has a row for the D-103/D-104 texts; FR-38 refers to it.
- ADR IDs already match D-120. IMPLEMENTATION-BRIEF.md has no text on closed stdout; unchanged.
- Read, not edited for: D-122, D-123. FR-16, AC-43 and AC-44 require the error to name the target of a linked `unimatrix.db`. If D-123 is fixed as the security report recommends (add a warning, keep the name), nothing contradicts them. If the fix drops the name, they need a change. D-122 (control characters in printed paths) has no FR or AC.
- RISK-TEST-STRATEGY.md line 433, test-plan/OVERVIEW.md line 70 and ARCHITECTURE.md line 62 still use "closed" stdout.
- Unimatrix entries consulted: none new.
