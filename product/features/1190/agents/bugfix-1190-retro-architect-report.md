# Retro Architect Report — bugfix-1190

Agent: bugfix-1190-retro-architect (uni-architect). Mode: retrospective. Read at origin/main 3832d47c.

## 0. Stewardship review of entries from this cycle

| Entry | State | Action |
|---|---|---|
| #6410 → #6415 → #6416 (nan-007 ADR-001) | #6416 active, matches code | none (see 3) |
| #6417 lesson (copy-failure advice) | accurate, missing how the defect entered and why gate 1 passed it | corrected → #6434 |
| #6381 → #6427, #6400 → #6428, #6413 → #6429 | SM post-merge corrections done and accurate | none |
| #6398 → #6412 (offline A/B procedure) | stale: "the second replaces the index of the first" (now refused) | corrected → #6437 |
| #2661 lesson (snapshot copies all artifacts) | fix pattern said copy into `vector/` after `VACUUM INTO` | corrected → #6438 |
| #6422 re-gate procedure | rebase-only; this cycle merged main | corrected → #6436 (merge variant, `--remerge-diff`) |

## 1. Patterns
- Stored #6435: CLI writing files next to a user-chosen path: reserve the directory with an exclusive `create_dir` before anything else; never infer the owner; for the post-create link scan, count only entries that are links (self-match gotcha, 5d65006a); on failure, `remove_dir` only and name only created paths.

## 2. Procedures
- #6422 → #6436: adds the merge-of-main variant: range-diff against the merged main commit, plus `git show --remerge-diff <merge>`, because range-diff skips merges.
- #6412 → #6437: step 1 reflects the new refusal; deleting only `snap.db` does not make a directory reusable.

## 3. ADR status — #6416 (nan-007 ADR-001)
Active. It matches `snapshot.rs` (`create_vector_dir`, `refuse_linked_project`, `refuse_project_directory`, `remove_dir` cleanup). ADR-INDEX rows are in `product/features/1119/architecture/ADR-INDEX.md` (#6388 → #6410 → #6415 → #6416). I flagged two gaps and did not change the ADR:
1. Known gaps omit D-010: an `--out` that is a link to another project's missing `unimatrix.db` creates that database (deferred to #1194). The live-DB guard text ("symlinks ... rejected") reads broader than the code.
2. Consequences still say only "the refusal must not suggest deleting the existing `vector`". The D-008 rule is broader: error text names only the paths the run created.
Both are wording corrections (`context_correct`) with the decision unchanged.

## 4. Lessons
- #6432 (new): a path guard's coverage table proves only the scenarios it ran. The B+ table marked R2 "closed" and the link check "no false refusals". Dangling file links (D-009) and `--out` under the data base (5d65006a) disproved both. Fix: cross link location × target state × output placement, and mark a cell closed only when a scenario backs it.
- #6433 (new): a fix that makes a location single-use breaks callers' cleanup-and-rerun steps. The design review checked the runbooks' repeat run, not their "delete snap.db" recovery. D-014 followed.
- #6417 → #6434 (corrected): how the copy-advice hazard got in. The design review prescribed "say to delete the output directory" and stated the rule only as "don't suggest deleting `vector`". Gate 1 checked that narrower rule. Takeaway: state recovery-advice rules positively and check them against the widest location the guard allows.

## 5. Retrospective findings
- Gate 1 missed the copy-message hazard because it checked the design's stated constraint, and the design introduced the hazard. Nothing in the bugfix gate checks recovery advice independently (P5).
- The runbook regression was found three times: by the design review (misjudged), by product review round 1 ("Missed docs", PR #1202), and by security review 2. Only the last one became a register entry (P4).
- The 2 stalls and the 34 sleep polls are the failure that #6253 already describes (nan-025, nan-031, bugfix-1081, bugfix-1083, now bugfix-1190). The protocol text still says otherwise (P1, P2).
- Waiting 8.7h on the human is not a defect. The other hotspots are within baseline.

## 6. Edges
None. #6435 and #6432–#6434 cite #6416 and #6427 in prose; no traversal-necessary link.

## 7. Process findings (not stored; no skill/protocol/agent edits made)

| # | Location | Symptom | Proposed fix |
|---|---|---|---|
| P1 | `.claude/protocols/uni/uni-bugfix-protocol.md:566-579`; `.claude/agents/uni/uni-scrum-master.md:230` | Protocol says "run_in_background + TaskOutput ... you will be automatically notified". Child notifications reached the primary, not the SM (STALLS.md, 2 firings, 20 SM resumes). This contradicts #6253, which has recurred across 5 cycles. | Replace both passages with the #6253 rule. Define a durable artifact per child (its GH comment for bugfix), start one bounded background waiter on it, name the waiter id before ending the turn, and treat the notification as a hint only. |
| P2 | `.claude/protocols/uni/uni-bugfix-protocol.md:312` ("Wait for T1 on HEAD"); `scripts/ci/t1-evidence.js` (no wait mode) | No wait mechanism is named, so agents sleep-polled CI 34 times. | Cite the #6253 remote-CI waiter at line 312 (and the matching validator step). Better: a `just t1-wait` recipe (headSha-selected `gh run watch --exit-status` under `timeout`), run with `run_in_background`. CI change via issue. |
| P3 | `.claude/skills/uni-release/SKILL.md:96-120` | Step 5 rebuilds the changelog from `git log` subjects and prepends it. It ignores the hand-written `[Unreleased]` section, so the #1190 line would appear twice. Breaking changes are detected only by `!:`/`BREAKING CHANGE`, so this new refusal of a previously working call lands under Fixes (D-013). | Step 5 should fold `[Unreleased]` into the new version section, dedupe by `(#NNN)`, and remove the heading. The bugfix protocol and `uni-git` should say when a fix that narrows behaviour needs `!`/a `BREAKING CHANGE` footer, and whether bugfixes add `[Unreleased]` entries. No protocol rule exists today, which is why D-007's source was challenged. |
| P4 | `.claude/skills/uni-zero-delivery/SKILL.md:44` (used by `uni-zero-bugfix/SKILL.md:27`) | The merge checklist requires a disposition for every security finding, but not for product-review findings. The "Missed docs" item went unregistered until security review 2. | Extend line 44: every product-review finding and pre-merge recommended action has a register entry (fix here / defer to #N / accept). |
| P5 | `.claude/protocols/uni/uni-bugfix-protocol.md:139-150` (design-review prompt) | Nothing asks for (a) a caller sweep that runs each caller's cleanup and rerun steps under the new behaviour, (b) scenario evidence behind coverage claims, or (c) a check that new recovery or delete advice names only created paths. All three were misses this cycle. | Add item 6, "Behaviour change", with (a) and (c). Add to item 5: coverage claims cite the scenario run; unrun cells are marked "reading". |
| P6 | `.claude/protocols/uni/uni-primary-authority.md:56` | The allowed `Source` values exclude repo precedent and file content. D-013 re-sourced D-007 to "existing `[Unreleased]` entries", which is still outside the list. | Either add "repo file:line precedent" to the allowed sources, or close the gap with the P3 protocol rule so the source is the protocol itself. |

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- snapshot/guard lessons (#6384, #5114, #3719); context_search bugfix-1190; context_get #6416, #6381/#6427, #6400/#6428, #6413/#6429, #6417, #6422, #6253, #6398/#6412, #2661, #2676
- Stored: #6435 pattern "CLI writing files beside a user-chosen path: reserve ... exclusive create_dir"; #6432 and #6433 lessons; corrections #6417→#6434, #6422→#6436, #6412→#6437, #2661→#6438. No ADR stored or changed via /uni-store-adr -- #6416 flagged only, per retro scope.

Unimatrix entries consulted: #6416, #6427, #6428, #6429, #6417, #6422, #6253, #6412, #2661, #2676, #6384, #5114, #3719, #5099, #6335
