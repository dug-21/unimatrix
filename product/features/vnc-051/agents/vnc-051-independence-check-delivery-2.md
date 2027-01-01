# vnc-051 Independence Check, second pass: delivery entries (uni-zero-reviewer)

Scope: the `Decided-by: uni-zero-delivery` entries added after the first check: D-120, D-121, D-129, D-130, D-133 and D-135. They are judged against the human entries, the cited sources, SPECIFICATION.md, ADR-INDEX.md, RISK-COVERAGE-REPORT.md, gate-3c-report.md, the security reports r2 to r4 and `.claude/protocols/uni/uni-primary-authority.md`. This check is advisory only.

Spawn prompt: it held IDs, paths and the task only, so the contract was not violated.

Unimatrix entries consulted: #6555 (ADR-002), #6556 (ADR-005); the vnc-051 briefing (nothing in it bore on these entries).

## Result

Of the 6 entries, 5 concur (2 with notes) and 1 dissents on classification: D-135 should have been a human decision under H1. Its substance, fixing the finding, is correct.

| ID | Verdict | Reason / note |
|----|---------|---------------|
| D-120 | Concur | ID bookkeeping. It was correct when written (a2db8e6c, ADR-002 #6554 for D-116) and it closes the first check's note on D-112. D-129 has since superseded it. |
| D-121 | Concur | This is the fix for the first check's note on D-104. FR-36 now has the row "The refusals for an existing `--out` ... say what was created ... Texts only", sourced D-103, D-104. It lists an existing change and changes no behaviour, so it is not an H-item. |
| D-129 | Concur | The set matches ADR-INDEX.md (ADR-002 #6555, ADR-005 #6556, the others unchanged). Both IDs resolve to the vnc-051 ADRs. It is still current: D-131 to D-138 changed no ADR, and ADR-INDEX shows no later ID. |
| D-130 | Concur | It adds a testable criterion for human D-122 (FR-40, AC-51, and AC-22 amended to include escaping). It makes the spec stricter and weakens nothing, so it is not H7. The clause "any extension the human approves" keeps the human in control of the character set. The later human extensions were folded in (D-131, D-132, D-136, D-138 are all cited in FR-40 and AC-51). |
| D-133 | Concur, with note | D-133 adds U+061C, U+00AD, U+2061 to U+2064 and the tag characters to the set that human D-132 chose to escape. U+061C is a bidi control. The others print invisibly, which is the class D-132 targets. The entry makes the fix stricter, so it only tightens security. Note: it sets the extent of the fix for a security finding, which comes close to H1 ("a security-review finding's disposition"). The human's later D-136 cites D-133 as a source and escapes a superset (every Cf character), so the human has in effect ratified it. No action needed. |
| D-135 | **Dissent (classification)**; concur on substance | H1 reads "any ... security-review finding's disposition". D-135 settles the disposition of finding 7 (r2, blocking, medium). It chose to fix the finding and recorded that after the fix was made: a86b2d61 came 9 minutes after 9da3a723, and the row was added in 788ab854. The rationale says "fixing it is rework, not a disposition", but the register does not treat findings that way. Findings 1, 2, 5 and 6 were also defects in this PR's code, and the human decided "Fix in this PR" for each of them (D-122, D-123, D-131, D-132). r2's "only if it is not to be fixed" describes the reviewer's view. The matrix does not make that exception. The substance is right: the fix fails closed, r3 confirms it ("Fixed", exit 1 with cleanup, no crash across release and debug), and the tests are listed in RISK-COVERAGE-REPORT (`test_hostile_names_in_sqlite_errors` with `\xC3`/`\xF0`/surrogate names, and `test_escape_shows_invalid_utf8_as_octal`). **Human action:** ratify D-135 with a human entry. This is a formality and no rework follows. |

## Entries that should have been human decisions

- **D-135: H1.** A finding's disposition was decided by the primary (see above). The outcome is the one the human chose every other time, so the risk is low. The rule is still worth enforcing: "fixing is rework" is exactly the reasoning H1 is meant to stop the primary from applying alone.

D-133 is borderline H1 and has been ratified by D-136. No other entry crosses H1 to H11.

## Other observations (outside the entries)

- FR-40 and AC-51 do not state the D-135 behaviour: SQLite error bytes that are not valid UTF-8 are printed in octal, with no crash and with cleanup. Tests cover it, but no criterion does. D-130's own rule is "every human decision needs an AC". If D-135 is ratified, add a clause to FR-40 and AC-51 so that the byte handling is specified and can't silently regress.
- r4 notes that a later Unicode version can add Cf characters, because the list is fixed in the code. Nothing in the register records this. It is worth a line in the merge summary alongside the accepted space-run gap (D-132).
