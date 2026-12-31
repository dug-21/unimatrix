# FINDINGS: rmcp 3.x / MCP 2026-07-28 opportunity evaluation

**Spike**: ass-114 (GH #1238). Synthesis of `ass-114-findings-internal.md` (D, G-internal, internal costs) and `ass-114-findings-external.md` (A, B, C, G-external)
**Date**: 2026-12-31
**Approach**: evaluation
**Confidence**: directional. No PoC. Client claims are dated 2026-12-31 unless stated otherwise.

Unimatrix: the synthesis step used the input files only. The internal track consulted #6196, #6240, #6251, #1898, #4692, #4301, #5398, #6178, #5394 and #6182.

**Corrections to prior art that this synthesis relies on:**
- The tool surface is **15 tools**, not 18 (internal).
- `client_type_map` **no longer exists**. vnc-014 / bugfix-1083 removed it (#6196). `client_type` is now read from `peer_info()` when a tool is called (`server.rs:558`). ass-107 B2 and the external track's "breaks `client_type_map` attribution" are both stale on this point. The real impact is set out under Tension resolution below.
- ass-107 said "`LATEST` is still `2025-11-25`" and "all real callers are legacy". Neither holds any more. rmcp `LATEST` has been `2026-07-28` since 3.5.0 (2026-09-28). Claude Code and OpenCode now negotiate `2026-07-28` by default (external).
- Pattern #4699 says the rmcp coupling is "~3 files". It is 25 non-test files (internal).

---

## Tension resolution: what actually breaks if #1229 ships on rmcp 3.x defaults

**The external claim.** rmcp 3.x advertises `2026-07-28` by default. `supported_protocol_versions()` returns `KNOWN_VERSIONS`, and rmcp serves 2026-07-28 statelessly whatever `legacy_session_mode` is set to. So Claude Code (≥2.1.274 on HTTP, ≥2.1.292 on stdio) and OpenCode (≥v2.4.0) would move to the stateless wire on deploy.

**The internal correction.** The harnesses are never our HTTP clients. All three launch `unimatrix mcp-stdio` and speak stdio to our Node bridge (`mcp-bridge.js`), and the bridge forwards their methods and params verbatim to the server.

Claude Code 2.1.358 already sends `server/discover` before `initialize` (#6182). Today it gets a 422 and falls back (S4). With 3.x defaults, the probe succeeds, and Claude Code goes stateless through a bridge that was not built for it.

This also resolves the internal track's first unanswered question: rmcp 3.x does advertise 2026-07-28 to that probe in legacy mode.

**What depends on `Mcp-Session-Id` or `peer_info` today (internal S1–S9), and what happens under 3.x defaults:**

| Dependency | Depends on | Effect if #1229 ships with defaults |
|---|---|---|
| S1 `LocalSessionManager` and `Mcp-Session-Id` | MCP session | Stateless callers send no session id. Legacy paths still need one |
| S2 #830 keep-alive and the bridge heal tier (404 / timeout re-init, dormancy reconnect, never-null restore) | MCP session | **Likely breaks.** The heal paths assume a captured `initMessage`, and stateless traffic has none. The bridge sends `MCP-Protocol-Version` only when it captured an initialize, so stateless forwards would go out without it |
| S3 #1145 session bound to the opening token | MCP session | Moot for stateless callers, since the bearer is checked on every request. Still needed for legacy callers |
| S4 `server/discover` → 422, with #1129 suppression | rmcp 1.7 behaviour | **Changes.** The probe succeeds, so #1129's suppression logic, which keys on the 422, no longer matches |
| S5 `peer_info()` → `client_type`, and the `initialize` override (#6240) | Handshake | **Changes value.** Stateless requests have no `initialize`, so the #6240 override does not run. On rmcp ≥3.14, `peer_info()` reports per-request `_meta.clientInfo` (PR #1615). Below 3.14 it reports the placeholder `rmcp`. Over the bridge today it is always `unimatrix-mcp-bridge` (#1135). Under defaults, `client_type` would therefore flip to the harness name (≥3.14), and only if Claude Code actually sends `clientInfo` (a SHOULD, unverified), or to `rmcp` (<3.14). That is a visible change to attribution data, not a silent loss of a map |
| S6 bearer → `ResolvedIdentity` / `cap_ceiling` | Per request | No change expected |
| S7 `SessionRegistry` (phase, goal, histogram, injection history, co-access) | Harness `session_id`, not the MCP session | **Unaffected.** It never depended on `Mcp-Session-Id` (#4388) |
| S8 bridge translation | Assumes a legacy handshake | **Unprepared.** It cannot set the SEP-2243 `Mcp-Method` / `Mcp-Name` headers that the harness cannot send over stdio. Whether rmcp 3.x rejects requests without them is unverified |
| S9 the `session_id` tool param | Agent-declared | Unchanged. It is already dark (D5) |

**Verdict.** The concrete breakage is on the **transport and bridge path**:
- the heal tier (S2);
- the protocol-version header and SEP-2243 headers (S8);
- #1129 suppression (S4).

Add to that the **`client_type` value change** (S5). The external track predicted attribution loss through `client_type_map`; that will not happen, because the map is gone. Harness-session conditioning (S7) is unaffected.

Two changes close all of this for #1229:
- pin `supported_protocol_versions` to `ProtocolVersion::known_up_to(&V_2025_11_25)`;
- add a regression test that a `server/discover` probe is not offered `2026-07-28`.

**Local UDS mode.** The pin applies there too, because `supported_protocol_versions` is a `ServerHandler` method that applies to every transport. Neither track tested UDS under 2026-07-28, so it belongs in the #1229 test matrix.

---

## Findings

### Q: "A. Capability inventory (external). What does MCP `2026-07-28` contain beyond `2025-11-25`, plus anything rmcp 3.0–3.17 ships beyond the spec, such as session limits, tower layers or extension hooks? For each capability: is it stable or experimental, is it server-side or client-side, and does it require stateless serving?"

**Answer**: The spec is final. rmcp is at 3.17.1 (2026-12-28) and passes the server and client conformance suites for both dated versions. Every item marked "2026-07-28 wire" below exists only on that wire, and rmcp always serves that wire statelessly.

**A1. Core spec delta [Stable]**

| ID | Capability | Side | Needs 2026-07-28 / stateless |
|---|---|---|---|
| SEP-2567 | No protocol sessions. Cross-call state moves into server-minted handles. rmcp builds a fresh handler per request | S | yes |
| SEP-2575 | No `initialize`. Each request carries `_meta` with `protocolVersion`, `clientCapabilities` and `clientInfo` (SHOULD). `server/discover` is MUST. `subscriptions/listen` replaces the GET stream and `resources/subscribe`. `ping`, `logging/setLevel` and `roots/list_changed` are removed. SSE resumability is removed, and closing the stream cancels the request | both | yes |
| SEP-2322 | MRTR (`InputRequiredResult`, opaque `requestState`) replaces server-initiated elicitation, sampling and roots. `resultType` is required | S | yes |
| SEP-2663 | Tasks moves into an extension | S | yes in practice |
| SEP-2549 | Cache hints `ttlMs` and `cacheScope` are required on list and read results (rmcp omits them for legacy peers) | S | yes |
| SEP-2106 | Any JSON Schema 2020-12 is allowed. `structuredContent` may be any JSON value | S | non-object only. Object output works on 2025-11-25 |
| SEP-2243 | `Mcp-Method` and `Mcp-Name` headers are required. `x-mcp-header` maps to `Mcp-Param-*` | both | yes |
| SEP-414 | W3C trace context in `_meta` | both | no |
| none | `tools/list` SHOULD be returned in deterministic order | S | no |
| SEP-2164 | Resource-not-found changes from -32002 to -32602 | S | no |
| SEP-2468 and others | OAuth hardening. Client ID Metadata Documents (CIMD) replace Dynamic Client Registration (DCR) | auth | no (not on our static-bearer path) |
| SEP-2577 | Roots, Sampling and Logging are **deprecated** | none | none |
| SEP-2596 | Lifecycle policy. HTTP+SSE transport is deprecated | none | none |

**A2. Extensions (opt-in)**

| Extension | ID | Stage | Needs 2026-07-28 | rmcp |
|---|---|---|---|---|
| MCP Apps (SEP-1865) | `io.modelcontextprotocol/ui` | Stable | no | third-party `rmcp-apps` only |
| Tasks (SEP-2663) | `io.modelcontextprotocol/tasks` | Beta → Core | Claude Code requires it | yes. 9 conformance scenarios are expected to fail |
| Skills over MCP (SEP-2640) | `io.modelcontextprotocol/skills` | Beta | Claude Code expects it | yes, from 3.9.0. `skills-fs` from 3.10.0 |
| Events (SEP-3415) | `io.modelcontextprotocol/events` | Beta | yes | **no** (rust-sdk #1488 is open) |
| Server Cards (SEP-2127) | ext-server-card | Beta | none listed | not evidenced |
| OAuth Client Credentials / Enterprise-Managed Auth | ext-auth | Stable | no | yes |
| interceptors, variants, tool-annotations, file-uploads, filesystems | `experimental-ext-*` | Experimental | none listed | no |

**A3. rmcp 3.x beyond the spec**

**Versioning and negotiation:**
- `legacy_session_mode` defaults to true, but it governs only versions below 2026-07-28 (3.0.0).
- `supported_protocol_versions()` defaults to every `KNOWN_VERSIONS` entry. The `known_up_to()` helper is the pin lever.
- `LATEST` is `2026-07-28` and `LATEST_WITH_INITIALIZE` is `2025-11-25` (3.5.0).
- There is a `negotiate_initialize` hook (3.3.0), and `ServerConfig` / `ClientConfig` types (3.4.0).
- Strict modern-only mode is `with_stateless_protocol_metadata_required` (3.1.0).

**Session handling:**
- The `SessionStore` trait persists legacy-session `initialize` params, so legacy sessions can be restored after a restart or on another instance.
- The distributed `EventStore` arrived in 3.0.0-beta.1.
- `SessionConfig` defaults: `keep_alive` 5 min, `init_timeout` 60 s, `channel_capacity` 16. **rmcp has no max-session cap.**

**HTTP config and tower:**
- `StreamableHttpServerConfig` defaults to `allowed_hosts` = **loopback only** (a DNS-rebinding guard), with `allowed_origins`, `max_request_body_bytes` 4 MiB (413), `json_response` and `sse_keep_alive` 15 s.
- `StreamableHttpService` is a plain tower `Service`. rmcp ships no `Layer`s.

**MRTR and cache hints:**
- `request-state` provides an HMAC `RequestStateCodec` with key-ring rotation for MRTR (3.2.0).
- The macros emit cache hints of `ttlMs:0` for modern peers (3.1.1, 3.5.1).

**Legacy-peer handling:**
- For legacy peers rmcp strips `resultType`, cache hints and non-object structured output (3.11.0, 3.12.0).
- It rejects methods for capabilities the server has not advertised (3.11.0).

**Stateless fixes and client-side behaviour:**
- `RequestContext` meta is kept on extract (3.13.0).
- **`peer_info()` reports real `clientInfo` in stateless mode from 3.14.0 (2026-12-14).**
- On the client side, the TTL response cache is on by default (3.0.0), and abandoned `tools/call` requests are cancelled (3.6.0).

**Evidence**: External track, §A. Sources: the spec changelog, the extensions overview, rust-sdk releases v3.0.0–v3.17.1, and the rmcp source (`tower.rs`, `session/local.rs`, `session/store.rs`, `handler/server.rs`, `model.rs`) with the PRs cited there.

**Recommendation**: Target **rmcp ≥3.14**, the first version where stateless `peer_info()` is real. It also includes the 3.13 `_meta` fix. Treat Events as unavailable, Apps as third-party only, and Tasks as conformance-incomplete.

### Q: "B. Client support matrix (external; the binding constraint). For Claude Code, Codex CLI and OpenCode, which capabilities does each consume today, across both versions: tools, `structuredContent`/outputSchema, resources, prompts, completions, elicitation, sampling, roots, notifications (`list_changed`), progress, cancellation, logging, cache hints, Tasks, Apps and stateless? A capability that no harness consumes has no value now."

**Answer** (as of 2026-12-31: Claude Code 2.1.358, Codex rust-v0.180.0 (2026-12-23), OpenCode v2.7.0 (2026-12-29)):

| Capability | Claude Code | Codex CLI | OpenCode |
|---|---|---|---|
| Default protocol | **2026-07-28**: HTTP 2.1.274 (2026-09-16), stdio 2.1.292 (2026-10-06), sole runtime 2.1.323 (2026-11-12). Opt-out: `MCP_PROTOCOL_NEGOTIATION=legacy` [Stable] | **Legacy, prefers 2025-06-18**. 2026-07-28 is behind `mcp_2026_07_28`, UnderDevelopment [Experimental] | **Probes 2026-07-28** with fallback (v2.4.0, 2026-11-23) [Stable] |
| Tools | yes, deferred behind tool search | yes, always deferred | yes, Code Mode by default |
| `structuredContent` / outputSchema | Since 2.0.21. **When present, the model sees only `structuredContent`** (#79944 open, re-reproduced on 2.1.348 on 2026-12-16). Error results drop it (#86032) | **PreferStructured by default**: structured replaces content blocks | Prefers `content` (v1.17.12) |
| Server instructions | yes, capped at 4,096 chars (2.1.296) | yes, first 512 chars should be self-contained | yes, added to the system prompt (v1.17.10) |
| Resources | yes: `@server:uri` mentions plus `ReadMcpResourceTool` | yes: list and read tools (deferrable, 0.179.0) | yes: list, read and templates |
| Prompts | yes, as `/server:prompt` | not evidenced | yes, as `<server>:<prompt>` |
| Completions | not evidenced | not evidenced | not evidenced |
| Elicitation | Form 2.1.76. URL 2.1.281 / 2.1.287. MRTR on plain `tools/call` not documented | yes (TUI form, 0.174.0) | yes |
| Sampling | not evidenced | not evidenced | not evidenced |
| Roots | yes, outside cloud (2.1.203) | not evidenced | partial |
| `list_changed` | yes (2.1.0). On 2026-07-28 via a held `subscriptions/listen` stream | logged only (honoring it is UnderDevelopment) | yes (v2.2.7) |
| Progress | rendered (2.1.153, 2.1.283) | logged. Live for Tasks (0.180.0) | resets the timeout (v1.17.8) |
| Cancellation | `tasks/cancel`; disconnect | rmcp ≥3.6 | abort signals (v1.17.0) |
| Logging | not evidenced | logged to Codex logs only | not evidenced |
| Cache hints | parsed (2.1.302). Honoring not evidenced | rmcp cache, 2026-07-28 only | not evidenced |
| Tasks [Beta] | yes, 2.1.304+, needs 2026-07-28 | yes, 0.180.0 (gating unverified) | not evidenced |
| Skills [Beta] | **GA 2.1.353 (2026-12-18)**. Team/Enterprise default-on from 2027-01-21 | not in the MCP matrix | **on by default** (v2.6.0, 2026-12-17) |
| Events [Beta] | public beta 2.1.345 behind a flag, needs 2026-07-28 | not evidenced | push (v2.4.0) plus poll (v2.7.0) |
| Apps [Stable] | **no** in CLI / VS Code (#116997). Desktop Code tab renders | UnderDevelopment | experimental, Desktop only |
| Output limits | 25k tokens by default. Over 50k chars is persisted to a file. `_meta["anthropic/maxResultSizeChars"]`, `_meta["anthropic/alwaysLoad"]` | per-tool `output_token_limit` | not evidenced |
| Stateless consumed | **yes** (default) | no | **yes** (default; pooled, v2.5.0) |

**Internal qualifier (D, G-internal).** All three harnesses reach the cloud server through our stdio→HTTP bridge, so their protocol choice reaches the server only as the bridge forwards it. The claude.ai connector (#1014) is the only planned client that talks to the server directly over HTTP. Claude Code defers our tool schemas behind ToolSearch (observed by the internal track), which limits the cost of the description load (D4) for Claude Code.

**Evidence**: External track, §B: Claude Code docs, the CHANGELOG mapped to npm dates, and the issues cited; the Codex source (`protocol_mode.rs`, `features/src/lib.rs`, `core/src/tools/context.rs`); OpenCode docs and releases; the extension client matrix (last commit 2026-12-28).

**Recommendation**:
- Treat these as consumable today:
  - by all three harnesses: tools, server instructions, resources (through model tools) and elicitation;
  - by Claude Code and OpenCode: prompts, Skills and stateless serving;
  - by Claude Code only: Tasks.
- Treat these as zero-value now: completions, sampling, logging and Apps in the CLIs.
- **Binding constraint for structured output:** Claude Code and Codex show the model `structuredContent` in place of text.

### Q: "C. Ecosystem usage (external). How do comparable MCP servers (knowledge, memory or retrieval servers, and notable rmcp adopters) use these capabilities? Which patterns proved out, and which were abandoned?"

**Answer**:

| Server | Usage (source date) |
|---|---|
| Official `server-memory` (2026-12-13) | `outputSchema` on every tool, with `structuredContent` mirroring the text. Tool annotations. The graph is exposed as a resource, with subscriptions on both versions |
| GitHub MCP server (2026-12-31) | **Gates structured output on a negotiated version ≥2026-07-28.** Legacy clients get byte-identical text. Compact DTOs, with the text equal to the structured content. Toolsets and `--read-only`. **Skills replace server instructions** when enabled. One MCP App. Insiders mode |
| Apollo MCP Server (rmcp 3.13) | Dual-version since 2.0.0 (2026-10-05), with `server/discover`, `subscriptions/listen`, cache hints and SEP-2243 headers. `outputSchema` is opt-in. Deterministic tool order. MCP Apps. Per-bearer rate limit before validation |
| Basic Memory (2026-12-30) | Text by default, JSON on request. Read-only mode keyed on `readOnlyHint`. **Proactive context comes from a Claude Code hooks plugin** |
| mcp-memory-service (2026-12-30) | Claude Code and Codex hooks call its HTTP API. Its own SSE events, not MCP Events |
| Graphiti MCP (2026-12-30) | Plain tools. No new capabilities |
| goose (rmcp client) | Hosts MCP Apps |

**Proven:**
1. Version-gated structured output that leaves legacy text unchanged.
2. Text ≡ structured content, from the same DTO. When the structured payload was a subset of the text, it broke in Claude Code: the Gmail connector (#111999) and Microsoft Fabric IQ (#117717), both duplicates of #79944.
3. Surface reduction: toolsets, read-only mode, deferral, description caps and deterministic order.
4. **Hooks as the proactive path for memory servers.** No memory server pushes context through MCP Events or `subscriptions/listen`.
5. Skills over MCP is shipping.
6. Dual-version serving, not a cut-over.

**Abandoned or deprecated:**
- Sampling, Roots and Logging (SEP-2577).
- `resources/subscribe` and the GET stream.
- SSE resumability.
- Error -32042 and `elicitationId`.
- Blocking `tasks/result` and `tasks/list`.
- The HTTP+SSE transport.
- Claude Code Channels on 2026-07-28 connections.
- Structured payloads used as UI-only side data.

**Evidence**: External track, §C (server source and READMEs retrieved 2026-12-31).

**Recommendation**: If structured output is adopted, copy GitHub: gate it by version, emit one DTO for both text and structured content, and leave legacy text untouched. Keep hooks as the proactive path.

### Q: "D. Our usage (internal). How do Unimatrix's tools and our agents use the wire today, and where does it fall short? Cover JSON-in-text returns, briefing and search payload size, the 18-tool surface and description load, the hook and injection path versus MCP-native push, and server instructions. Use code, query_log/observations, and agent and skill definitions."

**Answer**: MCP is used as a request/response tool channel only:
- one capability (`enable_tools`);
- text-only results;
- no `structuredContent`, `outputSchema`, annotations, resources, prompts, progress or notifications.

Proactive delivery goes around MCP entirely, through the hook client → `POST /v1/{slug}/observe`.

Tags: [C] = from code, [M] = measured in this session, [E] = estimate.

**Shortfalls:**

**D1. JSON-in-text.**
- Every tool returns `Content::text`. `format:"json"` is serde output serialized into a text block [C].
- Most errors are JSON-RPC errors (69 `ErrorData::from` sites, against 3 `CallToolResult::error` sites) [C].
- The serde structs already exist, so emitting `structuredContent` would be a rendering change, not a data-model change.

**D2. The `context_get` default wastes a round trip.**
- The default `summary` format returns a single title line [C].
- The Step 0 template in 19 of the 21 agent files omits `format`. Only 10 of 27 call sites pass `markdown` [C].
- In this session, six template-style calls each had to be re-fetched [M].

**D3. Payload sizes.**
- Briefing returns an index table of up to 20 rows; 16 rows came to about 2.4 KB [M]. Its `max_tokens` (default 3000) is validated but **not enforced** [C].
- Search with `format:"json"` at k=3 returned about 9.5 KB [M].
- Hook injection is capped at 1,400 B, and PreCompact at 8,000 B [C].
- All of these are far below Claude Code's 25k-token output limit (B).

**D4. Description load.**
- Tool descriptions total 9,524 chars, of which **`context_graph` is 5,891 (62%)** [C].
- Param doc comments total about 11.2 K chars [C].
- A full `tools/list` is about 8–10 K tokens [E]. Claude Code defers it, and Step 0 loads about 8 K chars [M].
- **#4301 drift confirmed:** the `session_id` doc says "provided by hooks". No hook or bridge code supplies it [C].

**D5. The MCP tool path is blind to the hook session (the largest gap).**
- `SessionRegistry` state (phase, histogram, goal, confirmed entries, feature stamping) reaches MCP tools only through the `session_id` param. Agents are never given that id [C].
- Over HTTP, `/observe` rewrites session ids to `http-{sid}`, but the MCP path uses the raw id, so **the join can never match in cloud mode** [C].
- Claude Code (`claudecode/toolUseId`) and OpenCode (`ai.opencode/sessionID`) set `_meta` correlators that the LLM cannot write (ass-111 S6), and the bridge already forwards `_meta`.

**D6. Hooks versus MCP push.**
- Proactive delivery runs on three sync hooks: UserPromptSubmit and SubagentStart → `ContextSearch`, and PreCompact → `CompactPayload`.
- No MCP mechanism puts server content into model context unprompted:
  - resources inform the client, not the model;
  - prompts are user-invoked;
  - sampling is deprecated;
  - SEP-2260 limits server-initiated messages to in-request windows.
- C corroborates this: the ecosystem uses hooks as well.

**D7. Server instructions are generic.**
- They are about 380 chars and omit the conventions agents trip on: `format:"markdown"`, bare `agent_id`, integer `id`, and briefing as an index to follow up.
- Non-repo clients (Codex, OpenCode, the claude.ai connector) have no CLAUDE.md, so instructions are their only orientation.
- Budget: Claude Code caps instructions at 4,096 chars, and Codex wants the first 512 chars to be self-contained (B).

**Evidence**: Internal track, §D: `mcp/tools.rs`, `mcp/response/*.rs`, `uds/hook.rs`, `uds/listener.rs`, `http/router/observe.rs`, `server.rs`, `hook-client/*.js`, the agent, skill and protocol definitions, and live calls from this session. `query_log` and `observations` were not accessible.

**Recommendation**:
- Fix D2, D4 (the drift and the `context_graph` text) and D7 now. They need no spec change.
- Build the D5 correlator and the namespace fix as the top internal opportunity. It works on 2025-11-25.
- Gate D1 on B and C (see E).
- Do not replace hooks with MCP push (D6).

### Q: "E. Opportunity ranking. Map A×B×D into candidates. Rate each on goal and capability advanced (cite the capability ID), value, client support today, cost, security surface, and whether it needs stateless serving. Classify each as adopt next, evaluate (needs PoC), wait for clients, or decline."

**Answer**: The Capability column cites spec IDs. "None" means the change is to our own contract. Goal-map capability IDs were not available to either track (see Unanswered).

**Clients** column: CC = Claude Code, Cx = Codex CLI, OC = OpenCode. "all 3" means all three. "n/a" means the change is server-side only, so no client support is needed.

| Rank | Candidate | Capability | Goal | Value | Clients (2026-12-31) | Cost | Security | Stateless? | Class |
|---|---|---|---|---|---|---|---|---|---|
| 1 | Harness `_meta` session correlator plus the `http-` namespace fix (D5) | `_meta` (both specs); rmcp 3.13 meta-on-extract | proactive-delivery, personal-cloud | **High.** Turns on the MCP-side phase, histogram and goal conditioning that is dark today | CC (`toolUseId`, joined to PreToolUse), OC (`sessionID`). Cx not covered | S–M (server-side join; no bridge change) | Correlators are harness-set and LLM-unwritable. Keep them as hints, never as identity | No | **adopt next** |
| 2 | `context_get` returns content by default, or Step 0 passes `format:"markdown"` (D2) | none | platform | High per call: removes one wasted round trip per entry | all 3 | XS | none | No | **adopt next** |
| 3 | Server instructions carry the CLAUDE.md conventions within the 4,096 / 512-char budgets (D7) | `instructions` | platform, personal-cloud | Medium–High for non-repo clients | all 3 | XS | none | No | **adopt next** |
| 4 | Tool-description audit: fix the `session_id` drift (#4301), slim `context_graph` (62% of the text), make `tools/list` order deterministic (D4) | none; deterministic order (2026-07-28 SHOULD) | platform | Medium. Matters for clients that load schemas eagerly and for caching | all 3 | S | none | No | **adopt next** |
| 5 | Tool annotations (`readOnlyHint`, `destructiveHint`, `idempotentHint`, `title`) | 2025-11-25 tool annotations | platform | Low–Medium. Used by ecosystem read-only modes (Basic Memory, official memory server) | client consumption **not evidenced** in B | XS (15 attributes plus a snapshot) | Hints only; they must never gate capability (principle 3) | No | **adopt next** (first fast-follow after #1229) |
| 6 | Stateless 2026-07-28 serving, two-mode, with bridge forwarding | SEP-2567, SEP-2575, SEP-2243 | personal-cloud | Medium. Retires the session defect class (S1–S4). Little scale-out gain | CC, OC (default). Cx legacy | M (server 1–2 sessions, bridge about 1, plus a size-cap decision) | Bearer per request already. Session-replay risk (#1145) becomes moot for stateless callers | n/a | **evaluate (needs PoC)** (see G) |
| 7 | `structuredContent` plus `outputSchema`, version-gated, text ≡ DTO | SEP-2106 | platform | Unclear. CC and Cx would show the model JSON *instead of* our curated `summary` / `markdown` text (#79944) | CC, Cx (replace text), OC (prefers text) | M (15 tools, about 11 formatters) | none new | Object output: No | **evaluate (needs PoC)**: measure the model-view effect in CC before committing; re-check if #79944 is fixed |
| 8 | Skills over MCP (serve agent procedures) | SEP-2640 [Beta] | platform, personal-cloud | Potentially high for non-repo clients. GitHub uses Skills to replace instructions | CC (GA), OC (default) | M–L | **New execution-directing surface.** CC does not scan non-connector servers. Needs its own security review | CC expects 2026-07-28 | **evaluate (needs PoC)**, as its own spike |
| 9 | rmcp `SessionStore` legacy-session restore | rmcp 3.x | personal-cloud | Low–Medium. Restart resilience without stateless, but all three clients shipped restart-recovery fixes in 2026-12 | n/a | S–M | Persisted session params need token binding (#1145) | No | **evaluate (needs PoC)**, as the alternative branch of #6 |
| 10 | CC vendor `_meta` (`anthropic/alwaysLoad` for briefing / get; `maxResultSizeChars`) | vendor `_meta` | platform | Low. Payloads are well under limits; `alwaysLoad` could remove the Step 0 ToolSearch | CC only | XS | none | No | **evaluate (needs PoC)**: confirm the behaviour first |
| 11 | Progress notifications for `context_cycle_review` | progress | platform | Low unless timeouts are observed | CC, OC (timeout reset) | S | none | No | **evaluate**: needs latency data from `query_log`, not a PoC |
| 12 | MRTR elicitation to confirm enroll / quarantine / deprecate | SEP-2322 | platform | Low–Medium | CC handling on plain `tools/call` is undocumented | M, plus the HMAC `requestState` codec | **Write surface.** Elicited answers must never stand in for capability checks (principle 3) | **Yes** | **wait for clients** (and for #6) |
| 13 | Cache hints with real TTLs | SEP-2549 | platform | Low. `tools/list` is static per binary | CC parses but does not evidence honoring. Cx only on 2026-07-28 | S (after #6) | none | Yes | **wait for clients** |
| 14 | Events extension | SEP-3415 [Beta] | proactive-delivery | Low. Not a model-context push; hooks are proven | CC flag beta, OC push | n/a: **not in rmcp** (#1488) | new push surface | Yes | **wait for clients** (and for rmcp) |
| 15 | Entries as resources / `resource_link` in search | resources | platform | Low. Duplicates `context_get` | all 3 (via model tools) | M | A new read surface that needs cap checks | No | **decline** (revisit for claude.ai `@`-mentions) |
| 16 | Prompts | prompts | platform | Low. Skills supersede them | CC, OC | S | none | No | **decline** in favour of #8 |
| 17 | `list_changed` / `subscriptions/listen` | notifications | none | None. The tool set is static | CC, OC | n/a | none | n/a | **decline** |
| 18 | Tasks | SEP-2663 [Beta] | none | None. Not an orchestrator | CC; Cx gating unverified | M | none | Yes in practice | **decline** |
| 19 | MCP Apps | SEP-1865 | mtx phase | None now | no CLI harness | L | Render surface | No | **decline** |
| 20 | Sampling, Roots, Logging, Completions | SEP-2577 (deprecated) | none | None | none | n/a | Sampling would be a write surface | n/a | **decline** |
| 21 | MCP-native push replacing hooks | none | proactive-delivery | Negative. No spec path reaches model context | n/a | n/a | n/a | n/a | **decline** |

**Evidence**:
- A (capability stage and side), B (client support), C (proven patterns), D (internal gaps).
- The internal cost table ("Internal cost and #1229 overlap").

**Recommendation**: Sequence the work as follows.
1. #1229, with the F fold-ins.
2. Items 2–5 as one or two fast-follow PRs. Items 2–4 are XS–S with no spec dependency, and item 5 is the only contract change at near-zero marginal cost.
3. Item 1, the `_meta` correlator.
4. One PoC spike covering items 6, 9 and 10.
5. Item 7 and item 8 as separate decisions after their PoCs.

### Q: "G. Stateless serving: value and feasibility, not design. What in that path depends on sessions today (`Mcp-Session-Id`, `client_type_map`, `peer_info`, the session keep-alive from #830)? What would stateless serving change in latency, connection count, scale-out, and resilience to restarts and reconnects? What does it cost to attribute and condition delivery by session? Is it feasible with rmcp 3.x and the clients we support today?"

**Answer**:

**Session dependencies.** See the Tension resolution table (S1–S9). In summary:
- `Mcp-Session-Id` (S1) and everything built to defend it depend on the MCP session:
  - the #830 keep-alive and the bridge heal tier (S2);
  - #1145 token binding (S3);
  - the #1129 probe handling (S4).
- `client_type_map` no longer exists.
- `peer_info()` (S5) depends on the handshake. On rmcp ≥3.14 it falls back to per-request `_meta.clientInfo` with no code change.
- The hook path is already stateless on the wire: one bearer-authenticated POST per hook spawn.
- Harness-session state (S7, `SessionRegistry`) is keyed on the harness `session_id` and the slug, and is untouched by the spec.

**What stateless serving would change:**

| Dimension | Change | Source |
|---|---|---|
| Latency | Removes the initialize round trip at bridge cold start and the post-dormancy reconnect (about 18 s in the #6182 stall case). Hook path unchanged | internal |
| Connection count | Unchanged. The bridge already opens a socket per request. The server-side session table goes away for stateless callers. Direct-HTTP Claude Code still holds one `subscriptions/listen` stream per server | internal, external |
| Scale-out | Low. Routing is already by slug. S7 is process-local, so round-robin within a slug needs `SessionRegistry` externalized first. No published measured gains exist | internal, external |
| Restart / reconnect | Eliminates the restart → 404 → re-init cycle. All three harnesses shipped fixes for that failure class in 2026-12, which corroborates its cost. It does not restore S7 after a restart. Counter-evidence: CC 2.1.283 fixed transient 404s during stateless redeploys | both |

**Attribution and conditioning by session:**
- **`client_type`:** near-zero cost on rmcp ≥3.14, provided Claude Code sends `clientInfo` in `_meta` (unverified; wire capture). Stateless requests carry the harness's own `clientInfo`, which would also fix #1135 if the bridge stops stamping its own.
- **Per-session conditioning:** never depended on `Mcp-Session-Id`, so it is no worse under stateless. Its real cost is the D5 correlator (E item 1), which is worth doing in either mode.

**Value proposition:**
- The value is **retiring the session-path defect class**: 8 issues in about 2 months (#830, #839, #842, #847, #872, #1081, #1129, #1145), together with the code that guards against them (the heal tier, keep-alive tuning, session-table bounding, token binding).
- Stateless serving is not a scale-out enabler for Unimatrix as built.

**Feasibility verdict: feasible, but not in #1229.**
- rmcp ≥3.14 supports it: conformance is 30/30, stateless serving is automatic for 2026-07-28, and `peer_info` is real.
- Maturity is still churning, with stateless fixes landing every month through 3.17.1 and #1726 still open.
- Client support today: Claude Code and OpenCode consume it. Codex stays legacy (2025-06-18), so **two-mode serving is mandatory**.
- The bridge is the gating piece. It needs SEP-2243 headers, `MCP-Protocol-Version` sent without a captured initialize, and heal paths disabled for stateless traffic. The hook client has about 75 B of headroom under its size cap (#1129, ADR #6153), so any bridge change needs a human cap decision.

**ass-107 trigger re-check:**
- **As written ("Claude Code supports 2026-07-28 at GA"), the trigger is met.** Claude Code has negotiated 2026-07-28 by default since 2.1.274 (HTTP, 2026-09-16) and 2.1.292 (stdio, 2026-10-06), and it has been the sole runtime since 2.1.323 (2026-11-12). OpenCode has negotiated it by default since v2.4.0 (2026-11-23).
- **It is the wrong gate.**
  - Because the bridge is our HTTP client, the harness's GA does not by itself make stateless serving safe: the S8 bridge work is missing.
  - The harness's GA is also not required: the bridge could adopt the new wire on our schedule.
  - The only client whose spec support matters directly is the claude.ai connector (#1014).
- **Replace the trigger with three conditions:**
  - **(a)** the bridge supports stateless forwarding, with the size-cap decision made;
  - **(b)** a `client_type` fallback is verified against Claude Code's `_meta.clientInfo` on rmcp ≥3.14;
  - **(c)** a two-mode parity matrix passes, covering Codex 2025-06-18, Claude Code and OpenCode on 2026-07-28, and UDS local mode.

  External evidence already settles the rmcp semantics behind condition (c). What remains is header strictness and the claude.ai connector's negotiation.

**Evidence**: Internal track, G-internal (path map, S1–S9, value and feasibility). External track, G-external (semantics, rmcp maturity, client adoption, the December 2026 restart fixes, the absence of measured stateless gains).

**Recommendation**:
- Keep stateless serving out of #1229 (pin it off; see F).
- Classify it as **evaluate (needs PoC)**: one two-mode bridge-plus-server PoC on rmcp ≥3.14, with the `SessionStore` legacy-restore option evaluated alongside as the lower-risk alternative.
- Make its case defect-class retirement, not scale.
- Do not count restart recovery of S7 or horizontal scale as stateless benefits.

### Q: "F. Fit with #1229. Should any candidate be folded into #1229 because it touches the same code at near-zero marginal cost? This checks the decision not to change the tool contract; it does not reverse it."

**Answer**: Fold in contract-neutral items only. No opportunity candidate from E qualifies. The no-tool-contract-change decision holds, but "functionality unchanged" is **not achievable on rmcp 3.x defaults**. #1229 must add explicit configuration to stay behaviour-neutral.

**F-critical: #1229 is not done without these:**
1. **Pin the protocol version.** Override `supported_protocol_versions` to return `ProtocolVersion::known_up_to(&V_2025_11_25)`. Without the pin, Claude Code and OpenCode go stateless through the unprepared bridge on deploy (see Tension resolution). The pin applies to the UDS, stdio and HTTP transports.
2. **Set `allowed_hosts` explicitly.** rmcp 3.x defaults `StreamableHttpServerConfig.allowed_hosts` to loopback only. The cloud server (`https://…/v1/unimatrix`) and Tailscale or personal-cloud deploys would reject every request. Configure the deployed host names, keep the loopback guard for local mode, and test that a non-loopback `Host` is accepted only when it is configured.
3. **Add a `server/discover` regression test.** A probe must not be offered `2026-07-28`, and Claude Code must fall back to legacy through the bridge. Test it over the bridge, over direct HTTP and over UDS.
4. **Re-decide #1129 against the real response.** Decide suppression against the response rmcp 3.x actually gives to `server/discover` once pinned, not against the 1.7 422 status code.
5. **Test that `_meta` reaches handlers.** Request `_meta` must reach tool handlers (3.0 `RequestMetaObject`; 3.13 meta-on-extract). This is a test only, with no behaviour change, and it keeps E item 1 cheap.
6. **Carry the keep-alive over explicitly.** rmcp's `SessionConfig.keep_alive` defaults to 5 minutes. #830 relies on a 4-hour TTL (`router.rs:39-54`), so the 3.x config must set it, or the #830 / #1081 eviction defects return.
7. **Keep the session bound ours.** rmcp has no max-session cap, so the #1145 bounded session table and token binding stay our code.
8. **Extend the test matrix.** Add a Codex-style `2025-06-18` initialize. Confirm that the `max_request_body_bytes` default of 4 MiB does not reject legitimate `context_store` payloads.
9. **Set the version floor at rmcp ≥3.14.** It costs nothing extra now, and it avoids another bump before the stateless PoC (stateless `peer_info`, `_meta` preserved).

**Not folded in:**
- Tool annotations (E #5). They are additive at near-zero cost, but they are a contract change, so they go in the first fast-follow.
- The `session_id` doc fix and `context_graph` slimming (E #4). They change `tools/list` bytes, so they are a fast-follow, which keeps #1229 byte-neutral.
- The `context_get` default (E #2). It is a contract change, or alternatively a docs-only agent-definition fix that can ship any time.
- Server instructions (E #3). A const or config change that can ship any time.

**Evidence**: The external headline and A3 (version defaults, `allowed_hosts`, `SessionConfig`, no session cap). Internal S2, S4, S5 and S8, and the #1229 code-area map and overlap table.

**Recommendation**: Add items 1–9 to the #1229 scope and acceptance criteria. Treat 1 and 2 as release-blocking. Leave the no-contract-change decision intact.

---

## Unanswered Questions

| # | Question | Why open | Needs |
|---|---|---|---|
| U1 | What does rmcp 3.x return to `server/discover` once pinned to ≤2025-11-25 (status and error shape)? This decides #1129 (F4). Resolved part: unpinned, it advertises 2026-07-28 | Not read in source | Test during #1229 design |
| U2 | Does rmcp 3.x, outside strict mode, reject 2026-07-28 requests that lack the SEP-2243 `Mcp-Method` / `Mcp-Name` headers? This sizes the bridge work (S8). Resolved part: `peer_info` is real in stateless mode from 3.14 | Not verified | **PoC** |
| U3 | Does Claude Code send `clientInfo` in `_meta` on every 2026-07-28 request? This decides the G(b) `client_type` fallback | It is a SHOULD in the spec. TS SDK source not read | **Wire capture** |
| U4 | Does Claude Code expose its own session id to a stdio MCP server (env or `_meta`)? Does Codex set any `_meta` correlator? This decides the shape of E #1 for each harness | ass-111 S6 covered only `toolUseId` (CC) and `sessionID` (OC) | **Wire capture** |
| U5 | Does Claude Code handle MRTR `input_required` on a plain `tools/call`? (E #12) | Undocumented | **PoC** |
| U6 | Does Claude Code honor `ttlMs` for caching? (E #13) | Not evidenced | **Wire capture** |
| U7 | Do the three harnesses consume tool annotations? (E #5) | Not covered in B | Docs or source check (no PoC) |
| U8 | Does `anthropic/alwaysLoad` stop Claude Code deferring the Step 0 tools? (E #10) | Behaviour not traced | Small **PoC** |
| U9 | How does structured output affect Claude Code's model view on a real Unimatrix payload, and will #79944 be fixed? (E #7) | Open bug with no maintainer commitment | **PoC**, plus watching the issue |
| U10 | When will Codex enable 2026-07-28 by default? Is Codex Tasks gated on it? | No public date. Gating not traced | Watch the issue |
| U11 | What is the measured usage mix: tool frequency, format distribution, how often `session_id` is supplied, payload percentiles, and `cycle_review` latency (E #11)? | No read-only access to `query_log` / `observations` | A read-only data snapshot (no PoC) |
| U12 | What do the UDS local-mode and claude.ai connector (#1014) paths do under 2026-07-28? | Neither track tested them | Add to the #1229 test matrix; #1014 |
| U13 | Which goal-map capability IDs do the E candidates advance? | Not in either input file. E cites spec IDs and goal names | Map them when filing the issues (`/uni-capability`) |
| U14 | Do the 9 expected rmcp Tasks conformance failures affect server-side use? | Not checked | None. Moot while Tasks is declined |

---

## Out-of-Scope Discoveries

- **The MCP↔hook session join is broken twice over (D5).** The `session_id` param is never supplied, and over HTTP the namespaces differ (`http-{sid}` against the raw id). The MCP-side conditioning from crt-025, crt-026, col-028 and crt-046 is likely inert for cloud agent calls. This warrants a bug filed independently of rmcp. E #1 covers the fix.
- **`SessionRegistry` is the real constraint on restart and scale-out (S7).** Externalizing it, or rebuilding it on restart from the persisted `sessions`, `injection_log` and `observations` rows, needs its own spike if personal-cloud HA matters.
- **The hook client has about 75 B of headroom under its stripped-size cap.** That gates any bridge-side wire adoption (stateless, `_meta` stamping). It needs a human decision before such work is scoped.
- **Stale prior art:**
  - ass-107 B2 (`client_type_map`);
  - ass-107's "`LATEST` is still `2025-11-25`" and "all callers are legacy";
  - pattern #4699's "~3 files" (it is 25);
  - the SCOPE's 18-tool count (it is 15).

  These are carry-forwards for a later Unimatrix correction by an owning session.
- **Skills over MCP** could ship Unimatrix agent procedures from the server rather than from `.claude/` files. It is a new execution-directing surface, so it needs its own spike with a security review (E #8).
- **rmcp has no max-session cap**, so DoS bounding stays our responsibility in both modes.

---

## Recommendations Summary

- **Tension (client_type_map)**: The map is gone. On rmcp 3.x defaults, what breaks is the bridge transport path (heal tier, protocol and SEP-2243 headers, #1129 suppression), and the value of `client_type` changes. Harness-session conditioning (S7) is unaffected. Pinning the protocol version closes all of it.
- **A**: Target rmcp ≥3.14. Events is not in rmcp, Apps is third-party only, and Tasks is conformance-incomplete. rmcp defaults advertise and statelessly serve 2026-07-28.
- **B**:
  - Consumed by all 3 harnesses: tools, instructions, resources and elicitation.
  - Consumed by Claude Code and OpenCode: prompts, Skills and stateless serving.
  - Consumed by Claude Code only: Tasks.
  - Consumed by none of the CLIs: completions, sampling, logging and Apps.
  - Claude Code and Codex replace the model's text with `structuredContent`.
  - Codex remains legacy on 2025-06-18.
- **C**: For structured output, copy GitHub's version-gated, text-equals-DTO approach. Hooks are the proven proactive path. Skills over MCP is shipping.
- **D**: The wire is tools-only and text-only. The gaps are:
  - the `context_get` default round trip;
  - the false `session_id` doc;
  - `context_graph` at 62% of description text;
  - generic server instructions;
  - an MCP↔hook session join that is broken twice over.
- **E**:
  - Adopt next: the `_meta` correlator plus the `http-` fix; the `context_get` default; server instructions; the description audit; tool annotations.
  - Evaluate (needs PoC): stateless serving with the `SessionStore` alternative; structured output; Skills over MCP; CC `alwaysLoad`; progress (needs data, not a PoC).
  - Wait for clients: MRTR, cache hints, Events.
  - Decline: resources, prompts, `list_changed`, Tasks, Apps, sampling, roots, logging, completions, and MCP push in place of hooks.
- **F**: Add 9 items to #1229. Two are release-blocking: pinning `supported_protocol_versions` to `known_up_to(&V_2025_11_25)`, and setting `allowed_hosts` explicitly. The other seven are the discover regression test, #1129 against the real 3.x response, the `_meta`-reaches-handlers test, carrying over the 4 h keep-alive, keeping the #1145 bound ours, adding 2025-06-18 and body-limit cases to the matrix, and the rmcp ≥3.14 floor. Fold in no contract changes.
- **G**: The value is retiring the session defect class, not scale. Stateless serving is feasible on rmcp ≥3.14 with two-mode serving (Codex is legacy), but not in #1229. The ass-107 trigger is met as written (Claude Code, 2026-11-12) but is the wrong gate. Re-aim it at (a) the bridge being ready, plus the size-cap decision, (b) a verified `_meta.clientInfo` fallback, and (c) a passing two-mode parity matrix. Classify it evaluate (needs PoC).

**Draft issue titles (adopt next):**
1. `MCP tools: join harness _meta session correlators (claudecode/toolUseId, ai.opencode/sessionID) to SessionRegistry and fix http- namespace mismatch`
2. `context_get: return full content by default (or Step 0 template passes format:"markdown")`
3. `Server instructions: carry MCP calling conventions (format, agent_id, integer id, briefing→get) within 4096/512-char budgets`
4. `Tool description audit (#4301): correct session_id param doc, slim context_graph description, deterministic tools/list order`
5. `Add MCP tool annotations (readOnlyHint/destructiveHint/idempotentHint/title) to all 15 tools`

**#1229 scope additions (not new issues):**
- `#1229: pin supported_protocol_versions to known_up_to(V_2025_11_25) + server/discover regression test`
- `#1229: configure StreamableHttpServerConfig.allowed_hosts for non-loopback deploys`
