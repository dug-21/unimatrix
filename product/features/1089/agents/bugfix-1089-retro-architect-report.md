# bugfix-1089 retro — architect

## 1. Patterns
None new. Revoke-before-destroy and fail-closed cross-table scan are already in #6163 and #6165.

## 2. Procedures
None. #6173 (interleaved base/branch flaky triage) is adequate as stored. Operator purge/upgrade procedures live in `docs/client-setup.md`, not Unimatrix.

## 3. ADR status
| ADR | ID | Status | Note |
|---|---|---|---|
| ADR-001 vnc-050 | #6165 | active, matches code | Flag: no upgrade note for slugs purged and re-registered before the fix (security finding 1; closed by docs only). Flag: coverage rule does not say `client-bundle --list/--revoke` stay single-table. |
| ADR-007 vnc-038 | #6166 | active, matches code | State C check at `projects.rs:330`, before `create_dir_all`. |

`product/features/1088/architecture/ADR-INDEX.md` points to #6165. No index lists #5086/#6166.

## 4. Lessons
| Candidate | Action |
|---|---|
| A. Credential lifetime tied to resource lifecycle | Kept #6163. #6051 not changed: issuance scope, not lifetime. |
| B. Shared store vs per-`--project-dir` token table | Corrected #6164 -> #6187: `client-bundle --list/--revoke` are single-table; procedures must run per table. |
| C. Pre-upgrade state not repaired by a forward-only fix | Corrected #5840 -> #6188: credential instance; enumerate every register state (A/B/C) an object can already be in. |
| D. Post-gate docs procedures not executed | Folded into #6187. |
| E. Investigator repro used `--project-dir` consistently; design review's live test without it found B1 | Covered by #6187 and #6051. |

## 5. Retrospective findings
- Post-gate docs gap: the partial-revoke recovery and upgrade steps in `docs/client-setup.md` use `client-bundle <slug> --list` / `--revoke` with `--project-dir /data`. `run_list`/`run_revoke` (`client_bundle/tokens_cli.rs:46,73`) read only that table. Tokens in other `{base}/*/tokens.json` tables, which is the case finding 2 covers, are not visible. Add this to #1131 or file it separately.
- Design review REWORK (B1) was the main value event: a live test of the documented invocation caught a fix that read the wrong table.

## 6. Edges
None added. Existing #6163 Supports -> #6165 is valid. #6188 carries the Supports -> #4604 edge from #5840.

## 7. Process findings
- `.claude/skills/uni-retro/SKILL.md:260-266`: the architect spawn template lists only design-feature artifacts. For bugfixes the primary wrote `gh issue view N --comments` / `gh pr view N --comments` by hand, and both fail with the Projects-classic GraphQL error. Fix: add a bugfix variant using `gh issue view N --json body,comments` and `gh pr view N --json comments,reviews`. Also say `origin/main`: local `main` was stale and DECISIONS.md was missing from it.
- The session scratchpad held a named pipe (`f`, from discovery repro scripting). A glob `wc -c` blocked on it until the 120s timeout. Fix: the investigator or developer removes FIFOs and temporary repro files when done.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6165, #6163, #6058, #5114; context_search bugfix-1089 and upgrade-gap; context_get #6051, #6163, #6164, #6165, #6166, #6173, #5114, #5840
- Stored: #6187 (corrects #6164), #6188 (corrects #5840) via context_correct; no ADRs created

Unimatrix entries consulted: #6051, #6163, #6164, #6165, #6166, #6173, #5114, #5840
