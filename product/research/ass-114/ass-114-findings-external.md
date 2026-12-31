# FINDINGS (external track): rmcp 3.x / MCP 2026-07-28 opportunity evaluation

**Spike**: ass-114 (GH #1238), external track: questions A, B, C and G-external
**Date**: 2026-12-31
**Approach**: evaluation (no PoC)
**Confidence**: directional. Primary sources are the spec changelog, rmcp release notes and source, client changelogs and source. Client release dates come from the npm registry (Claude Code) and GitHub releases (Codex, OpenCode).

> **Labels.** Each claim carries a stage: **[Stable]** means a final spec, a stable extension or a GA client feature. **[Beta]** means a Beta-stage extension or a client beta. **[Experimental]** means an experimental extension, or a client flag that is off by default or marked under development. Client claims carry `(version, release date)`. "Not evidenced" means I found nothing in the docs, changelog or source, which is weaker than a confirmed absence.

> **Headline for synthesis (affects F and G):** rmcp 3.x advertises `2026-07-28` by default. `ServerHandler::supported_protocol_versions()` returns `KNOWN_VERSIONS`, and `LATEST` has been `2026-07-28` since 3.5.0 (2026-09-28). rmcp always serves `2026-07-28` statelessly, whatever `legacy_session_mode` is set to. Claude Code (≥2.1.274/2.1.292) and OpenCode (≥2.4.0) now ask for `2026-07-28` by default. Upgrading to rmcp 3.x with default settings therefore moves those clients to the stateless wire as soon as #1229 deploys. They would send no `Mcp-Session-Id`, which breaks the `client_type_map` attribution. To keep #1229 "functionality unchanged", the server must override `supported_protocol_versions` to `ProtocolVersion::known_up_to(&V_2025_11_25)`. ass-107's assumption that "all real callers are legacy" no longer holds.

---

## Findings

### Q: "A. Capability inventory (external). What does MCP `2026-07-28` contain beyond `2025-11-25`, plus anything rmcp 3.0–3.17 ships beyond the spec, such as session limits, tower layers or extension hooks? For each capability: is it stable or experimental, is it server-side or client-side, and does it require stateless serving?"

**Answer**: The spec is final (2026-07-28). rmcp is at **3.17.1** (2026-12-28) and passes 100% of the server and client conformance suites for both `2025-11-25` and `2026-07-28`. Everything below that is marked "2026-07-28 wire" exists only on that wire, and rmcp serves that wire statelessly without exception. "Needs stateless" in the tables means exactly this.

#### A1. Core spec delta, 2026-07-28 vs 2025-11-25 [Stable: final spec]

| ID | Capability | Side | Needs 2026-07-28 / stateless? | Notes |
|---|---|---|---|---|
| SEP-2567 | No `Mcp-Session-Id` or protocol sessions; list endpoints don't vary per connection; cross-call state goes in **server-minted handles passed as tool args** | S | yes (it *is* stateless) | rmcp builds a **fresh handler per request** (3.0.0 notes) |
| SEP-2575 | No `initialize`; every request carries `_meta` `protocolVersion`, `clientCapabilities` and (SHOULD) `clientInfo`; results carry `serverInfo` | both | yes | The attribution anchor moves to `_meta` |
| SEP-2575 | `server/discover` (MUST) | S | yes | rmcp default impl advertises `supported_protocol_versions()` |
| SEP-2575 | `subscriptions/listen`: one long-lived POST stream for opted-in `*ListChanged` / `resourceSubscriptions`; replaces the GET stream and `resources/subscribe` | S→C | yes | Request-scoped progress and log messages stay on the request's own stream |
| SEP-2575 | `ping`, `logging/setLevel` and `roots/list_changed` removed; per-request `_meta.logLevel` | both | yes | |
| SEP-2575 | SSE resumability (`Last-Event-ID`) removed; closing the stream = cancellation | both | yes | |
| SEP-2322 | **MRTR**: `InputRequiredResult` (`resultType:"input_required"`, `inputRequests`, opaque `requestState`) replaces server-initiated elicitation, sampling and roots | S | yes | rmcp only forwards it to peers on 2026-07-28; older peers get an error |
| SEP-2322 | Required `resultType` on every result | S | yes (rmcp strips it for legacy peers) | |
| SEP-2663 | Tasks moved to the extension `io.modelcontextprotocol/tasks` (see A2) | S | yes in practice (clients gate it on 2026-07-28) | |
| SEP-2549 | **Cache hints**: `ttlMs` + `cacheScope` REQUIRED on `server/discover`, `tools/list`, `prompts/list`, `resources/list`, `resources/read`, `resources/templates/list` | S | yes (rmcp omits them for legacy peers, 3.12.0) | They complement `listChanged` |
| SEP-2106 | `inputSchema`/`outputSchema` allow any JSON Schema 2020-12; `structuredContent` may be any JSON value | S | **non-object** output needs 2026-07-28 (rmcp 3.11.0 strips non-object schema and content for legacy peers); object output works on 2025-11-25 | |
| SEP-2243 | Required `Mcp-Method`/`Mcp-Name` headers; `x-mcp-header` promotes tool args to `Mcp-Param-*` | both | yes | Routing without reading the body |
| SEP-414 | W3C trace context in `_meta` | both | no | Documented convention |
| — | `tools/list` SHOULD be in deterministic order (client caching, prompt-cache hits) | S | no | |
| SEP-2164 | Resource-not-found `-32002` → `-32602` | S | no | |
| SEP-2468/837/2352/2207/2350/2351, PR#2858 | OAuth hardening; DCR deprecated in favour of CIMD | auth | no | Not on our static-bearer path (ass-105) |
| SEP-2577 | **Deprecated**: Roots, Sampling, Logging | — | — | Functional for ≥12 months; new implementations should not adopt them |
| SEP-2596 | Lifecycle policy; HTTP+SSE transport and `includeContext` values deprecated | — | — | |

#### A2. Extensions (all opt-in; the negotiation field is part of the 2026-07-28 core). Stage from extensions/overview, 2026-12-31

| Extension | ID | Stage | Side | Needs 2026-07-28? | rmcp support |
|---|---|---|---|---|---|
| MCP Apps (SEP-1865) | `io.modelcontextprotocol/ui` | **Stable** | S renders HTML in host iframe | no (works on 2025-11-25 via `initialize` extensions) | Not in rmcp; third-party `rmcp-apps` crate (lx-industries) |
| Tasks (SEP-2663) | `io.modelcontextprotocol/tasks` | **Beta → Core** | S | Claude Code requires it | Yes (`TaskManager`, 3.0.0); **9 conformance scenarios expected to fail** (ROADMAP) |
| Skills over MCP (SEP-2640) | `io.modelcontextprotocol/skills` | **Beta** | S serves `skills/list`, `skills/get` and `SKILL.md` via resources, with SHA-256 manifest | the Claude Code troubleshooting table expects 2026-07-28 | Yes: 3.9.0 (2026-11-05); `skills-fs` directory catalog 3.10.0 |
| Events (SEP-3415) | `io.modelcontextprotocol/events` | **Beta** | S (poll `events/poll`, push `events/stream`, webhook `events/subscribe`) | **yes** (spec says so) | **No** (rust-sdk #1488 open since 2026-11-24) |
| Server Cards (SEP-2127) | ext-server-card | Beta | S (HTTP metadata) | — | not evidenced |
| OAuth Client Credentials / Enterprise-Managed Auth | ext-auth | Stable | auth | no | yes (conformance pass) |
| interceptors, variants, tool-annotations, file-uploads, filesystems | `experimental-ext-*` | **Experimental** | — | — | no |

#### A3. rmcp 3.0.0 → 3.17.1 beyond the spec (dates from GitHub releases)

| Item | Version (date) | Server or client | Relevance |
|---|---|---|---|
| `legacy_session_mode` (default **true**) governs only versions below 2026-07-28; 2026-07-28 is always stateless | 3.0.0 (07-28) | S | See headline |
| `ServerHandler::supported_protocol_versions()` defaults to all `KNOWN_VERSIONS`; `known_up_to()` helper | 3.x | S | **The lever for keeping #1229 legacy-only** |
| `LATEST` → `2026-07-28`; `LATEST_WITH_INITIALIZE` = `2025-11-25` | 3.5.0 (09-28) | both | Supersedes ass-107's "LATEST is still 2025-11-25" |
| `ServerHandler::negotiate_initialize` hook | 3.3.0 (09-10) | S | Extension hook for version policy |
| `ServerConfig` / `ClientConfig` model types | 3.4.0 (09-15) | both | |
| `with_stateless_protocol_metadata_required` (strict mode) | 3.1.0 (07-31) | S | Modern-only servers |
| `SessionStore` trait: persists `initialize` params for **cross-instance or restart restore of legacy sessions** | 3.x (store.rs) | S | Restart resilience **without** going stateless |
| Distributed `EventStore`: stream replay across instances, legacy and stateless | 3.0.0-beta.1 (07-23) | S | |
| `SessionConfig`: `keep_alive` 5 min, `init_timeout` 60 s, `channel_capacity` 16, `completed_cache_ttl` 60 s | — | S | **No max-session cap exists** in rmcp (searched source and issues) |
| `StreamableHttpServerConfig`: `allowed_hosts` defaults to **loopback only** (DNS-rebinding guard), `allowed_origins`, `max_request_body_bytes` 4 MiB (413), `json_response`, `sse_keep_alive` 15 s | — | S | A remote deploy must set `allowed_hosts` |
| `StreamableHttpService` is a plain **tower `Service`**; rmcp ships **no tower `Layer`s** | — | S | Our `StaticTokenAuthLayer` stays ours |
| `request-state` feature: `RequestStateCodec` HMAC seal/open for MRTR `requestState`; key-ring rotation (`rs2`) for multi-replica | 3.2.0 (08-31) | S | Needed if we use MRTR statelessly |
| Macros emit cache hints for modern peers (`ttlMs:0`, `public`); defaults filled for hand-written handlers (`ttlMs:0`, `private`) | 3.1.1 (08-05), 3.5.1 (10-05) | S | Real TTLs must be set by hand |
| Legacy-peer down-shaping: strip `resultType`, cache hints, and **non-object `outputSchema`/`structuredContent`** | 3.0.0-beta.2, 3.12.0, 3.11.0 (11-17) | S | Structured output is version-dependent on the wire |
| Reject methods for capabilities not advertised (default) | 3.11.0 | S | |
| `Peer::peer_info()` reports **real clientInfo in stateless mode** (previously an `rmcp` placeholder) | **3.14.0 (12-14)**, PR #1615 | S | Closes the ass-105/107 open question; needs ≥3.14 |
| `RequestContext` meta kept on extract | 3.13.0 (12-09), #1583 | S | Reading `_meta` in handlers |
| Client: TTL-honoring response cache, on by default | 3.0.0 | C | Affects Codex (an rmcp client) |
| Client: cancel abandoned `tools/call` | 3.6.0 (10-20) | C | |

**Evidence**: [spec changelog 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28/changelog); [extensions overview](https://modelcontextprotocol.io/extensions/overview); rust-sdk releases rmcp-v3.0.0 … v3.17.1 (`gh api repos/modelcontextprotocol/rust-sdk/releases`); rust-sdk `README.md`, `ROADMAP.md`, `crates/rmcp/src/transport/streamable_http_server/{tower.rs,session/local.rs,session/store.rs}`, `crates/rmcp/src/handler/server.rs`, `crates/rmcp/src/model.rs` (main, read 2026-12-31); PRs #1105, #1615, #1256, #1340, #1308, #1470, #1120, #1128, #1024, #1392.

**Recommendation**: Size candidates on rmcp ≥3.14. That is the first version where stateless `peer_info()` is real. Treat Events as unavailable in rmcp, Apps as third-party-only, and Tasks as conformance-incomplete. #1229 must set `supported_protocol_versions` explicitly (see G).

---

### Q: "B. Client support matrix (external; the binding constraint). For Claude Code, Codex CLI and OpenCode, which capabilities does each consume today, across both versions: tools, `structuredContent`/outputSchema, resources, prompts, completions, elicitation, sampling, roots, notifications (`list_changed`), progress, cancellation, logging, cache hints, Tasks, Apps and stateless? A capability that no harness consumes has no value now."

**Answer** (as of 2026-12-31; latest versions Claude Code 2.1.358, Codex rust-v0.180.0 2026-12-23, OpenCode v2.7.0 2026-12-29):

| Capability | Claude Code | Codex CLI | OpenCode |
|---|---|---|---|
| **Default protocol** | **2026-07-28 negotiated by default.** Direct HTTP: all installs by 2.1.274 (2026-09-16). stdio: 2.1.292 (2026-10-06). v1 client removed in 2.1.323 (2026-11-12). Opt out with `MCP_PROTOCOL_NEGOTIATION=legacy`. [Stable] | **Legacy by default, and it prefers `2025-06-18`** (`McpProtocolMode::Legacy`). 2026-07-28 sits behind feature `mcp_2026_07_28`, stage **UnderDevelopment**, off by default (main, 2026-12-31). [Experimental] | **Probes 2026-07-28 by default** with legacy fallback (v2.4.0, 2026-11-23); `legacy` setting available. [Stable] |
| Tools | yes; tool search defers definitions by default | yes; tool_search always defers MCP tools | yes; Code Mode is the default (`tools.<server>.<tool>()`) |
| `structuredContent` / outputSchema | Supported since 2.0.21 (2025-10-16). **When `structuredContent` is present, the model sees only it and the text `content` is dropped.** Open bug #79944 (2026-07-21, re-reproduced on 2.1.348, 2026-12-16). Error results drop `structuredContent` (#86032 open). | **PreferStructured by default**: structuredContent replaces the content blocks (`core/src/tools/context.rs`). `mcp_direct_call_mixed_output` (keep both) is UnderDevelopment. On the default 2025-06-18 wire, non-object output is stripped by rmcp. | **Prefers `content` over structuredContent** when both are present (v1.17.12, 2026-06-30); Code Mode gets structured results |
| Server instructions | yes (1.0.52); capped at **4,096 chars** (2.1.296, 2026-10-09); counted in `/context` | yes; "first 512 characters should be self-contained" (docs) | yes, added to the system prompt (v1.17.10, 2026-06-24) |
| Resources | yes: `@server:uri` mentions plus a model-callable resource tool (`ReadMcpResourceTool`) | yes: `list_mcp_resources`/read tools; can be deferred (0.179.0, 2026-12-17) | yes: `list_mcp_resources`, `read_mcp_resource`, template listing (v1.17.10) |
| Prompts | yes, as `/server:prompt` commands | **not evidenced** (no `list_prompts` call in source) | yes, as `<server>:<prompt>` commands |
| Completions | not evidenced | not evidenced | not evidenced |
| Elicitation | Form since 2.1.76 (2026-03-14). URL on 2026-07-28 since 2.1.281 (2026-09-23); on 2025-11-25 since 2.1.287. Elicitation hook. MRTR handling is implied (declares elicitation on 2026-07-28) but not separately documented. | yes (`create_elicitation`; TUI form, numeric fields, URL instructions in 0.174.0, 2026-12-04) | yes (docs) |
| Sampling | not evidenced | not evidenced | not evidenced |
| Roots | yes, outside cloud (2.1.203, 2026-07-07) | not evidenced | partial ("a shared connection has no roots") |
| `list_changed` | yes (2.1.0, 2026-01-07); on 2026-07-28 via a held-open `subscriptions/listen` stream | Logged only; honoring it within a turn is `mcp_tool_list_changed`, UnderDevelopment | yes (Code Mode diffs, v2.2.7, 2026-11-10) |
| Progress | rendered (2.1.153; backgrounded calls 2.1.283) | logged; live progress for Tasks (0.180.0) | resets the timeout (v1.17.8) |
| Cancellation | `tasks/cancel`; disconnect on 2026-07-28 | rmcp ≥3.6 cancels abandoned calls | abort signals (v1.17.0) |
| Logging | not evidenced (deprecated) | written to Codex logs only | not evidenced |
| Cache hints (`ttlMs`) | Parsed (2.1.302 fixed failures when they were missing). Honoring for caching **not evidenced**; has its own discovery cache, off by default. | rmcp client cache is on by default, but only on 2026-07-28 (rmcp omits hints for legacy) | not evidenced |
| Tasks ext. [Beta] | **yes**: 2.1.304+, requires 2026-07-28; background tasks; polling `tasks/get` | yes: 0.180.0 (2026-12-23); gating unverified | not evidenced |
| Skills ext. [Beta] | **yes**: beta 2.1.332 (2026-11-24); **GA 2.1.353 (2026-12-18)**; on by default for Pro/Max; Team/Enterprise default-on from 2027-01-21 | not in the MCP matrix (Codex `skills.*` is its own host catalog) | **yes**, on by default (v2.6.0, 2026-12-17) |
| Events ext. [Beta] | **public beta**: 2.1.345, `CLAUDE_CODE_EXPERIMENTAL_MCP_EVENTS=1`, poll + push, requires 2026-07-28, claude.ai sign-in | not evidenced | **push** (v2.4.0, 2026-11-23) + poll fallback (v2.7.0, 2026-12-29) |
| Apps ext. [Stable] | **no in CLI/VS Code** (feature request #116997 open, 2026-12-14); Desktop Code tab renders | `enable_mcp_apps` UnderDevelopment | experimental in Desktop behind `mcp_apps` (v2.6.3, 2026-12-17) |
| Channels (Claude-specific push) | research preview (2.1.80); **cannot deliver on a 2026-07-28 connection** (docs) | — | — |
| Output limits | 25k-token default (`MAX_MCP_OUTPUT_TOKENS`); text over 50k chars is persisted to a file; `_meta["anthropic/maxResultSizeChars"]` up to 500k; `_meta["anthropic/alwaysLoad"]` | per-tool `output_token_limit` | not evidenced |
| **Stateless serving consumed** | **yes** (the default) | no (default legacy) | **yes** (the default; pools 2026-07-28 remote servers across directories, v2.5.0, 2026-12-09) |

**Evidence**:
- **Claude Code:** [code.claude.com/docs/en/mcp](https://code.claude.com/docs/en/mcp) (read 2026-12-31); `anthropics/claude-code/CHANGELOG.md` mapped to npm `time` for release dates; issues #79944, #117717, #111999, #86032, #116997.
- **Codex:** `openai/codex` main: `codex-rs/rmcp-client/src/protocol_mode.rs`, `codex-rs/features/src/lib.rs`, `codex-rs/core/src/tools/context.rs`, `codex-rs/rmcp-client/src/logging_client_handler.rs`. Release notes rust-v0.169–0.180. [Codex MCP docs](https://learn.chatgpt.com/docs/extend/mcp?surface=cli). Codex runs on rmcp 3.14.0 (0.179.0).
- **OpenCode:** [opencode.ai/docs/mcp-servers](https://opencode.ai/docs/mcp-servers/); `anomalyco/opencode` releases.
- **Cross-check:** [extension client matrix](https://modelcontextprotocol.io/extensions/client-matrix) (raw `.mdx`, last commit 2026-12-28). Claude Code is listed with Skills ✓, Tasks ✓ and Events (poll, push); OpenCode with Skills ✓ and Events (push); Codex is absent.

**Recommendation**:
- Capabilities that all three harnesses consume today: tools, server instructions, resources (through model tools) and elicitation.
- Consumed by two of three: prompts (Claude Code and OpenCode), Skills (Claude Code and OpenCode), stateless 2026-07-28 (Claude Code and OpenCode).
- Consumed by Claude Code only: Tasks. Events is a Claude Code beta, OpenCode has push.
- Consumed by none of the three CLI harnesses: completions, sampling, logging, MCP Apps.
- **The structuredContent behaviour is the binding constraint for any structured-output candidate.** Claude Code and Codex hand the model `structuredContent` *instead of* the text. Adding `structuredContent` therefore replaces whatever curated text the model sees today, unless the two are equivalent.

---

### Q: "C. Ecosystem usage (external). How do comparable MCP servers (knowledge, memory or retrieval servers, and notable rmcp adopters) use these capabilities? Which patterns proved out, and which were abandoned?"

**Answer**:

| Server | Observed usage (date of source) |
|---|---|
| **Official `server-memory`** (modelcontextprotocol/servers, TS; commits through 2026-12-13) | Every tool has an `outputSchema`, and `structuredContent` mirrors the text (`JSON.stringify(graph)` + `structuredContent: {...graph}`). Tool annotations (`readOnlyHint`, `idempotentHint`). Graph exposed as a **resource**, with update notifications on 2026-07-28 via `subscriptions/listen` and `resources/subscribe` for 2025 clients. |
| **GitHub MCP server** (Go; README main 2026-12-31) | **Gates `outputSchema`/`structuredContent` on the negotiated version ≥2026-07-28.** Legacy and unknown versions get the original text byte-for-byte. Uses **compact DTOs** rather than raw REST objects, and the JSON text equals the structured content. Toolsets plus `--read-only` to shrink the surface. **Skills replace server instructions** when enabled (`--features=skills`, off by default). One MCP App UI (`ui://.../get-me`). Insiders mode for experimental features. |
| **Apollo MCP Server** (rmcp 3.13; maintained with an rmcp maintainer) | 2.0.0 (2026-10-05): dual-version, 2025-11-25 + 2026-07-28 (`server/discover`, `subscriptions/listen`, cache hints, SEP-2243 headers, `x-mcp-header` via `param_headers`). `outputSchema` is **opt-in** (`overrides.enable_output_schema`). Deterministic tool order "for client-side tool-list caching and LLM prompt cache reuse". MCP Apps. Per-bearer rate limit before validation (10 rps, burst 50). Session ids still emitted in telemetry (`mcp.session.id`). |
| **Basic Memory** (5.1k★; README 2026-12-30) | Tools default to **text**; JSON only on `output_format="json"` (one tool defaults to JSON). Read-only mode keyed on `readOnlyHint`. Has prompts and resources modules. **Proactive context comes from a Claude Code plugin with hooks** (session-start briefing, pre-compaction checkpoint), not from MCP push. |
| **mcp-memory-service** (2.2k★; README 2026-12-30) | **Claude Code hooks and Codex hooks** call its HTTP API for automatic context retrieval at session start. Its own SSE events channel, not MCP Events. |
| **Graphiti MCP** (Zep; 2026-12-30) | Plain tools over HTTP or stdio. README warns: reference implementation, no auth. No use of new capabilities observed. |
| goose (rmcp adopter, client) | MCP Apps host ✓ (matrix). |

**Patterns that proved out**:
1. **Structured output gated by negotiated version, with legacy text unchanged** (GitHub). rmcp now does the non-object half automatically (3.11.0).
2. **Text ≡ structured**: the same compact DTO in both (GitHub, official memory). This matters because Claude Code and Codex show the model only `structuredContent`. Servers whose structured payload is a *subset* of the text broke in Claude Code: Gmail connector (#111999) and Microsoft Fabric IQ (#117717), closed as duplicates of the still-open #79944.
3. **Surface reduction**: toolsets, read-only mode, deferred tool loading, and description caps (Claude Code 4,096 chars, Codex 512-char self-contained instructions). Deterministic `tools/list` order for caching.
4. **Hook-based proactive injection for memory servers.** Both memory servers that deliver proactively do it through harness hooks. I found no memory or knowledge server using MCP Events or `subscriptions/listen` to push context into an agent.
5. **Skills over MCP** has moved from experiment to shipping. Claude Code went GA on 2026-12-18 and OpenCode turned it on by default on 2026-12-17. GitHub uses Skills to replace server instructions.
6. **Dual-version serving** rather than a hard cut-over (Apollo, GitHub, the official memory server).

**Patterns abandoned or deprecated**:
- **Sampling, Roots and Logging** were deprecated in the spec (SEP-2577), and none of the three harnesses shows consumer evidence for sampling or logging.
- `resources/subscribe` and the GET stream were replaced by `subscriptions/listen`.
- SSE resumability was removed.
- URL-elicitation-required error `-32042` and `elicitationId` were removed; MRTR replaces them.
- Blocking `tasks/result` and `tasks/list` were removed.
- The HTTP+SSE transport was removed (Apollo 1.5.0).
- Claude Code's own **Channels** push cannot run over 2026-07-28 connections.
- **Structured payloads used as UI-only side data** (the MCP Apps "not added to model context" convention) conflict with Claude Code's structured-only model view (#79944 comment, 2026-12).

**Evidence**:
- Raw sources: `modelcontextprotocol/servers/src/memory/index.ts`, `github/github-mcp-server/README.md`, `apollographql/apollo-mcp-server/CHANGELOG.md`, `basicmachines-co/basic-memory/README.md`, `doobidoo/mcp-memory-service/README.md`, `getzep/graphiti/mcp_server/README.md` (all main, retrieved 2026-12-31).
- Claude Code issues cited above.

**Recommendation**: Copy GitHub's pattern for any structured-output candidate: version-gate it, use one DTO for text and structured content, and leave legacy text untouched. Keep hooks as the proactive-delivery path. The ecosystem has no proven MCP-native push for memory delivery, and the Events extension it would need is Beta, absent from rmcp and in Claude Code public beta only.

---

### Q: "G (external track). Stateless semantics in 2026-07-28, rmcp 3.x stateless support and its maturity, which clients have adopted stateless (re-check the ass-107 trigger: Claude Code GA support), and the value other servers report from stateless serving."

**Answer**:

**Semantics.**
- Each request is self-describing: version, capabilities and clientInfo travel in `_meta`.
- No session or handshake. Any replica can serve any request.
- Cross-call state must be explicit: server-minted handles in tool arguments, or MRTR `requestState`, which must be integrity-protected.
- Server→client traffic is limited to the stream of the request in progress, plus an opt-in `subscriptions/listen` stream for list and resource changes.
- Closing a stream cancels its request, and nothing resumes.
- Authentication is per request, which our bearer layer already does (ass-105).

**rmcp 3.x support.**
- Stateless serving is automatic for 2026-07-28 requests, and `legacy_session_mode=false` extends it to legacy clients. Conformance is 30/30 for both dated suites.
- Maturity is **functional but still churning**. Stateless-path correctness fixes have kept landing every month:
  - 3.0.1: negotiate stateless versions.
  - 3.1.0: strict metadata.
  - 3.2.0: concurrent HTTP requests.
  - 3.6.0: per-request schema lookup; reject server→client requests to 2026-07-28 peers.
  - 3.13.0: `_meta` preserved on extract.
  - **3.14.0 (2026-12-14): real `peer_info()` in stateless mode. Before this, every stateless client showed up as `rmcp`.**
  - 3.15.0: missing `resultType`.
  - 3.17.1 (2026-12-28): panic handling.
  - Open: #1726, a configurable completion deadline for stateless responses.
- The handler factory runs per request in stateless mode, so per-connection handler state does not survive between calls.

**Client adoption. The ass-107 trigger (Claude Code GA support for `2026-07-28`) is met.**

| Client | Status |
|---|---|
| Claude Code | Default negotiation since 2.1.274 (2026-09-16, HTTP) and 2.1.292 (2026-10-06, stdio). Sole runtime since 2.1.323 (2026-11-12). Docs: "connects to MCP servers only through the v2 client runtime … supports MCP protocol revision 2026-07-28". |
| OpenCode | Default since v2.4.0 (2026-11-23). |
| Codex | Still legacy (2025-06-18) by default. 2026-07-28 is UnderDevelopment. |
| claude.ai connectors | Default since 2.1.295 (2026-10-08) on installs that fetch no flags. |

The second half of the ass-107 trigger, a stateless attribution design, is internal (G-internal). rmcp 3.14 removes its main external blocker, because `peer_info()` now reflects per-request `_meta.clientInfo`.

**Value other servers report.**
- **No measured outcomes found.** The migration write-ups I read give no figures for latency, connection count or cost: AAIF (2026-07-29), bex.co (2026-09-06), sandbase.ai (2026-08-12, updated 2026-12-25). The benefits they claim are qualitative: no sticky sessions, no session store, round-robin load balancing, gateways can route on headers.
- **The indirect evidence is stronger.** All three harnesses shipped fixes in December 2026 for the legacy failure mode of sessions lost on server restart:
  - Claude Code 2.1.353 (2026-12-18): reconnect to servers answering "Invalid session ID" after a restart.
  - Codex 0.174.0 (2026-12-04): recover when a reply hits an expired HTTP session.
  - OpenCode v2.4.5 (2026-12-04) and v2.6.0 (2026-12-17): "no valid session ID" replies, and 404s during restarts.

  Stateless removes that failure class.
- Connection consolidation is shipping on the client side: OpenCode pools 2026-07-28 servers (v2.5.0), Codex enables connection sharing by default (0.173.0).
- Counter-evidence: Claude Code 2.1.283 had to fix a stateless server's transient 404 mid-redeploy, and 2.1.233 had to fix endless `subscriptions/listen` reopen loops.
- Claude Code keeps one long-lived `subscriptions/listen` stream per server for `list_changed`, so stateless does not mean zero held connections.

**Recommendation**:
1. Treat the ass-107 client trigger as **met** (Claude Code, 2026-11-12).
2. For #1229, explicitly pin `supported_protocol_versions` to `known_up_to(&V_2025_11_25)`. Without the pin, Claude Code and OpenCode go stateless the moment we deploy, before any attribution redesign exists.
3. Base any stateless enablement on rmcp ≥3.14.
4. If restart resilience is wanted before stateless, rmcp's `SessionStore` (legacy session restore) is a lower-risk alternative to evaluate.

---

## Unanswered Questions
- **Does Claude Code send `io.modelcontextprotocol/clientInfo` in `_meta` on every 2026-07-28 request?** It is a SHOULD in the spec. TypeScript SDK 2.x probably does, but I did not read the source. This decides whether stateless attribution can rely on `_meta.clientInfo`. Needs a wire capture (PoC).
- **Does Claude Code handle MRTR `input_required` on plain `tools/call`**, outside Tasks? It is implied by its elicitation declaration on 2026-07-28 but not documented. Needs a PoC.
- **Does Claude Code honor `ttlMs` for caching?** Not evidenced. Needs a wire capture.
- **Codex Tasks (0.180.0): does it work without `mcp_2026_07_28`?** I did not trace the gating.
- **Will Codex enable 2026-07-28 by default, and when?** No public date. The flag is UnderDevelopment.
- **Does #79944 (structured-only model view) get fixed?** It is open with no maintainer commitment, and its resolution changes the structured-output cost/benefit.
- **rmcp Tasks conformance**: 9 expected failures. I did not check whether they affect server-side use.

## Out-of-Scope Discoveries
- **#1229 risk, high priority.** With rmcp 3.x defaults, the upgrade is not "functionality unchanged" for Claude Code ≥2.1.274 and OpenCode ≥2.4.0, because both negotiate 2026-07-28 and get stateless serving. The fix is a one-line `supported_protocol_versions` override plus a regression test asserting that a `server/discover` probe gets no 2026-07-28. Hand this to F and the #1229 owners.
- **The `allowed_hosts` default is loopback-only** in rmcp 3.x's `StreamableHttpServerConfig`. A non-loopback deploy (personal-cloud, Tailscale) gets rejected unless it is configured. Check this in #1229.
- **Codex's default legacy version is 2025-06-18, not 2025-11-25.** The #1229 test matrix should include a 2025-06-18 initialize.
- **Claude Code vendor `_meta` keys** (`anthropic/maxResultSizeChars`, `anthropic/alwaysLoad`) are zero-protocol-cost levers for briefing and search payload size and for tool-load behaviour. Worth weighing in E against D's payload data.
- **Skills over MCP** (Claude Code GA, OpenCode default, rmcp 3.9+) is a possible way to ship Unimatrix's agent procedures from the server instead of from `.claude/` files. It is a new surface: skills can direct code execution, and Claude Code runs no security scan on non-connector servers. This may warrant its own spike.

## Recommendations Summary
- **A**: Inventory against rmcp ≥3.14 (stateless `peer_info` fixed 2026-12-14). Events is not in rmcp, Apps is third-party only, and Tasks is conformance-incomplete. rmcp defaults advertise 2026-07-28 and serve it statelessly.
- **B**: Consumed by all three harnesses: tools, instructions, resources-as-tools, elicitation. Claude Code + OpenCode: prompts, Skills, stateless. Claude Code only: Tasks. Consumed by none of the CLIs: completions, sampling, logging, Apps. Claude Code and Codex replace text with `structuredContent` in the model view. Every claim is dated 2026-12-31.
- **C**: Copy GitHub's version-gated, DTO-equivalent structured output. Hooks, not MCP push, are the proven proactive path for memory servers. Sampling, Roots and Logging are deprecated, and Skills over MCP is now shipping in Claude Code and OpenCode.
- **G-external**: The ass-107 Claude Code trigger is **met** (GA 2026-11-12; default since 2026-09-16 for HTTP). Codex is still legacy. No measured stateless gains are published; the real value is removing the session-loss-on-restart bug class. **#1229 must pin `supported_protocol_versions` ≤2025-11-25** to stay legacy-only.

## Sources (retrieved 2026-12-31)
- MCP spec changelog 2026-07-28: https://modelcontextprotocol.io/specification/2026-07-28/changelog
- Extensions overview / client matrix / Events / Skills: https://modelcontextprotocol.io/extensions/overview, https://modelcontextprotocol.io/extensions/client-matrix (raw `docs/extensions/client-matrix.mdx`, last commit 2026-12-28), https://modelcontextprotocol.io/extensions/events/overview, https://modelcontextprotocol.io/extensions/skills/overview
- rust-sdk releases rmcp-v3.0.0 (2026-07-28) … rmcp-v3.17.1 (2026-12-28); README.md, ROADMAP.md, `tower.rs`, `session/local.rs`, `session/store.rs`, `handler/server.rs`, `model.rs` (main); PRs #1105, #1615, #1256, #1340, #1308, #1470, #1120, #1128, #1024, #1392; issues #1488, #1726
- Claude Code docs https://code.claude.com/docs/en/mcp; CHANGELOG.md (anthropics/claude-code) with npm registry dates; issues #79944, #86032, #111999, #116997, #117717
- Anthropic, "Bringing MCP 2026-07-28 to Claude" (2026-07-28): https://claude.com/blog/bringing-mcp-2026-07-28-to-claude (said "rolling out"; superseded by the changelog evidence)
- Codex: openai/codex main (`rmcp-client/src/protocol_mode.rs`, `features/src/lib.rs`, `core/src/tools/context.rs`, `rmcp-client/src/logging_client_handler.rs`, `core/src/config/mod.rs`); releases rust-v0.169.1–v0.180.0; https://learn.chatgpt.com/docs/extend/mcp?surface=cli
- OpenCode: https://opencode.ai/docs/mcp-servers/; anomalyco/opencode releases v1.17.x–v2.7.0
- Ecosystem: modelcontextprotocol/servers `src/memory/index.ts`; github/github-mcp-server README; apollographql/apollo-mcp-server CHANGELOG (2.0.0 2026-10-05 … 2.5.0 2026-12-23); basicmachines-co/basic-memory README; doobidoo/mcp-memory-service README; getzep/graphiti `mcp_server/README.md`
- Migration write-ups (secondary, no measurements): AAIF 2026-07-29 https://aaif.io/blog/migrate-sessions-to-stateless-requests-with-mcp-2026-07-28; bex.co 2026-09-06 https://bex.co/blog/2026/09/06/mcp-stateless-http-migration; sandbase.ai 2026-08-12 https://www.sandbase.ai/blog/mcp-stateless-migration-guide-2026/
