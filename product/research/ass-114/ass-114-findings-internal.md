# FINDINGS (internal track): rmcp 3.x / MCP 2026-07-28 opportunity evaluation

**Spike**: ass-114 (GH #1238), internal track
**Date**: 2026-12-31
**Approach**: evaluation (code read, agent/skill definitions, Unimatrix entries, live tool-call probes from this session)
**Confidence**: directional. No PoC, no edits to `crates/`.
**Questions covered**: D (full), G-internal, internal cost and #1229 overlap for E and F.

Unimatrix entries consulted: #6196, #6240, #6251, #1898, #4692, #4301, #5398, #6178, #5394, #6167 (resolved to #6182).

**Evidence limits.**
- The live store is the cloud server reached through the bridge (`remote.json` → `https://…/v1/unimatrix`). This environment has no read-only copy of its `query_log` or `observations` tables, so usage frequencies come from agent and skill definitions, and payload sizes come from code constants and live calls made in this session. Measured values are tagged [M], code-derived values [C], and estimates [E].
- **Correction to SCOPE:** the surface is **15 tools**, not 18 [C] (`mcp/tools.rs`: search, lookup, store, get, correct, tag, deprecate, status, briefing, quarantine, enroll, cycle_review, edge, cycle, graph).
- **Correction to ass-107 B2:** `client_type_map` no longer exists. It was removed by vnc-014 / bugfix-1083 (#6196). `client_type` is now read from `peer_info()` at tool-call time (`server.rs:558`).

---

## Findings

### Q: D. "How do Unimatrix's tools and our agents use the wire today, and where does it fall short?"

**Answer**: Unimatrix uses MCP as a request/response tool channel and nothing more:
- one capability (`enable_tools`);
- text-only results;
- no `structuredContent`, `outputSchema`, annotations, resources, prompts, progress or notifications.

Proactive delivery, which is the product's push value, goes entirely around MCP, through the hook client posting to `/v1/{slug}/observe`. The shortfalls are below.

**Evidence**:

1. **JSON-in-text returns.** Every tool returns `CallToolResult::success(vec![Content::text(..)])` [C] (`mcp/response/*.rs`, `graph_read.rs`, `distill_handler.rs`). `format` (summary | markdown | json) selects a text rendering, and `json` is `serde_json` serialized into a text block. No tool sets `structured_content` or `output_schema`, and none carries tool annotations [C].
   - Tool errors are mostly JSON-RPC errors (69 `ErrorData::from` sites in `tools.rs`), not `isError` results. Only 3 `CallToolResult::error` sites exist [C].
   - The `json` renderings already come from serde structs, so a structured payload exists in memory for most tools. Emitting it as `structuredContent` is a rendering change, not a data-model change.

2. **The default `context_get` format wastes a round trip.**
   - `context_get` defaults to `summary`, which returns one line: `#id | title | category | [tags] | edges…`, with no content [C] (`response/entries.rs:30-41`; `parse_format` defaults to `Summary`).
   - The Step 0 template copied into 19 of the 21 `.claude/agents/uni/*.md` files tells agents to call `context_get({"id":…, "agent_id":…})` without a format [C]. Of the 27 `context_get` call sites in agents, skills and protocols, 10 pass `"format":"markdown"`.
   - **[M] This session:** six template-style `context_get` calls returned titles only, and the same entries then had to be re-fetched with `format:"markdown"`. Every agent that follows Step 0 literally pays one wasted call per entry.

3. **Briefing and search payload size.**
   - **Briefing** [C][M]:
     - It always returns a fixed-width index table of up to 20 rows (`response/briefing.rs`). The 16-row briefing in this session was about 2.4 KB.
     - The table is the cheapest read on the surface, but it carries only snippets, so it forces N follow-up `context_get` calls; see item 2.
     - `max_tokens` (default 3000) is validated and then **not enforced**. The schema says so.
   - **Search with `format:"json"`** [M]: at `k=3` it returned about 9.5 KB, because full content is inlined.
   - **Hook injection** [C] is capped well below these sizes:
     - `MAX_INJECTION_BYTES = 1400` per UserPromptSubmit or SubagentStart (`uds/hook.rs:63`);
     - `MAX_COMPACTION_BYTES = 8000` for PreCompact (`uds/listener.rs:383`).

4. **The 15-tool surface and its description load** [C], measured from the `tools.rs` literals and the doc comments on the params structs:
   - Tool descriptions total 9,524 chars. **`context_graph` alone is 5,891 chars (62%).** The next largest are `context_cycle_review` (655) and `context_edge` (421).
   - Param doc comments total about 11.2 K chars. The largest are GraphParams (2,181, 22 fields), CycleParams (1,686), RetrospectiveParams (1,684) and GetParams (1,405).
   - A full `tools/list` is therefore about 30–40 K chars of JSON, roughly 8–10 K tokens [E].
   - In Claude Code the tools are **deferred** behind ToolSearch, as observed in this session. Agents load 4 schemas in Step 0 (`briefing`, `get`, `lookup`, `search`), about 8 K chars [M], so the full-list cost lands only on clients that load every schema eagerly. Which clients do that is an external-track question (B).
   - **Description drift (pattern #4301), confirmed:**
     - The `session_id` param doc on every tool says "provided by hooks, not agent-reported". No hook or bridge code fills it: `updatedInput` and `session_id` injection are absent from `hook-client/*.js`, and the bridge forwards params verbatim (`lifecycle.js`) [C]. The doc is false.
     - Item 5 explains why that matters.

5. **The MCP tool path is blind to the hook session.** This is the largest functional gap, and it is not a wire-capability gap.
   - Hook state, kept per harness session in `SessionRegistry`, feeds the MCP read and write paths only through the tool's `session_id` param: `current_phase_for_session`, `get_category_histogram`, `get_state` for briefing query derivation, `record_confirmed_entry`, and the feature and phase stamping on store [C] (`tools.rs:558-571, 745-792, 1030-1045, 1895-1935`).
   - Agents are never given their session id. No agent, skill or protocol mentions it [C]. So the MCP-side phase, histogram, goal and feature conditioning is effectively dark for agent calls.
   - **Over HTTP it would miss even if supplied.** `/observe` rewrites every hook session id to `http-{sid}` before registry use (`http/router/observe.rs:139-160`). The MCP path stores the raw param and does not prefix it (`server.rs:546-551`; there is no `"http-"` in `mcp/`). The join key never matches in cloud mode [C].
   - ass-111 S6 verified that harnesses set `_meta` correlators the LLM cannot write: `claudecode/toolUseId` (per call) and `ai.opencode/sessionID` (per session). The bridge forwards `_meta` verbatim today.

6. **Hook and injection path versus MCP-native push.**
   - Proactive delivery uses three sync hooks:
     - UserPromptSubmit → `ContextSearch`;
     - SubagentStart → `ContextSearch`;
     - PreCompact → `CompactPayload`.

     Each is a single `POST /v1/{slug}/observe` with `Accept: text/plain`, and the hook stdout becomes `additionalContext` [C] (`hook-client/build-request.js`, `index.js:253`).
   - The fire-and-forget hooks are SessionStart (register), Stop (close), Pre- and PostToolUse (observations, `context_cycle` interception) and transcript deltas.
   - Nothing in MCP puts server content into model context unprompted:
     - resources and subscriptions inform the client, not the model;
     - prompts are user-invoked;
     - sampling is deprecated (SEP-2577);
     - SEP-2260 restricts server-initiated messages to in-request windows.

     So **the hook path cannot be replaced by MCP push** under either spec. MCP improvements help only the pull path that agents use (briefing, get and search).

7. **Server instructions.**
   - They are used: `SERVER_INSTRUCTIONS_DEFAULT` is about 380 chars and config-overridable (`server.rs:191, 333-344`).
   - They are generic ("search… store…"). They say nothing about the conventions agents actually trip on, which live only in CLAUDE.md:
     - `format:"markdown"` for full content;
     - `agent_id` as the bare persona;
     - integer `id`;
     - that `context_briefing` returns an index to follow up with `context_get`.
   - Non-repo clients (Codex, OpenCode, the future claude.ai connector) do not get CLAUDE.md, so instructions are their only orientation.

**Recommendation**:
- Treat **D2, D4-drift and D7 as zero-spec fixes**. They need no rmcp 3.x capability and cost XS:
  - make `context_get` return content by default, or have Step 0 pass `format:"markdown"`;
  - fix the `session_id` param doc;
  - put the CLAUDE.md MCP conventions into server instructions.
- Treat **D5 (session correlation via harness `_meta`, plus the `http-` namespace fix)** as the highest-value internal opportunity. It works on `2025-11-25` today, because `_meta` already passes through the bridge, and it does not need stateless serving.
- Treat **D1 (`structuredContent` and `outputSchema`)** as a contract-changing enhancement whose value depends on client consumption (B). Its internal cost is medium.
- Do not pursue MCP-native push as a replacement for hooks (D6).

### Q: G-internal. "Map the hook-client ↔ server path (search, injection, observe, briefing, PreCompact) and the MCP tool path. Identify every session dependency. State what stateless serving would change or break for each, and the internal value/feasibility view."

**Answer**: There are two independent paths and two independent kinds of "session":
- the **MCP transport session** (`Mcp-Session-Id`), used only by the HTTP MCP path;
- the **harness session** (the Claude Code / Codex / OpenCode `session_id`), used by hooks and keyed in the in-memory `SessionRegistry`.

Stateless `2026-07-28` serving removes only the first. The hook path is already stateless on the wire. The application-level state (`SessionRegistry`) is untouched by the spec, and it is what actually bounds restart resilience and scale-out.

**Path map** [C]:

| Path | Who speaks HTTP | Wire | Session carrier |
|---|---|---|---|
| Hooks: search/injection (UserPromptSubmit, SubagentStart), PreCompact, SessionStart/Stop, Pre/PostToolUse observe, transcript delta | `hook-client` (one process spawn per hook event) | `POST /v1/{slug}/observe`, bearer per request, HookRequest JSON body (`unimatrix_engine::wire`) | Harness `session_id` in the body (`session-id.js` precedence: `input.session_id` → `cc-<hash(transcript_path)>` → `ppid-`), rewritten to `http-{sid}` server-side |
| Hooks, local mode | hook-client → `unimatrix.sock` (length-framed) | UDS, per-request connection | Same body `session_id`, unprefixed |
| MCP tools, cloud mode (**all three harnesses**) | **Our Node bridge** (`mcp-bridge.js`). Claude Code, Codex and OpenCode all launch `unimatrix mcp-stdio` (`mcp-entry.js`, `opencode-install.js`) and speak stdio only | Streamable HTTP via rmcp `StreamableHttpService` + `LocalSessionManager` (`http/router.rs:355-378`) | `Mcp-Session-Id`, minted at initialize, replayed by `http-session.js` |
| MCP tools, local mode | Rust byte bridge (`bridge.rs`) → `unimatrix-mcp.sock` | One rmcp `serve()` per UDS connection, cap 32 (`uds/mcp_listener.rs`) | The connection itself |
| claude.ai connector (future, #1014) | claude.ai directly | Streamable HTTP + OAuth | Whatever claude.ai negotiates; the only planned non-bridge HTTP client |

**Session dependencies and the stateless delta:**

| # | Dependency | Where | Today | Under stateless 2026-07-28 |
|---|---|---|---|---|
| S1 | `Mcp-Session-Id` + rmcp `LocalSessionManager` | `http/router.rs`, `http-session.js` | Required on every post-init HTTP MCP call. A session-less post gets 422 (#6178) | **Removed** for stateless callers. Legacy callers still need it |
| S2 | #830 keep-alive (4 h server TTL) + bridge self-heal (404 / timeout single-flight re-init, 2.5 h proactive dormancy reconnect, never-null restore) | `router.rs:39-54, 366-367`; `lifecycle.js` | Exists only because S1 exists. It is the source of #830, #839, #842, #847, #872 and #1081 (patterns #5398, #6178, #5394) | **Obsolete** for stateless callers: nothing to evict, re-init or restore. The whole heal tier becomes dead code once no legacy HTTP caller remains |
| S3 | Bounded session table, #1145 (session bound to the opening token) | #1229 scope A | Needed against session-flood DoS and session-ID replay with another token | **Moot** for stateless callers: the bearer is checked per request (`auth.rs`), with no table and no cross-token replay. Still needed for legacy |
| S4 | `server/discover` probe → 422 (#1129) | bridge `dispatch.js`; rmcp 1.7 stateful | Claude Code 2.1.358 already sends `server/discover` before `initialize` (#6182), gets 422, falls back | The probe **succeeds** if the server advertises 2026-07-28. That makes Claude Code itself switch to stateless *through the bridge*, so see S8 |
| S5 | `peer_info()` → `client_type` (vnc-014, #6196) + `initialize` override (#6240) | `server.rs:558, 1219-1230`; `mcp/client_type.rs` | Populated by the handshake on stdio, UDS and stateful HTTP. Over the bridge it is always `unimatrix-mcp-bridge` (#1135) | `peer_info()` is expected to be `None` (ass-107; unverified). Needs a fallback to per-request `_meta` clientInfo. **Small:** one function, because no map remains to replace. Side effect: a stateless request carries the *harness's* clientInfo, which would fix #1135 for free if the bridge stops stamping |
| S6 | Bearer → `ResolvedIdentity` / `cap_ceiling` | `auth.rs`; `mcp/cap_ceiling.rs:42` (reads `http::request::Parts` extensions per request) | Per request already | **No change expected** (ass-107 B3). Mandatory test in both modes |
| S7 | Harness session state in `SessionRegistry`: injection history (implicit helpful/flagged signals at close), co-access dedupe (`coaccess_seen`), `current_phase`, `current_goal`, feature attribution, topic-signal vote, category histogram, rework events, confirmed entries, transcript buffer | `infra/session.rs:147-196`; written by hooks (`uds/listener.rs dispatch_request`), read by MCP tools only via the `session_id` param | In-memory, per slug, per process. Lost on restart. Partial recovery: `sessions` / `injection_log` / `query_log` rows persist; goal resume on SessionRegister; #519 re-register on `cycle_start` | **Unchanged.** The spec does not touch it. This is application affinity, keyed on harness session and slug, not MCP session |
| S8 | Bridge protocol translation | `lifecycle.js`, `http-session.js` | Forwards the harness's method and params verbatim. Stamps `clientInfo.name` on initialize. Sends `Mcp-Session-Id` / `MCP-Protocol-Version` only when known | Forwarding 2026-07-28 traffic needs bridge work: set the SEP-2243 `Mcp-Method`/`Mcp-Name` headers, which the harness cannot set over stdio; send `MCP-Protocol-Version` without a captured initialize; disable heal paths that assume an `initMessage`. **Constraint:** the hook client is about 75 B under its stripped-size cap (#1129, cap ADR #6153), so any bridge change needs a human cap decision |
| S9 | MCP `session_id` tool param → S7 | `tools.rs` (113 refs) | Agent-declared. Never supplied in practice (D5), and namespace-mismatched over HTTP | **Unchanged**, but 2026-07-28's per-request `_meta` is the natural carrier for a harness session correlator (D5). That does not require stateless serving |

**What stateless serving would change** (internal view):
- **Latency:**
  - It removes the initialize round trip at bridge cold start.
  - It removes the post-dormancy reconnect: today a first call after a silent eviction can burn the connect deadline before healing. #6182 documents an initialize timeout at about 18 s in the stall case.
  - The hook path is unchanged; it is already one POST per spawn.
- **Connection count:** unchanged. The bridge already opens a fresh pinned socket per request (`agent:false`, `http-session.js`). The server-side session table goes away for stateless callers.
- **Scale-out:** low marginal value.
  - Routing is already by URL slug, and that is stateless-compatible.
  - S7 is process-local per slug, so hooks and MCP calls for one harness session must still reach the process holding that slug.
  - ass-111's "project-placed cells" already make the project the placement unit. Round-robin *within* a slug needs S7 externalized first, and stateless MCP does not do that.
- **Restart and reconnect resilience:** it eliminates the restart → 404 → re-init cycle on the MCP path. It does **not** restore S7 phase, histogram and injection history after a restart. That gap remains and is application work.
- **Attribution and conditioning by session:**
  - The `client_type` fallback (S5) is small.
  - Per-session conditioning (S7/S9) is no worse than today, because it never depended on `Mcp-Session-Id` (#4388).
  - The real cost is building the `_meta` correlator (D5), and that is worth doing in either mode.

**Value proposition (internal):** stateless serving's main internal value is **retiring the session-path defect class (S1–S4)** and the code that guards it:
- the bridge heal tier;
- keep-alive tuning;
- session-table bounding;
- token binding.

The record supports this: 8 issues in about 2 months on that path (#830, #839, #842, #847, #872, #1081, #1129, #1145). It is not a scale-out enabler for Unimatrix as built.

**Feasibility (internal):** feasible, at a modest internal cost, and **not gated on harness GA in the way ass-107 assumed**:
- For HTTP the harnesses are never our clients. Our bridge is, so the bridge can adopt the new wire on our schedule while still speaking `2025-11-25` over stdio to the harness.
- The cost is:
  - server: enable 2026-07-28 alongside legacy, plus the `_meta` `client_type` fallback;
  - bridge: translation or forwarding (S8), plus a size-cap decision;
  - a two-mode wire-contract and parity matrix.

  That fits ass-107's "1–2 sessions" estimate for the server side, plus about one session for the bridge [E].
- **Hard precondition for #1229:** because Claude Code already probes `server/discover` (S4), whatever rmcp 3.x answers to that probe in legacy mode decides whether Claude Code switches to stateless through an unprepared bridge the day #1229 merges. Whether rmcp 3.x answers it in legacy mode needs a source read or a test (see Unanswered).

**Recommendation**:
- Re-aim the ass-107 trigger. Replace "Claude Code GA on 2026-07-28" with three conditions:
  - **(a)** the bridge supports stateless forwarding;
  - **(b)** the server has the `_meta` `client_type` fallback;
  - **(c)** the external track confirms the semantics of rmcp 3.x 2026-07-28 serving.

  The claude.ai connector (#1014) is the only direct-HTTP client whose spec support matters.
- Classify stateless serving as **evaluate (needs PoC)**: a bridge-plus-server two-mode PoC. Its value case is defect-class retirement, not scale.
- Do not count S7 restart resilience or horizontal scale as stateless benefits. If they matter, they need their own spike (externalize `SessionRegistry`).

### Internal cost and #1229 overlap for E and F

#1229 code areas [C]:
- `Cargo.toml` pins;
- `server.rs` (`ServerHandler` impl, `initialize` override, `get_info` / `ServerCapabilities`, `build_context_with_external_identity` reading `RequestContext`);
- `http/router.rs` (`McpAdapter`, `LocalSessionManager`, keep-alive, `StreamableHttpServerConfig`);
- `mcp/client_type.rs`, `mcp/cap_ceiling.rs`;
- `mcp/tools.rs` (146 `rmcp::` refs, mostly `CallToolResult` / `Content` / `ErrorData`);
- `mcp/response/*.rs`, because `structured_content` becomes `Value` in 3.0;
- `uds/mcp_listener.rs`;
- 25 non-test files that reference `rmcp::`;
- bridge `http-session.js` / `dispatch.js` for #1129 and #1145.

| Candidate | Capability | Internal cost | Touches #1229 code? | Needs stateless? | Internal note |
|---|---|---|---|---|---|
| `server/discover` legacy-fallback regression test | 2026-07-28 negotiation | XS | **Yes**: same path as #1129 | No | Guards S4. **Fold in.** Not a contract change, and it protects the "every client behaves as today" done-criterion |
| #1129 redesign against 3.x probe behavior | n/a | XS | Yes | No | The 3.x response to the probe may no longer be 422. Decide suppression against the real 3.x response, not the 1.7 status code. **Fold in** (it is already in scope) |
| `_meta` reaches handlers (test only) | `RequestContext.meta` (3.0 `RequestMetaObject`) | XS | Yes: the 3.0 meta type change lands here | No | Keeps D5 cheap later. **Fold in the test only**, with no behavior change |
| `context_get` default format / Step 0 template | none (our contract) | XS | No | No | Fast-follow, or a docs-only fix in agent definitions now |
| Fix `session_id` param docs (#4301 drift) | none | XS | Description strings only | No | Changes `tools/list` text. Fast-follow, to keep #1229 byte-neutral on the contract |
| Server instructions content | `instructions` | XS | No (config / const) | No | Ship anytime |
| Tool annotations (`readOnlyHint` / `destructiveHint` / `idempotentHint` / `title`) | 2025-11-25 tool annotations | XS (15 `#[tool]` attrs + `tools/list` snapshot) | Adjacent (the same attributes the macro migration touches) | No | Additive contract change. Near-zero marginal cost. Keep **out** of #1229 per the no-contract-change decision; first fast-follow. Value depends on client use (B) |
| Harness `_meta` session correlator + `http-` namespace fix | `_meta` (both specs) | S–M (server join PreToolUse `tool_use_id` ↔ MCP `claudecode/toolUseId`; OpenCode `sessionID` direct) | Partly (`build_context`) | No | Highest internal value (D5). Behavior change, so not #1229 |
| `structuredContent` + `outputSchema` | SEP-2106 / 2025-06-18+ | M (15 tools, about 11 formatter files; the serde structs exist) | Partly (the 3.0 `structured_content: Value` type) | No | Contract change. Not a fold-in. Value gated on B |
| `context_graph` description slimming | none | S | No | No | 62% of description text. Fast-follow with the #4301 audit |
| Progress for `context_cycle_review` | progress notifications | S | No | No (legacy SSE) | Only the long-running tool. Gated on B |
| MRTR elicitation (enroll / quarantine / deprecate confirm) | SEP-2322 | M | No | **Yes** (2026-07-28 only) | **Security:** elicited answers are client- or user-supplied and must never stand in for capability checks (principle 3). Write surface |
| Entries as resources / `resource_link` in search | resources | M | No | No | New read surface. Overlaps `context_get`. Gated on B |
| Cache hints (`ttlMs` / `cacheScope`) | SEP-2549 | S after stateless | No | Yes | `tools/list` is static per binary, so the internal value is low |
| `list_changed` notifications | notifications | n/a | No | No | Static tool set. No internal value |
| Tasks | SEP-2663 | M | No | No | Not an orchestrator. No internal value beyond the cycle_review progress case |
| MCP Apps | SEP-1865 | L | No | No | mtx-phase only. Render surface needs its own security review. Decline for now |
| Stateless serving | SEP-2567 / 2575 | M (server 1–2 sessions + bridge about 1 + size-cap decision) | Builds on #1229 | n/a | See G. Evaluate via PoC |

**F recommendation (internal):** fold in only the three contract-neutral items:
1. a `server/discover` legacy-fallback regression test;
2. #1129 decided against the actual rmcp 3.x probe response;
3. a test that request `_meta` reaches tool handlers.

This leaves the #1229 decision not to change the tool contract intact. Tool annotations are the only contract change with near-zero marginal cost, and they should be the first fast-follow, not a fold-in.

---

## Unanswered Questions

- **How does rmcp 3.x answer `server/discover` in legacy session mode?** Does it advertise 2026-07-28 by default? This decides whether Claude Code 2.1.358+ goes stateless through the bridge as soon as #1229 merges (S4). It needs an rmcp source read (external track) or a test during #1229 design. A PoC is out of scope here.
- **Is `peer_info()` `None` for stateless requests in rmcp 3.x, and does a strict 3.x server require the SEP-2243 `Mcp-Method`/`Mcp-Name` headers?** The answer sizes the bridge work in S8. External track or PoC.
- **Does Claude Code expose its session id to a stdio MCP server process (env or `_meta`)?** If it does, the bridge could stamp a session correlator directly instead of the server joining on `toolUseId`. External, and harness-specific.
- **Measured usage mix** (tool-call frequency, format distribution, how often `session_id` is supplied, payload percentiles). This needs read-only access to the live store's `query_log` and `observations`, which this environment lacks. Recommend a read-only snapshot if E's ranking needs numbers.

## Out-of-Scope Discoveries

- **The MCP↔hook session join is broken twice over** (D5): the param is never supplied, and over HTTP the namespaces differ (`http-{sid}` vs raw). The MCP-side phase, histogram and goal conditioning designed in crt-025, crt-026, col-028 and crt-046 is likely inert for cloud agent calls. Worth a bug or spike on its own, independent of rmcp.
- **`SessionRegistry` is the real restart and scale-out constraint** (S7). Externalizing it, or reconstructing it from persisted `sessions` / `injection_log` / `observations` on restart, would be a separate spike if personal-cloud HA matters.
- **Stale prior art:** ass-107 B2 (`client_type_map`) and pattern #4699's "~3 files" both predate vnc-014 / bugfix-1083. The map is gone, and the rmcp coupling spans 25 non-test files.
- **Hook-client size cap** (about 75 B headroom) is a gating constraint on *any* bridge-side wire adoption. It needs a human decision before stateless or `_meta` stamping work is scoped.

---

## Recommendations Summary

- **D**: The wire is tools-only and text-only. Fix the three zero-spec gaps now (`context_get` default or Step 0 `format:"markdown"`; the false `session_id` param doc; server instructions carrying the CLAUDE.md conventions). Treat the harness `_meta` session correlator plus the `http-` namespace fix as the top internal opportunity (it works on 2025-11-25). Treat `structuredContent`/`outputSchema` as a medium-cost contract change gated on client support. Do not replace hooks with MCP push; no spec path pushes into model context.
- **G-internal**: Stateless serving removes only the MCP transport session (S1–S4) and the bug class around it. It leaves `SessionRegistry` (S7) untouched, so the scale-out and restart gains are small. It is feasible on our schedule, because the bridge, not the harness, is the HTTP client. Re-aim the trigger at (a) bridge readiness, (b) a `_meta` `client_type` fallback, and (c) confirmed rmcp 3.x semantics. Classify it **evaluate (needs PoC)**.
- **E (internal cost)**: The XS items are annotations, docs, instructions and the `context_get` default. The S–M items are the `_meta` correlator, `structuredContent`, resources and MRTR. MRTR and Apps carry write or render security notes. Cache hints, `list_changed` and Tasks have no internal value.
- **F**: Fold into #1229 only (1) a `server/discover` legacy-fallback regression test, (2) #1129 decided against real 3.x probe behavior, and (3) a test that request `_meta` reaches handlers. Keep tool annotations as the first fast-follow, which leaves the no-contract-change decision intact.
