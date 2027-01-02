# ASS-115 — As-is attribution audit: how cycle events actually link to session and feature today

**Status:** Phase 1 complete. Scoped in uni-zero on 2026-12-31. Phase 2 runs only once the data snapshot is in place (see Dependencies).

## Question
In practice, how reliably do cycle events (`cycle_start`, phase transitions, `cycle_stop`) and the session activity around them become linked to the right `session_id` and the right feature? Which mechanism produces each link, and in which real-world scenarios does that link go wrong?

## Why it matters
- **Raising the bar.** The trusted-identity goal (#6493) raises the bar to deterministic, harness-attested attribution. Its "Where we are" baseline is described but has never been measured.
- **The proof was never run.** vnc-030 (#699) shipped the attribution mechanism: cycle stamp → presence-gated precedence chain → `observations.topic_source`. Its measurement (AC-07, #703) was deferred to a soak and never ran.
- **SL1 depends on it.** "Learning is attributed to the work that produced it" stays 🟡 until that measurement exists.
- **Sound code does not mean correct links.** What looks correct in code often does not help in practice. #1240 and ass-114 D5 found links that look right in code but do not join. Before ass-112 designs the next step, or anyone fixes #1240, we need the measured truth of today's system.
- **Scope of the linkage.** For our purposes, subagents sharing the parent's `session_id` is acceptable. The linkage that matters is cycle event → session → feature.

## Goal questions
- **A. Mechanism map (code).** Trace every path that assigns a session a feature, or attributes an observation to one:
  - explicit col-022 PreToolUse `context_cycle` interception;
  - the vnc-030 cycle stamp and precedence chain (`topic_source` values);
  - inference via `attribute_sessions` and the sweep;
  - re-registration after eviction (#519);
  - the `http-` session prefix on `/observe`;
  - the Node hook client's session-id resolution (`input.session_id` → `cc-<hash>` → `ppid-`).

  For each path, record which harness and transport can trigger it and what it writes. This is the reference the measurement checks against.
- **B. Measured accuracy (data).** On the snapshot, for every session:
  - Was it linked to a feature, and by which mechanism? This is the `topic_source` distribution, windowed to rows after the vnc-030 migration.
  - Is the link correct against ground truth?
  - What share of observations, `query_log` rows and cycle events are orphaned (no session, or no feature) or misattributed?
- **C. Scenario breakdown.** Split the B results along each of these axes:
  - harness: Claude Code vs OpenCode;
  - transport: local UDS vs cloud HTTP;
  - concurrency: two or more sessions active in the same project during the same window;
  - session lifecycle: resume, compaction, and sessions evicted before `cycle_start`;
  - session shape: declared protocol session (design, delivery or bugfix) vs uni-zero, research spike, and ad hoc.

  Name the axes where linkage fails.
- **D. Surface vs practice.** List every place where the code appears to link correctly but the data shows it does not, or does so only by accident. #1240 is one known candidate. Classify each as:
  - a defect;
  - a design gap;
  - acceptable for current needs.
- **E. Baseline statement.** Write a one-paragraph measured baseline that can replace the descriptive "Where we are" in goal #6493. Then list, ranked by impact on the cycle → session → feature link, the specific gaps that ass-112 and #1240 must close.

## Method
- **Breadth:** code-only (code plus the local data snapshot; no external sources)
- **Approach:** measurement for B, C and D; investigation for A
- **Confidence required:** empirical for B and C; directional for A, D and E
- **Researcher:** `uni-spike-researcher`, single track.

## Ground truth
A session's true feature is taken from evidence independent of the attribution mechanism. Accepted sources, strongest first:
1. A declared protocol session: an explicit `cycle_start` carrying a feature ID.
2. Git and GitHub: the commits and PRs made during the session window, referencing `(#NNN)` or a feature branch.
3. `product/features/{id}/` artifacts written during the session window.

Sessions with no independent ground truth go into a separate "unverifiable" bucket and are never counted as correct. State the denominator explicitly for every metric.

## Target outputs
`product/research/ass-115/ass-115-findings.md`:
- the mechanism map (A);
- accuracy tables with denominators (B);
- the scenario matrix, with the failing axes flagged (C);
- the surface-vs-practice list with classifications (D);
- the measured baseline paragraph and the ranked gap list (E).

The findings also include a note on what #703 AC-07 now considers measured. The human decides whether that closes #703.

## Constraints
**Hard:**
- Research only. Do not edit `crates/`.
- **The snapshot is never committed.** It contains agent_id, session_id and query history (NFR-07). It stays at the human-provided path outside the repo. Findings report only aggregates, plus session IDs truncated to 8 characters, and never quote query text.
- Read-only: query the snapshot file directly. Never touch the live server or its store.
- No Unimatrix writes.
- Where data cannot answer an axis (for example, too few OpenCode sessions), report it as unanswerable with the count. Do not extrapolate.

**Hypothesis (challengeable):**
- Explicit col-022 interception is the dominant and accurate path for declared sessions.
- Inference carries ad hoc sessions acceptably.
- Concurrency is the main failure mode.

## Dependencies
- **Inputs:**
  - **Blocked on #1245** (`unimatrix snapshot --slug`). Snapshots are taken with that command once it ships; no out-of-band sqlite workaround is used (human decision 2026-12-31).
  - The human provides read-only snapshot(s) of the stores in scope: at least the main cloud slug, plus a store with OpenCode activity (for example arch-research) if one exists.
  - The snapshot path(s) are added under "Data" below before Phase 2 starts.
- **Unblocks:**
  - #1240's verification step;
  - the ass-112 acceptance bar's "current state" column;
  - #703 (AC-07);
  - SL1's proof;
  - a measured baseline for goal #6493.

## Data
| Store / slug | Snapshot path (outside repo) | Taken at | Notes |
|---|---|---|---|
| unimatrix (main cloud) | `~/ass-115-snapshots/unimatrix.db` | 2027-01-01 22:09 UTC | Taken with `unimatrix snapshot --slug`. Vector directory not copied (not needed). Retention: `sessions` and `observations` cover only 2026-12-30 20:23 → 2027-01-01 21:44 UTC (13 sessions, 5,550 observations); `cycle_events` back to 2026-05-24 (1,150); `query_log` 308. |
| OpenCode store | — | — | None exists. The OpenCode harness axis is unanswerable; report it with its count. |

## Prior art (build on, do not redo)
- vnc-030 (#699, PR #702): `product/features/vnc-030/` (SCOPE, ACCEPTANCE-MAP AC-07, architecture). #703 is the proof obligation; #700 is the deferred MARKER tier.
- col-022 (PreToolUse `context_cycle` interception) and #519 (re-registration after eviction).
- `product/research/ass-114/ass-114-findings-internal.md`: S1–S9 session dependencies, the session-id resolution order, and the `http-` prefix.
- #1240: MCP handlers cannot resolve the harness session (a known surface-vs-practice candidate).
- arch-research opencode-002 W5 and W7, UMX-2 (`agents_spawned` and usage missing on OpenCode).
- Unimatrix #3297 (SubagentStart passing the ppid fallback into ContextSearch) and #4393 (AuditEvent session_id sentinel).

## Tracking
GH issue: #1254. Related: #703, #1240, #1093 (ass-112), goal #6493, capability SL1.
