# ASS-112 — OpenCode as the heading-primary harness: capability re-baseline, Claude-behind-OpenCode behaviour, and client architecture

Issue: #1093. Input to #998 (OpenCode v2 hook harness), #1091, and C18 (#5834).
Status: **SIGNED OFF** by the human on 2026-12-31 (uni-zero). Ready for a research session.

## Question
On the current OpenCode release, what can Unimatrix actually do (observe, inject, attest), and how does that change with the model route behind OpenCode, Claude in particular? What client architecture lets OpenCode become the primary harness while Claude Code stays a supported backup?

## Headline acceptance bar: deterministic identity and telemetry
The governing rule (human, 2026-12-31): **identity and telemetry come from the harness, never the agent.** Agent-supplied fields (`agent_id`, `session_id`) are hints at most.

The spike's primary verdict is pass, partial or fail, **for each harness and route** (OpenCode R1, R3 and non-Claude; Claude Code). The question is whether the client can deliver **harness-attested** values for each of these fields on **every hook event and every MCP call**, with no agent-supplied input:

| Field | Required on hooks | Required on MCP calls |
|---|---|---|
| session id | yes | yes, by an exact join with no time-window or heuristic correlation |
| parent session id | yes | yes |
| agent type (validated by the harness) | yes | yes |
| model and provider | yes | yes |
| usage (tokens, cost where available) | yes, per turn or step | n/a |

Questions 2, 3, 4, 8 and 10 each feed this bar. For each cell, say which channel carries the value: a hook payload, MCP `_meta` or headers set by the plugin, a server-side join (for example `claudecode/toolUseId` ↔ PreToolUse `tool_use_id`), or the harness's session store. Give its evidence class and any gap. Related defects this bar resolves: #1240 (MCP handlers cannot resolve the harness session), opencode-002 UMX-1 (model attribution) and UMX-2 (harness-neutral cycle telemetry).

## Why it matters
- **Direction.** The human set it on 2026-12-23 and refined it on 2026-12-31. OpenCode is *heading* toward primary because it routes to many models (Claude, Codex/OpenAI, local) from one harness. Claude Code stays supported as a backup. There is not yet enough confidence to declare OpenCode primary, and this spike builds that confidence or shows why it is unwarranted.
- **Current state.**
  - OpenCode is retrieval-only (C18 🟡).
  - The vnc-049 plugin targets v1 and never injects.
  - arch-research opencode-002 (2026-12-23, v2.6.7) proved hosting and injection on a research rig. It ruled "dual-home, do not migrate", and the blocking gaps it found are in Unimatrix, not in the harness.
- **The smarter system.** Today arch-research runs OpenCode by symlinking Claude agent definitions and skills, so it uses none of OpenCode's own features. The prize is a system that uses them: per-agent model assignment (for example a Codex architect reviewing Claude-written code, and vice versa), mechanical permissions, and per-request context control. Unimatrix's role is to make that multi-model work attributable and learnable.
- **Goals advanced.**
  - `personal-cloud`: C14 and C18 multi-LLM parity.
  - `proactive-delivery`: PD1, PD2 and PD4 on every harness.
  - `self-learning`: SL1 attribution to the work, now including model and provider.
  - `platform`: the client becomes a presented L3 surface (PL-7, PL-8).
  - Feeds `trusted-identity`: a per-call agent type attested by the harness.

## Constraints
**Hard** (fixed):
- Claude Code must not regress. It is the supported backup, and no goal `done_when` may depend on OpenCode alone (ass-111 S6). OpenCode-only depth is additive and degrades cleanly elsewhere.
- Hooks run on the Node client only, never on the Rust binary.
- Unimatrix owns the attestation payload format. A harness break changes the adapter, never the server contract.
- v2 only; v1 is not supported.
- Fail-open: a plugin fault never breaks the OpenCode session.
- Every route used must be permitted by its vendor terms for single-owner use (see opencode-002 W4).

**Hypothesis** (challengeable):
- OpenCode becomes primary. The spike may conclude that it should not, or not yet.
- The Claude Agent route (R1, subscription) is the default Claude path.
- One harness-neutral client core with native plugin adapters is the right client shape.

## Build on (do not redo)
- **arch-research `product/research/opencode-002/`** (github.com/dug-21/arch-research, v2.6.7, 2026-12-23): `REPORT.md`, `findings-W1.md` to `findings-W7.md`, and the gate reports. The PoC code is on branch `research/opencode-002` @ `a1a0106`. It is the primary prior art; see Contributed inputs.
- `product/research/ass-106/ass-106-findings.md`: the v1 extension-surface map.
- `product/research/ass-111/ass-111-s6-findings.md`: the 2.4.1 PoC, P1–P7 attestation.
- `product/research/ass-114/ass-114-findings.md`: the OpenCode `_meta` `sessionID` correlator (E #1), Skills over MCP, OpenCode negotiating `2026-07-28` by default, and the hook-client size-cap headroom.
- `product/research/ass-115/ass-115-findings.md`: the measured as-is attribution baseline (Claude Code, cloud HTTP only; OpenCode and UDS n=0). It gives the mechanism map (A), the "current state" numbers for the acceptance bar (declared 5/5, MCP session 0/1,099), and the ranked design questions in E: a durable `cycle_events.session_id`, inference that accepts only declared cycle IDs, the per-turn registry drain, and the cycle window scope.
- `packages/unimatrix/opencode-plugin/`: the vnc-049 plugin (v1, observation only).
- vnc-049 ADR-004 (#5741) and ADR-009 (#5746); nan-024 ADR-006 (#5947); C18 (#5834); PD2; PD4 (#5534).

## Questions
Each answer must be **validated on a real binary of the current OpenCode release at spike start** (V) unless marked otherwise. Source-read (S) and docs-only (D) findings are labelled as such. Where opencode-002 already holds V evidence on 2.6.7, re-validate it on the current release rather than re-deriving it.

**Protocol and server build.** Every finding that touches MCP records the negotiated protocol version and the server build it ran on. Today rmcp 1.7 answers `server/discover` with a 422 and OpenCode falls back to the old protocol. After #1229 the server is pinned to `known_up_to(V_2025_11_25)` (ass-114 F). Validate Q4 and the headline matrix on the server that will be current when #998 is designed, so the results carry over.

1. **Delta 2.6.7 → current.** What changed in plugin/hook types and session APIs since opencode-002's pin? Is `experimental.step` still the injection surface? Has it left experimental?
2. **Injection: can the model actually see it, on each route?** Run each case end to end on **R1 (Claude Agent) and R3 (direct Anthropic API)**, plus one non-Claude route:
   - PreCompact, both manual `session.compact` (opencode-002 W2 case D passed on R1) **and automatic compaction**. Under R1, the Claude Code subprocess may compact on its own, invisible to OpenCode hooks (`disableAllHooks`, Unimatrix #395). Does a restore payload survive that, and which side owns compaction on each route? This is the central unknown.
   - User-prompt injection through `chat.message` parts.
   - Subagent injection at or before the first turn. Is upstream FR #20387 resolved?
   - Session start.
   - The latency of each synchronous round trip (plugin → client → server), checked against a budget.
3. **Observation.** Map all 7 canonical events. Are Stop and SessionStart first-class yet? Since OpenCode keeps no transcript file, where does usage and message content come from (#1091 gap 1, opencode-002 F12)?
4. **Identity.** Re-validate P1–P7. Can a plugin set `_meta` or headers on outbound MCP calls, on a channel distinct from arguments the LLM writes? Does OpenCode's own `_meta` `sessionID` (ass-114) give that channel? Has the confinement of credentials away from the LLM's shell changed?
   - **Wire capture (stateless readiness, ass-114 G).** Capture the stdio wire for both harnesses. Does each request carry `_meta.clientInfo` and `MCP-Protocol-Version`? What happens when a harness negotiates `2026-07-28` through our bridge? Add a `clientInfo` / `client_type` row to the headline matrix (bears on #1135, where the bridge stamps its own name).
5. **Better-than-Claude-Code opportunities.** Rank the following by delivery value, and mark each as additive or as needing a contract change:
   - per-request context mutation;
   - per-agent tool filtering and model assignment;
   - mechanical permissions (single-writer);
   - hashing of agent definitions;
   - local models.
6. **Stability and pinning.** What is the v2 release cadence, and what has broken since 2.6.7? Recommend a pinned minor range and the CI fire-test shape (#1000).
7. **Parity verdict.** For each Claude Code capability (PD1, PD2, PD4, C14 observation, T2 identity), does OpenCode on the current release reach parity, exceed it, or fall short? Give evidence for each route.
8. **Claude behind OpenCode: how the two systems really interact.** The human has used R1 and it works, but each system documents its own specifics.
   - **Route mechanics.** On R1 and R3:
     - who owns the system prompt, tool execution, prompt caching and compaction;
     - which OpenCode context mutations reach the model (#395: not all of them do);
     - what the Claude Code runtime inside R1 adds or suppresses.
   - **Tool calls.** How are Unimatrix MCP tools presented to the model on each route? Cover names, schemas, server instructions, and eager versus deferred loading. Do agents call `context_*` as correctly as under Claude Code? Answer this with a side-by-side run of the same task.
   - **Code Mode and structured output (ass-114 B).** OpenCode defaults to Code Mode, where the model calls tools through code. Do `context_*` calls behave correctly under it? OpenCode prefers `content`; Claude Code shows the model only `structuredContent`. Note how the two harnesses would diverge if we later adopt structured output.
   - **Telemetry and attribution.** Can every Unimatrix write and hook event be attributed to provider, model, session and parent session on each route? Today this fails on the Claude Code baseline too (opencode-002 UMX-1, UMX-2). What does Unimatrix need to receive in order to record it?
   - **Plan and cost accounting.** What can be measured per session on each route, and where does R1 plan usage show up?
9. **The smarter system: using OpenCode's own features.** Leave the symlinked port behind.
   - What is the native OpenCode form of our agent definitions, skills, protocols and rules? Compare generated, symlinked and native.
   - Which uni-* workflows gain from per-agent model assignment? Cross-model review is the example: a Codex architect reviewing Claude development, and vice versa.
   - What must Unimatrix record so that cross-model work is traceable and can be learned from? Examples are model on every entry and model-aware retrieval.
   - **Out of scope:** model-routing *policy*, meaning which model for which role. In scope: what any routing choice requires of Unimatrix.
10. **Client architecture.** What client shape serves OpenCode as the primary harness and Claude Code as the backup?
    - **Core and adapters.** What belongs in a harness-neutral core, and what adapter contract does each harness implement?
    - **OpenCode as the client.** Should the OpenCode plugin *be* the client, running in-process JS with no process spawned per event? What does that do to the hook-client size cap and spawn latency?
    - **Claude Code plugin.** Should a Claude Code plugin (bundling hooks, the MCP server, skills and agents) replace `init`'s config merging (C-DARK, #1036)?
    - **Distribution.** How is each adapter versioned and distributed?
    - **Skills delivery.** Plugin-shipped skills versus Skills over MCP (ass-114 E #8).
    - **MCP transport for OpenCode (ass-114 G: the bridge gates stateless).** Compare keeping our stdio bridge, OpenCode's own remote-MCP client over HTTPS directly (no bridge; the bearer sits in `opencode.json`, UMX-3), and the plugin carrying the transport. For each, give a verdict on stateless readiness, credential confinement, and whether it can carry the identity stamp.
    - **Regression bar.** What test proves Claude Code has not regressed?

## Contributed inputs
Each contribution is recorded with its source, the questions it answers, the OpenCode version tested, and its evidence class (V/S/D). The researcher re-validates anything below V, and anything V on a version older than the current release.

| Source | Question(s) | OpenCode version | Evidence | Notes |
|---|---|---|---|---|
| arch-research opencode-002 W2 | 2 | 2.6.7 | V (R1 and OpenAI) | Native v2 plugin with `ctx.session.hook("experimental.step")`. Admission, child, resume and **manual** post-compaction injection all passed 3/3 with clean controls on R1 and on OpenAI. Automatic or in-step compaction was **not** tested. |
| arch-research opencode-002 W3 | 5, 9 | 2.6.7 | V | Depth-3 nesting across providers. Lineage comes from `parentID`. A child's model override is honoured silently, and a roughly 10-line `execute.before` guard enforces an allowlist. |
| arch-research opencode-002 W4 | 8 | 2.6.7 | S/D | Routes R1–R4 with a terms, cost, hooks and injection matrix. R1 runs the unmodified Claude Code binary with hooks off and only OpenCode MCP tools. **R3 has no runtime evidence** (W2b dormant). |
| arch-research opencode-002 W5 | 7, 8, 9 | 2.6.7 | V | Parity table F1–F13 and a multi-model shakedown. CC and OC-C passed 5/5 at equal cost and time. OpenAI passed 4/6 and local 0/3, with fabricated success. Per-agent model alias (F2) was not exercised. Small n. |
| arch-research opencode-002 W6 | 4 | 2.6.7 | V | Two-repo isolation and enrolment. Credential isolation is an owner blocker (UMX-3). |
| arch-research opencode-002 W7 / REPORT | 8, 9, 10 | 2.6.7 | S | Unimatrix backlog UMX-1 to UMX-11. UMX-1 (model/provider attribution) and UMX-2 (harness-agnostic cycle telemetry) block migration and fail on Claude Code too. UMX-4 is the supported native v2 adapter. |

## Method
- **Breadth:** code+ecosystem
- **Approach:** proof-of-concept (questions 2, 3, 4 and 8 need live runs) plus investigation (questions 1, 5, 6, 9 and 10)
- **Confidence required:** validated for questions 2, 3, 4, 7 and 8; directional for questions 1, 5, 6, 9 and 10
- **Routes:** R1 is the default Claude path. R3 needs an owner-provisioned API key; if the owner does not provide one, R3 questions are reported as unanswered, not inferred. One non-Claude route is also required (OpenAI/Codex).

## Output
`ass-112-findings.md`:
- **The headline verdict**: the deterministic identity and telemetry matrix (fields × harness/route), with channel, evidence class and gap in each cell. It ends in an overall pass, partial or fail for each harness.
- A parity matrix of Claude Code against OpenCode (current release), for each capability and **each route**, with the evidence class in every cell.
- An injection verdict for each hook and each route (works / works-experimental / unreachable), including the automatic-compaction verdict, with the run that proves each.
- A "how they interact" section for question 8, covering prompt, tool, compaction, caching and telemetry ownership on R1 and R3.
- A ranked list of better-than-Claude-Code opportunities, and the Unimatrix requirements for cross-model work (question 9).
- A recommended client architecture: core and adapter contract, plugin-as-client verdict, Claude Code plugin verdict, distribution, and the regression bar (question 10).
- A primary-readiness verdict: what must be true before OpenCode is declared primary. Reconcile it with opencode-002's "dual-home" ruling.
- A recommended pinned version range and CI fire-test design.
- A rewritten #998 scope, proposed C18 `done_when` corrections, and proposed issues for UMX-1 and UMX-2 if they are confirmed, ready for a design session.

## Out of scope
- Building or fixing the plugin (that is #998 delivery).
- Server-side identity enforcement (PL-4 fail-closed, `trusted-identity` design).
- Model-routing policy, meaning which model serves which role.
- OpenCode v1.
- Hosted or multi-user use of R1, which is invalid under its terms.
