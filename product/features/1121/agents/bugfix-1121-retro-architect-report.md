# bugfix-1121 Retro — Architect Report

Agent: bugfix-1121-retro-architect (uni-architect). Mode: retrospective. PR #1153 (26d59bd6).

## 0. Stewardship review of entries stored this cycle
| Entry | Verdict |
|---|---|
| #6204 lesson (lock on the resource, not config/PID) | Keep. Covers the slug-dir flock lesson; no separate pattern stored. |
| #6236 lesson (umask 0000: check every path) | Corrected → #6262: adds fix-at-the-process-first, pre-existing state, hand-edit constraint check. |
| #6155 pattern (CLI writers set owner and mode) | Corrected → #6261: umask floor is layer 1; config.toml 0644 not 0600; directories and existing state. |
| #5091 pattern (delete leaves the stanza) | Stale. Corrected → #6259 → #6260. |
| ADRs #6218, #6219, #6256, #6257, #6220, #6245, #6228 | See 3. |

## 1. Patterns
- New #6263: changing modes or copying out of a directory others could write (no symlink follow, handle-checked chmod, non-blocking open, nlink == 1 before chown, copy only regular files inside the canonical root).
- Corrected #6155 → #6261 (umask/permission enforcement) and #5091 → #6260.
- Slug-dir flock held to process exit: covered by #6204 and ADR #6219; not stored again.
- Config writer mode/owner hand-over: folded into #6261.

## 2. Procedures
- New #6264 → #6265: re-gate after a rebase onto main (range-diff, both-sides files, idle host and minimal PATH for ci-pr, fresh T1 citation, append-only gate report).
- Container purge route (delete → restart → purge): not stored; it is in docs/client-setup.md:125 and ADR #6219.

## 3. ADR validation
All active ADRs match the merged code and the register. No supersession needed.
- #6219 ADR-001: `claim_for_process` forgets the locks (slug_lock.rs:139-147); purge locks exclusively and checks the inode before reading anything. Consistent.
- #6218 ADR-002: consistent with D-H03.
- #6257 ADR-003: consistent with D-H11, D-H12, D-H16, D-H18. The code has a FIFO gap the ADR does not address (process finding 1); that is a code defect, not an ADR error.
- #6256 ADR-004: consistent with D-H13..D-H17; D-H19 recorded as a limit (#1154).
- #6220, #6245: consistent with D-H04, D-H05, D-H15.
- #6228 ADR-014: consistent with D-019/D-020.
- Bodies cite superseded IDs (#6165, #6166, #6243, #6246); `context_get` resolves them. No action.
- ADR-INDEX.md rows match the active IDs. Unchanged.

## 4. Lessons
- Scope creep by path: folded into #6262 (correction of #6236), not a new entry.
- PATH leakage into tests: new #6266.
- Concurrent ci-pr on a shared host: one incident, cause unproven (#1157). Not stored as a lesson; the precheck is step 4 of #6265.
- Sleep polling: already #6253; recurred (66). See process finding 5.
- Missing stewardship block: already #4532.

## 5. Edges
None added. Edges carried forward by corrections: #6262 Supports #6256; #6260 Supports #6245; #6261 keeps its existing outgoing edge.

## 7. Process findings (not stored)
1. `crates/unimatrix-embed/src/cache_perms.rs:51-59` (`sys::chmod`). Symptom: `File::open(path)` without O_NONBLOCK and with no file-type filter. `secure` (lines 269-282) reaches it for every entry under an existing hub repo dir (`download.rs:72,75`). A FIFO with group/other write, planted while the cache was world-writable, makes the open block, so model download and the server's model load hang. Fix: act only on regular files and directories, as `unimatrix-engine/src/state_dirs.rs:58`, or open with `O_NOFOLLOW | O_NONBLOCK`, as `projects/store_dirs.rs:143`. Recommend filing an issue (availability; needs prior world-writable cache).
2. Three safe chmod/chown implementations with different guards: `cache_perms.rs:51-71`, `state_dirs.rs:49-68`, `store_dirs.rs:129-150`. Only store_dirs has the nlink and FIFO guards. Symptom: finding 1. Fix: one shared helper in unimatrix-engine.
3. `crates/unimatrix-server/src/main.rs` is 2420 lines, over the #6020 limit. Symptom: the D-H19 WARN fix was deferred because logging must move past tracing setup in this file (#1154). Fix: split boot setup out of main.rs before #1154.
4. Diagnosis scope: D-H11..D-H15 each came after the approved diagnosis and each restarted gates. Fix: the investigator runs the whole command under umask 0 and as root and lists every created path (#6262). This needs an edit to the investigator definition; propose it to the human, do not edit on inference.
5. Sleep polling: 66 sleep workarounds, despite #6253. Fix: SM and validator spawn prompts state run_in_background or Monitor for T1, macOS and ci-pr waits. This is a protocol edit and needs human approval.
6. The SM built the ci-pr PATH from the whole nvm bin dir, which caused a false gate FAIL and a control run. Fix: #6266, #1158.
7. Local ci-pr ran at the same time as another session's ci-pr. Symptom: three timing failures on 7da76d86 (#1157). Fix: check the host is idle before ci-pr and record it (#6265 step 4).

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- #6236, #6256, #6219, #4532, #1372 relevant; context_search "bugfix-1121" k20; context_lookup decision/bugfix-1121 (active and deprecated); context_get #6155, #6204, #6218, #6219, #6220, #6228, #6245, #6253, #6256, #6257, #5091
- Stored: #6263 pattern "Changing modes or copying out of a directory others could write..."; #6265 procedure "Re-gate after a rebase onto main" (via #6264); #6266 lesson "Tests of host-tool detection must set PATH themselves..."
- Corrected: #5091 → #6260; #6155 → #6261; #6236 → #6262
- ADRs: no new ADRs; none superseded
