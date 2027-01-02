# FINDINGS: As-is attribution audit — cycle event → session → feature

**Spike**: ass-115 (GH #1254)
**Date**: 2027-01-01
**Approach**: investigation (A); measurement (B, C, D)
**Confidence**: empirical for B and C (queried the snapshot read-only); directional for A, D and E

Unimatrix entries consulted: #4816 (vnc-030 ADR-004), #4843, #5025, #3383, #981. Prior art read: `product/research/ass-114/ass-114-findings-internal.md`, `product/features/vnc-030/ACCEPTANCE-MAP.md` and SCOPE, GH #703.

**Revision (2027-01-01, after human review).** The human corrected two premises:
1. Feature names are free-form by design. The strict `{phase}-{NNN}` check (`looks_like_feature_id`) is legacy, from the era of strict naming rules.
2. uni-zero is free-form dialogue. It never runs a feature and is never part of one. Some uni-zero activity being pulled into a cycle is an accepted risk, given the disconnect between conversation and tool requests.

Consequences for this document:
- **D has no defects.** Every D item is now a **design question** that feeds the OpenCode-support goals and ass-112, or is **acceptable**.
- **uni-zero ground truth is "no feature".** The B and C tables below scored uni-zero sessions against the features their commits referenced. Under the corrected rule, the `uni-zero` label links them to no real feature, which is the correct outcome. The non-declared shapes that fail are then research spike (1) and ad hoc (1), so 0/2 instead of 0/5. The row-level percentages were **not recomputed** under the new rule.
- Gap 7 reverses direction (see E).

**Data and denominators.**
- Snapshot `~/ass-115-snapshots/unimatrix.db`, opened `mode=ro`.
- `sessions` has 13 rows and `observations` 5,550, covering 2026-12-30 20:23 → 2027-01-01 21:45 UTC.
- `query_log` has 308 rows and `injection_log` 612 (11 of them belong to a session that falls before the window).
- `cycle_events` has 1,150 rows across 154 cycle IDs, going back to 2026-05-24. 28 of those rows fall inside the window.
- Session IDs are truncated to 8 characters. No query text is quoted.
- Ground truth per session:
  - **Tier 1**: a `cycle_start` observation row in that session.
  - **Tier 2**: `git commit` commands seen in the session's own Bash observations. Each one matches a `git log` commit timestamp to the second.
  - **Tier 3**: Write/Edit `file_path` under `product/{features,research}/{id}/`.
- Sessions with no ground truth are put in an "unverifiable" bucket and are never counted as correct.

| Session | Shape | Ground truth (tier) | `sessions.feature_cycle` | How it was linked |
|---|---|---|---|---|
| http-6c8 | bugfix (declared) | bugfix-1226 (1) | bugfix-1226 | col-022 force-set |
| http-12c | bugfix (declared) | bugfix-1227 (1) | bugfix-1227 | col-022 force-set, which overrode an eager vote for `uni-zero-bugfix` |
| http-3a8 | bugfix (declared) | bugfix-1228 (1) | bugfix-1228 | col-022 force-set |
| http-c90 | design (declared) | vnc-051 (1) | vnc-051 | col-022 force-set |
| http-24d | delivery (declared) | vnc-051 (1) | vnc-051 | col-022 force-set |
| http-1c4 | uni-zero | bugfix-1226 (2: two `(#1226)` commits) | `uni-zero` | #198 eager vote |
| http-f06 | uni-zero | {ass-114, ass-112, ass-115} (2+3) | `uni-zero` | #198 eager vote |
| http-178 | uni-zero | ass-112 (2: `(#1093)` commit) | `uni-zero` | #198 eager vote |
| http-b41 | research spike | ass-112 (3: 17 writes under `product/research/ass-112/`) | `claude-agent` | close majority vote |
| http-375 | ad hoc (release) | none (2: `release:` commit, no ref) | `rev-parse` | close majority vote |
| http-f6e | uni-zero | unverifiable | `uni-zero` | #198 eager vote |
| http-2b0 | uni-zero | unverifiable | `uni-zero` | #198 eager vote |
| http-a26 | uni-zero | unverifiable | `uni-zero` | #198 eager vote |

---

## Findings

### Q: "A. Mechanism map (code). Trace every path that assigns a session a feature, or attributes an observation to one … For each path, record which harness and transport can trigger it and what it writes."

**Answer**: Nine paths exist, in three layers.
- **Write-time, per row** (`observations.topic_signal` / `topic_source`): the paths marked R below.
- **Session-level** (`SessionRegistry.feature` and `sessions.feature_cycle`): the paths marked S.
- **Review-time, cycle to session**: path C, a join. **`cycle_events` has no `session_id` column**, so the cycle → session link is never written anywhere. It is rebuilt at review time from observation rows.

| # | Path | Code | Trigger (harness / transport) | What it writes |
|---|---|---|---|---|
| S1 | **col-022 cycle interception** | Hook client PreToolUse (matcher narrowed to `context_cycle`) → RecordEvent `cycle_*` → `handle_cycle_event` (`uds/listener.rs:2853`) | Any harness whose hooks fire PreToolUse for the MCP tool. Both transports (same `dispatch_request`) | `set_feature_force` → registry `Declared`. `sessions.feature_cycle` is updated on Set/Overridden. A `cycle_events` row (cycle_id, type, phase, goal) is written **with no session_id**, together with an observation row `hook=cycle_*` with `topic_source='declared'`. It runs **before** the MCP call executes. The MCP `context_cycle` handler (`mcp/tools.rs:4021`) writes only an audit row |
| S2 | **#519 re-registration** | `handle_cycle_event` Step 1b (`listener.rs:2903`) | `cycle_start` only, when the session is absent from the registry | `register_session(sid, None, Some(fc))`, then S1 sets `Declared`. No persisted trace beyond a tracing line |
| R1 | **vnc-030 cycle stamp** | Client `cycle-decoration.js` reads its tracker file (written on `cycle_start`, updated on phase_end, deleted on stop) and stamps **RecordEvent/RecordEvents frames only**. Server `apply_stamp_to_row` (`listener.rs:324`) | Any client that keeps the tracker (the Node hook client). Both transports (decoration happens before transport selection) | Row `topic_signal := stamp.topic`, `topic_source='declared'`. `apply_stamp` re-affirms `Declared` if the session is present, and is a no-op if it is absent. Tally and eager vote are skipped |
| R2 | **Precedence chain** for unstamped rows | `enrich_topic_signal_with_source` (`listener.rs:196`) | Unstamped RecordEvents and **every ContextSearch row** (UserPromptSubmit above the word threshold, SubagentStart). ContextSearch is never stamped | Order: registry `Declared` → `'declared'`; then a strict extraction (`looks_like_feature_id`, which needs a digit segment) → `'extracted'`; then `Inferred(Registered)` → `'registry-fill'`; then `Inferred(Voted)` → `'vote'`; else NULL |
| S3 | **#198 eager vote** | `record_topic_signal` + `check_eager_attribution` (≥3 signals and >60% share) → `set_feature_if_absent` (`listener.rs:1120-1140`) | Unstamped RecordEvents. The tally is fed from the **client's `event.topic_signal`, which uses the loose extractor** (`topic-signal.js` / `is_valid_feature_id`: any hyphenated token, no digit needed) | Registry `Inferred(Voted)`. `sessions.feature_cycle` persisted immediately |
| S4 | **#198 payload feature** | `payload.feature_cycle` → `set_feature_if_absent` (`listener.rs:1096`) | Unstamped RecordEvent carrying the field | Same as S3 |
| S5 | **Close resolution** | `process_session_close` (`listener.rs:2183`): `Declared` wins; else `majority_vote(tally)`; else `content_based_attribution_fallback` (runs `extract_topic_signal`, which is loose, over stored inputs); else the registered feature | Every **`Stop`** hook (Claude Code fires it at the end of **every turn**) and `SessionEnd` | `sessions.feature_cycle`, `ended_at` and `outcome`. It then **removes the session from the registry** (`drain_and_signal_session`). Later turns have no registry state until a SessionStart (startup/resume/compact/clear) or S2 |
| S6 | **Sweep** | `sweep_stale_sessions`: `Declared` wins, else vote | Runs at each close | `sessions.feature_cycle` for evicted sessions |
| S7 | **SessionStart registration** | `SessionRegister` (`listener.rs:790`), `feature` = `input.extra.feature_cycle` | SessionStart, all sources. Claude Code never sends `feature_cycle` | Registry `Inferred(Registered)`, feature None. The `sessions` row is `INSERT OR IGNORE` |
| C | **Cycle → session join** (`context_cycle_review`, "cycle_events-first") | `load_cycle_observations` (`services/observation.rs:311`) | Review time | Windows are start→stop (start→next start on a repeated start; an open start runs to *now*). Sessions = DISTINCT `session_id` having **any** row with `topic_signal = cycle_id` in a window, **whatever its `topic_source`**. All in-window rows of those sessions are then included. Fallback: `sessions.feature_cycle` (`load_sessions_for_feature`) |
| — | **Session-id resolution** | `session-id.js`: `input.session_id` → `cc-<sha256(transcript_path)[:16]>` → `ppid-<ppid>` | Every hook spawn | The frame `session_id`. ContextSearch sends the raw `input.session_id` |
| — | **`http-` prefix** | `prefix_session_id` (`http/router/observe.rs`) | `/observe` (cloud HTTP) only | Rewrites every hook session_id to `http-{sid}`. The UDS path keeps the raw id. The MCP path never prefixes |
| — | **MCP `session_id` param** (#1240) | `build_context_with_external_identity` | MCP tools, both transports | Audit, query_log and conditioning keyed on the param. It is never supplied, so the value is empty |

**Evidence**: code read at the cited lines. Also `merge-settings.js` HOOK_EVENTS (Stop registered; `.claude/settings.local.json` confirms), `build-request.js` (Stop → SessionClose), and `cycle-decoration.js` (`frameEvents` stamps RecordEvent/RecordEvents only).

**Recommendation**: Use this table as the reference for ass-112 and #1240. The two facts that matter most are that no durable cycle → session key exists (C) and that two extractors run in parallel: strict for rows (R2), loose for sessions (S3, S5).

### Q: "B. Measured accuracy (data) … Was it linked to a feature, and by which mechanism? … Is the link correct against ground truth? … What share of observations, query_log rows and cycle events are orphaned … or misattributed?"

**Answer**: Every session is linked to *something* (13/13). The link is correct only when the session declared a cycle.
- **Sessions**: 5/10 verifiable sessions are correct (50%). Declared sessions are 5/5; non-declared sessions are 0/5. All 8 non-declared sessions, including the 3 unverifiable ones, are linked to a **non-feature token**: `uni-zero` ×6, `claude-agent`, `rev-parse`.
- **Observations**:
  - Of 5,453 verifiable rows, 80.6% are correct, 2.9% misattributed and 16.3% orphaned.
  - Every `topic_source='declared'` row is correct.
  - Rows from the other sources are mostly wrong or NULL.

**Evidence**:

**B1. `topic_source` distribution.** All 5,550 rows come after the vnc-030 migration, so there is no pre-migration window.

| topic_source | Rows | Correct | Wrong | Orphan (NULL) | Unverifiable |
|---|---|---|---|---|---|
| declared | 4,271 (77.0%) | 4,271 (100%) | 0 | — | 0 |
| extracted | 266 (4.8%) | 123 | 140 | — | 3 |
| vote | 55 (1.0%) | 0 | 19 | — | 36 (all `uni-zero`) |
| registry-fill | **0** | — | — | — | — |
| NULL | 958 (17.3%) | 9 (ad hoc; no feature is correct) | — | 891 | 58 |
| **Total** | 5,550 | 4,403 | 159 | 891 | 97 |

- `registry-fill` never occurs, because Claude Code never sends a feature on SessionStart (S7).
- Of the 266 extracted values, 88 are decision IDs (`D-NNN`). Another 25 are filenames, model IDs and other tokens that pass `looks_like_feature_id`.
- That leaves 153 with a feature-ID shape, and some of those are other features mentioned in passing (for example nan-016 or vnc-030).

**B2. Session links applied to each table** (correct means `sessions.feature_cycle` is in the session's ground truth):

| Table | Rows | Correct | Wrong | Unverifiable | Other |
|---|---|---|---|---|---|
| observations | 5,550 | 4,921 (88.7%) | 532 (9.6%) | 97 | — |
| query_log | 308 | 262 (85.1%) | 36 (11.7%) | 10 | 0 rows with an empty session. **`phase` is NULL in 308/308**, because the UDS/HTTP ContextSearch path passes `None` (`listener.rs:1768`). query_log has no feature column, so feature comes only through `sessions` |
| injection_log | 612 | 558 | 38 | 5 | 11 with no session row (the session is before the window) |
| audit_log, MCP tool ops | 1,099 | — | — | — | **1,099/1,099 (100%) have `session_id=''`**. 290 of 639 `search_service` rows are also session-less (the MCP side) |

**B3. Cycle events.**
- **1,150/1,150 (100%) have no session_id.** That is by schema.
- Only the 28 events inside the window can be joined to a session, through `cycle_*` observation rows:
  - 27/28 match exactly one session's `cycle_*` row, with the right topic, to within 1 s.
  - 1/28 is a **phantom `cycle_start`** (bugfix-1226, 20:48:01). PreToolUse intercepted it, but the MCP call then failed (PostToolUseFailure: pool timeout) and was retried 8 s later. The cycle_event was kept and produced a second window.
- The interception caught all 27 MCP-acknowledged `context_cycle` calls in the window (27/27).
- The other 1,122 events (97.6%) have no recoverable session: their observations and sessions are gone from this store.
- Whole-history quality (154 cycles):
  - 140 cycle IDs are corroborated by git or an artifact directory; 14 are not (for example `nxs-631` and `1036-harness-wiring`).
  - **11 cycles end on a `cycle_start` with no stop.** Their windows run to *now*. nan-033 has a retro commit, so its work is done, but its window is still open.
- Cycle-review join (C) on the 4 cycles in the window, checked against the stored `cycle_review_index`; my re-simulation reproduces its record counts exactly:

| Cycle | Sessions joined | Correct | Records | Wrongly included |
|---|---|---|---|---|
| bugfix-1226 | 1 | 1 | 470 | 0 |
| bugfix-1227 | 1 | 1 | 447 | 0 |
| bugfix-1228 | 1 | 1 | 389 | 0 |
| vnc-051 | 3 | 2 | 3,239 | **http-178 (uni-zero), 28 rows**, pulled in by 2 `extracted` mentions of `vnc-051` |

  Session links are 5/6 correct (83%) and records 3,211/3,239 (99.1%) for vnc-051. For vnc-051 the stored summary says `session_count: 3` but `attribution.total_session_count: 2`.

**Recommendation**: Treat `topic_source='declared'` as the only trustworthy attribution today, with precision 4,271/4,271. Treat every non-declared session-level link as wrong until S3 and S5 are fixed (see E). Do not use `sessions.feature_cycle` for non-declared sessions in any metric.

### Q: "C. Scenario breakdown … harness … transport … concurrency … session lifecycle … session shape … Name the axes where linkage fails."

**Answer**: **Session shape is the failing axis.** Linkage fails for every non-declared shape. Concurrency is not the main failure mode: declared sessions were concurrent and still correct. Concurrency causes one failure class, at review-time join. The harness and transport axes cannot be answered from this data. Lifecycle (the per-turn drain) degrades the registry-dependent paths but not the stamp.

| Axis | Split | Sessions | Session link correct | Row outcome (correct / wrong / orphan) | Verdict |
|---|---|---|---|---|---|
| Harness | Claude Code / OpenCode | 13 / **0** | — | `source_domain` NULL in 5,550/5,550. All IDs are CC UUIDs | **OpenCode unanswerable (n=0)** |
| Transport | cloud HTTP / local UDS | 13 / **0** | — | All IDs `http-`. `cc-` 0, `ppid-` 0. `query_log.source='uds'` appears on 308/308 HTTP rows (it labels the dispatch path, not the transport) | **UDS unanswerable (n=0)** |
| Concurrency | ≥1 min overlap with another session / none | 12 / 1 | Concurrent: 5/10 verifiable. Declared concurrent 5/5. The one non-concurrent session (http-a26) is unverifiable | Session-keyed registry and stamp: **0 cross-session leaks at row level**. bugfix-1226 and bugfix-1227 windows overlapped for 4 min in different sessions and were separated correctly | **Fails only at join C**: 1 of 6 review session links (http-178 into vnc-051). Near miss: http-f6e mentioned `vnc-051` 8 min after its `cycle_stop` |
| Lifecycle: per-turn close | Stop drains the registry | 13/13 | — | Non-declared: every `vote` row falls within ~1 min of session start. After the first drain, rows are NULL or extracted, so the session-level link is **frozen at turn 1**. Declared windows: stamped RecordEvent rows 3,942/3,946 declared (99.9%). ContextSearch rows 321/548 declared (58.6%), with 152 extracted and 115 NULL. `sessions.ended_at` means "last close while registered" (for example, the last row came 48 h after `ended_at`) | Stamp immune. Registry paths degrade |
| Lifecycle: compaction | `compaction_events` 34 across 5 sessions (27 in http-24d) | 5 (3 declared, 2 not) | Unchanged by compaction: the 3 declared stay correct, the 2 non-declared stay wrong. Stamped rows stay `declared` across compactions | `sessions.compaction_count = 0` in 13/13, so the counter is lost | Stamp survives compaction |
| Lifecycle: resume | Same ID reappearing after a long gap (http-f6e: 48 h; http-2b0: 21 h) | 2 | Both remain `uni-zero` | Resumed segments are all NULL or extracted | No re-attribution on resume. Direct count unmeasurable (SessionStart is not persisted) |
| Lifecycle: evicted before `cycle_start` (#519) | — | unmeasurable | — | S2 leaves only a tracing log. All 5 declared sessions reach `Declared` registry rows right after `cycle_start` | Unanswerable from the store |
| Shape: declared protocol | 3 bugfix, 1 design, 1 delivery | 5 | **5/5** | 4,354 / 111 / 456 of 4,921 (88.5% / 2.3% / 9.3%). query_log 262/262 | Works |
| Shape: uni-zero | — | 6 (3 verifiable) | **0/3** (all `uni-zero`) | 23 / 31 / 265 of 319 verifiable. query_log 0/31 | **Fails** |
| Shape: research spike | ass-112 | 1 | **0/1** (`claude-agent`) | 17 / 17 / 170 of 204. query_log 0/5 | **Fails** |
| Shape: ad hoc | release | 1 | **0/1** (`rev-parse`, where no feature is the correct answer) | 9 correctly unlinked | **Fails** (spurious link) |

Cycle windows also leave out work that belongs to a feature:
- Post-`cycle_stop` work: **4/4 retro commits** (bugfix-1226/1227/1228 and vnc-051) landed after `cycle_stop`, in 342 rows of the declared sessions.
- Pre-`cycle_start` work in another session: http-1c4 committed `(#1226)` 5 min before bugfix-1226's `cycle_start`.

**Evidence**: `tl.py` interval overlap (30-min gap split), `seg.py`/`seg2.py` window segmentation, the `acc.py` tables, `sessions.ended_at` against the last observation, and `compaction_events`. All were run against the snapshot in scratch.

**Recommendation**: Name **session shape (non-declared)** and **review-time join under concurrency** as the failing axes. Record OpenCode (n=0) and UDS (n=0) as unanswerable. They need a store with that traffic before ass-112 can claim a "current state" for them.

### Q: "D. Surface vs practice. List every place where the code appears to link correctly but the data shows it does not, or does so only by accident … Classify each as a defect, a design gap, or acceptable for current needs."

**Answer**:

| # | Surface (what the code implies) | Practice (what the data shows) | Class |
|---|---|---|---|
| D1 | bugfix-832 B2 keeps command fragments out of attribution | The gate applies only to row `topic_signal` (R2). The session tally (S3), close vote and content fallback (S5) still use the loose extractor. 8/8 non-declared sessions are linked to non-feature tokens (`uni-zero` ×6, `claude-agent`, `rev-parse`). That gives 532 wrong observation links, 36 wrong query_log links and 38 wrong injection links (scored before the revision) | **Acceptable** for uni-zero, which has no feature. **Design question** for research spike and ad hoc: under free-form names, a name's shape cannot tell a feature from a token, so the question is whether inference should accept only cycle IDs declared in `cycle_events` |
| D2 | Cycle review attributes "sessions that worked on the cycle" | Join C admits a session on a single `extracted` mention inside the window. http-178 was joined into vnc-051 (28 rows, 2 mentions). The stored summary disagrees with itself (3 vs 2). 11/154 cycles have open windows that would absorb any future mention up to *now* | **Acceptable** (uni-zero pull-in is an accepted risk). **Design question**: select sessions by a durable key instead of by mention (see D4) |
| D3 | #1240: MCP tools condition on the harness session | 1,099/1,099 MCP audit rows carry no session. No MCP query_log rows exist. MCP-side phase, goal and histogram conditioning is dark. The `http-` namespace mismatch is moot in practice, because no MCP call supplies a session_id at all | **Design question** (known, #1240) |
| D4 | A cycle event is linked to its session | `cycle_events` has no session_id. The link is rebuilt from observation rows, so it disappears when those rows are purged: 1,122/1,150 events (97.6%) cannot be linked. Retention GC (`retention.rs:116`) deletes by `sessions.feature_cycle`, so D1 errors decide which activity is purged with which cycle | **Design question** |
| D5 | The registry holds a session's feature for its lifetime | Every Claude Code `Stop` (once per turn) drains it. Non-declared attribution is fixed at turn 1. In declared windows only 58.6% of ContextSearch rows are `declared`. `sessions.ended_at` and `compaction_count` do not mean what their names say (compaction_count is 0 in 13/13; 34 compactions occurred) | **Design question** (the per-turn drain is acknowledged in crt-052), including what `ended_at` and `compaction_count` should mean |
| D6 | The cycle window covers the feature's work | Retro work after the stop is excluded in 4/4 cycles, and pre-start work in sibling sessions is excluded (http-1c4, `#1226`) | **Design question** |
| D7 | Declared sessions are correct because of col-022 | They are, but http-12c was first eagerly voted to `uni-zero-bugfix` and persisted. It was corrected only because `set_feature_force` overrides. A session that is voted but never declares keeps the wrong value | **Acceptable** (col-022 override is the designed precedence). See D1 |
| D8 | Clean single-session reviews for the bugfix cycles | They are clean only because no concurrent session happened to mention the ID inside the window. http-f6e mentioned `vnc-051` 8 min after its stop | **Acceptable**. See D2 |
| D9 | col-022 interception records what the agent declared | Both rows are written on the hook path, at PreToolUse, before the MCP outcome is known. A failed call (pool timeout) and its retry left 2 starts for bugfix-1226 (#1123 at 20:48:01, #1124 at 20:48:09). Only the retry has a `cycle_start` observation row, so the timeout likely also hit that insert. Both starts carry the same cycle ID, so the extra start only splits one window in two | **Acceptable** |
| D10 | The strict gate (`looks_like_feature_id`) admits only feature IDs | It is legacy from strict naming. It would discard free-form names with no number (not measurable here: every cycle ID has a number), yet it admits `D-NNN` (88), filenames, model IDs and regex fragments (113/266 `extracted` rows) | **Design question**: replace shape checks on both paths with a declared-cycle-ID check |
| D11 | `query_log.phase` records the phase | NULL in 308/308, including 262 rows from declared sessions with active phases. This is by design for the UDS path (C-08) | **Design question** |
| D12 | `registry-fill` is an attribution class | 0 rows. Claude Code never supplies a feature on SessionStart | Acceptable |
| D13 | `query_log.source='uds'` | On 308/308 HTTP-transport rows | Acceptable (it is a dispatch-path label). Document it |

**Evidence**: as in B and C. Code refs: `listener.rs:196-260` (strict gate rows only), `:1120-1140` (loose tally → eager), `:2183-2330` (close vote and content fallback), `services/observation.rs:311-480` (join C), `session.rs:909` (drain), `mcp/tools.rs:4021` (MCP cycle writes only audit).

**Recommendation**: No defects to file. D1 (non-uni-zero shapes), D2, D3, D4, D5, D6, D10 and D11 are design questions for the OpenCode-support goals and ass-112. D3 and D4 both need a durable session key. D7, D8, D9, D12, D13, D1 for uni-zero and the uni-zero pull-in under D2 are acceptable.

### Q: "E. Baseline statement … one-paragraph measured baseline … Then list, ranked by impact on the cycle → session → feature link, the specific gaps that ass-112 and #1240 must close."

**Answer — measured baseline (replaces "Where we are" in goal #6493):**

> Measured on the main cloud store, 2026-12-30 → 2027-01-01. The sample is 13 Claude Code sessions, all over cloud HTTP, with 5,550 observations, 308 query_log rows and 28 cycle events; OpenCode and local UDS both have n=0. Attribution is deterministic only where an agent declares a cycle. In those 5 protocol sessions the col-022 interception caught 27/27 acknowledged `context_cycle` calls. It also recorded 1 phantom start, from a call that failed. The vnc-030 stamp attributed 4,271 rows, all of them correctly. 5/5 declared sessions carry the right feature, and 88.5% of their rows are correct (2.3% wrong, 9.3% unattributed). Everything else is inferred, and inference is wrong. 0/5 verifiable non-declared sessions (uni-zero, research spike, ad hoc) are linked correctly. 8/8 are linked to non-feature tokens taken from the first turn: `uni-zero`, `claude-agent`, `rev-parse`. Across all verifiable rows, 80.6% are correct, 2.9% misattributed and 16.3% orphaned. No cycle event carries a session: the cycle → session link is rebuilt at review time from topic-signal mentions. That join was 5/6 correct on the window's cycles. It pulled a concurrent uni-zero session into vnc-051. It leaves out retro work in 4/4 cycles. It cannot be rebuilt for the 97.6% of cycle events whose observations are gone. MCP tool calls carry no harness session at all (1,099/1,099).

**Ranked gaps** (impact on cycle → session → feature):

1. **No durable cycle → session key** (D4 and D2). Persist the hook's `session_id` on `cycle_events`, and change join C to select sessions by that key, or by `topic_source='declared'` rows, instead of any `topic_signal` mention. This closes misinclusion (http-178), the open-window risk (11 cycles) and loss after retention (1,122 events). Owner: ass-112.
2. **Session-level inference under free-form names** (D1). Design question: should the tally, the votes and the content fallback accept only cycle IDs declared in `cycle_events`, rather than any token whose shape passes? This matters for research spike and ad hoc sessions. uni-zero is out of scope (it has no feature). Owner: ass-112 / OpenCode-support design.
3. **MCP calls cannot see the harness session** (D3 / #1240). 100% of MCP writes, reads and `context_cycle` calls have no session. Fix as ass-114 D5 recommends: a harness `_meta` correlator plus the `http-` namespace fix. Owner: #1240 / ass-112.
4. **Per-turn registry drain** (D5 and D11). The ContextSearch rows, injection and query_log rows, and MCP conditioning all read a registry that `Stop` empties every turn. Either keep the registry entry across per-turn closes (the way crt-052 holds transcripts), or stamp ContextSearch frames on the client from the same tracker. Owner: ass-112.
5. **Declared-only coverage of the feature's work** (D6). Decide in ass-112 whether retro and pre-start work belong to the cycle. Today the window design excludes them by construction.
6. **Legacy strict gate on rows** (D10). Design question: replace `looks_like_feature_id` with the declared-cycle-ID check from gap 2, so that free-form names work and `D-NNN` or filenames are rejected.

D9 (double start on a failed and retried call) is acceptable and no longer ranked.

**Evidence**: B, C and D above.

**Recommendation**: Adopt the paragraph as-is for #6493. Give ass-112's acceptance bar a "current state" column from B2 and C: declared 5/5, non-declared 0/5, join 5/6, MCP session 0/1,099, OpenCode and UDS n/a.

### Note: what #703 AC-07 now considers measured

- **Accuracy on declared protocol sessions** (AC-07's denominator): **measured**, but with a small sample.
  - Stamped rows are 4,271/4,271 correct.
  - Sessions are 5/5 correct.
  - Rows, all sources together, are 88.5% correct.
  - For comparison, the heuristic on the same sessions: `extracted` rows are 83/189 correct (43.9%), and the loose eager vote put 1/5 sessions on a non-feature token before the declaration overrode it.
  - The "≥ heuristic baseline" condition holds.
- **"Heuristic fallback still attributes marker-less sessions"** (≥1 uni-zero, ≥1 research spike, ≥1 ad hoc): **measured and failed on correctness**. All three shapes are present (6 / 1 / 1) and all were *linked*, but 0/5 verifiable were linked correctly. This matches vnc-030's own warning that uni-zero vote matches are "token recall, not accuracy".
- **Before/after `topic_source` comparison**: **not measurable**. The snapshot has no pre-migration rows, so only the "after" side (B1) exists.
- Limits: 13 sessions over 2 days, Claude Code and HTTP only.

The human decides whether this closes #703. The declared-accuracy clause is satisfied. The fallback clause's "still attributes" is satisfied only literally.

---

## Unanswered Questions

- **OpenCode harness axis**: 0 sessions. No OpenCode store exists. This needs a store with OpenCode traffic.
- **Local UDS transport axis**: 0 sessions. All 13 are `http-`.
- **#519 eviction-before-`cycle_start` frequency**: S2 writes no persisted marker, so it cannot be measured from the store. It needs server logs or a counter.
- **Resume and compaction as distinct SessionStart events**: SessionStart is not persisted (the `sessions` insert is `INSERT OR IGNORE`). Resume is inferred only from ID reuse after a gap (n=2).
- **Before/after migration comparison (AC-07)**: there are no pre-vnc-030 observation rows in the store.
- **Why registry state in declared windows flips between `Declared` and absent within minutes** (http-24d). The data fits per-turn drain followed by SessionStart re-registration and then a stamp re-affirm. Neither Stop nor SessionStart is persisted, so this is not confirmed.
- **Where the observation table's 2-day horizon comes from**: retention GC, or an import/restore around PR #1224. Not determined. It bounds every denominator here.

## Out-of-Scope Discoveries

- **The SubagentStart goal-present branch returns before it records an observation** (`listener.rs:1365-1440`). SubagentStart rows are therefore a sample biased toward registry states that have no goal. It may distort `agents_spawned` and related metrics (compare UMX-2). Not measured.
- **`topic_deliveries.total_tool_calls = 0` in 4/4** topics, even though those topics have 447–2,553 observations each. A likely counter defect.
- **Retention GC keys on `sessions.feature_cycle`**. Sessions mislinked by D1 (`uni-zero`) are never collected with a real cycle. Their activity survives or is purged by the NULL/age path only.
- **Corrections inherit the original entry's `feature_cycle`**. 37 of 76 entries created by `context_correct` in the window carry an older or empty feature_cycle. All 33 of the new non-correction entries carry the active cycle. This matters for SL1 ("learning attributed to the work that produced it"). A candidate for a small spike.
- **The cycle-review summary disagrees with itself**: vnc-051 stores `session_count: 3` and `attribution.total_session_count: 2`.
- **14/154 cycle IDs are not corroborated by git or an artifact directory** (for example `nxs-631` and `bugfix-871`). There may be typos in declared IDs. The cycle ID is agent-typed and never validated.

## Recommendations Summary

- **A**: Use the mechanism table as the reference. The two decisive facts are that `cycle_events` has no session_id, so cycle → session is rebuilt at review, and that rows use a strict extractor while sessions use a loose one.
- **B**: Trust only `topic_source='declared'` (4,271/4,271 correct). Session links are 5/10 correct, 5/5 declared and 0/5 non-declared. Rows are 80.6% correct, 2.9% wrong and 16.3% orphaned. MCP rows are 0/1,099 session-linked.
- **C**: The failing axes are non-declared session shape and the review-time join under concurrency. Concurrency does not cause row-level failures. The stamp survives compaction and the per-turn drain; the registry-dependent paths do not. OpenCode (n=0) and UDS (n=0) are unanswerable.
- **D** (revised): No defects. D1 (non-uni-zero), D2, D3, D4, D5, D6, D10 and D11 are design questions for the OpenCode-support goals and ass-112. D7, D8, D9, D12, D13 and uni-zero pull-in are acceptable.
- **E**: Adopt the baseline paragraph for #6493. Close the gaps in rank order: (1) a durable cycle_events.session_id and a declared-only join; (2) inference that accepts only declared cycle IDs; (3) #1240 harness session on MCP; (4) keep the registry across per-turn Stop, or stamp ContextSearch; (5) a decision on retro and pre-start scope; (6) replace the legacy strict gate with the declared-ID check.
- **#703**: Declared-session accuracy is measured and passes. Fallback correctness is measured and fails (0/5). Before/after cannot be measured. The human decides on closure.
