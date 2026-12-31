# ASS-114 — rmcp 3.x / MCP 2026-07-28 opportunity evaluation

**Status:** Phase 1 complete. Approved by the human on 2026-12-31.

## Question
#1229 moves us to rmcp 3.x with functionality unchanged. With that baseline in place, which MCP spec and rmcp 3.x capabilities would improve how Unimatrix works, given how our agents use the tools today and how other servers and harness clients actually use those capabilities? What should we evaluate as enhancements, and in what order?

## Why it matters
The MCP wire is the primary surface for `proactive-delivery`, `personal-cloud` and `platform`. ass-105 listed opportunities without evaluating them ("flag, don't design"). ass-107 settled readiness and migration only. After #1229, adopting a capability costs a feature, not a migration. Without a ranked view, we will either leave value unused or adopt capabilities no client consumes.

## Prior art (build on, do not redo)
- `product/research/ass-105/ass-105-findings.md` §D: the opportunity list (SEP-2106 structured output, SEP-2549 cache hints, SEP-2322 MRTR elicitation, SEP-1865 MCP Apps, SEP-2567 stateless). Security posture: keep Tasks, Apps and MRTR off by default.
- `product/research/ass-107/ass-107-findings.md`: readiness, back-compat in legacy session mode, the stateless attribution anchors (`peer_info`, `client_type_map`), and the revisit trigger for stateless serving.
- #1229: upgrade scope, and the decision not to change the tool contract.
- #1014 (ass-108): OAuth for the claude.ai connector. Referenced here, not answered.
- Unimatrix pattern #4301 (tool descriptions drift from code) and #4699 (rmcp coupling).

## Goal questions
- **A. Capability inventory (external).** What does MCP `2026-07-28` contain beyond `2025-11-25`, plus anything rmcp 3.0–3.17 ships beyond the spec, such as session limits, tower layers or extension hooks? For each capability: is it stable or experimental, is it server-side or client-side, and does it require stateless serving?
- **B. Client support matrix (external; the binding constraint).** For Claude Code, Codex CLI and OpenCode, which capabilities does each consume today, across both versions: tools, `structuredContent`/outputSchema, resources, prompts, completions, elicitation, sampling, roots, notifications (`list_changed`), progress, cancellation, logging, cache hints, Tasks, Apps and stateless? A capability that no harness consumes has no value now.
- **C. Ecosystem usage (external).** How do comparable MCP servers (knowledge, memory or retrieval servers, and notable rmcp adopters) use these capabilities? Which patterns proved out, and which were abandoned?
- **D. Our usage (internal).** How do Unimatrix's tools and our agents use the wire today, and where does it fall short? Cover JSON-in-text returns, briefing and search payload size, the 18-tool surface and description load, the hook and injection path versus MCP-native push, and server instructions. Use code, query_log/observations, and agent and skill definitions.
- **E. Opportunity ranking.** Map A×B×D into candidates. Rate each on goal and capability advanced (cite the capability ID), value, client support today, cost, security surface, and whether it needs stateless serving. Classify each as **adopt next**, **evaluate (needs PoC)**, **wait for clients**, or **decline**.
- **G. Stateless serving: value and feasibility, not design.** What would stateless `2026-07-28` serving offer Unimatrix? Look specifically at how the hook client interacts with the server for search, injection, observe and briefing, alongside the MCP tool path. Questions to answer:
  - What in that path depends on sessions today (`Mcp-Session-Id`, `client_type_map`, `peer_info`, the session keep-alive from #830)?
  - What would stateless serving change in latency, connection count, scale-out, and resilience to restarts and reconnects?
  - What does it cost to attribute and condition delivery by session?
  - Is it feasible with rmcp 3.x and the clients we support today?

  The output is a value proposition plus a feasibility verdict, not a design. G splits across both tracks: the internal track maps the hook and tool paths and their session dependencies; the external track covers stateless semantics, rmcp 3.x stateless support, and which clients have adopted it.
- **F. Fit with #1229.** Should any candidate be folded into #1229 because it touches the same code at near-zero marginal cost? This checks the decision not to change the tool contract; it does not reverse it.

## Method
- **Breadth:** code+ecosystem
- **Approach:** evaluation
- **Confidence required:** directional
- **Mode:** dual-track. Track 1 is external (A, B, C) and goes to `uni-external-researcher`. Track 2 is internal (D) and goes to `uni-spike-researcher`. G is split across both tracks. A synthesis step answers E, F and G.

## Target outputs
`product/research/ass-114/ass-114-findings.md`:
- the capability inventory (A);
- the client support matrix, with evidence and dates (B);
- the ecosystem notes (C);
- the internal usage and gap analysis (D);
- a ranked table of opportunities with classifications (E);
- a fold-in recommendation for #1229 (F);
- the stateless value proposition and feasibility verdict, with the trigger re-checked (G);
- draft issue titles for each **adopt next** item.

## Constraints
- **Hard:** research only. Do not edit `crates/` or the #1229 / #1228 branches. All work stays in the `research/ass-114` worktree.
- **Hard:** integrity principles 1–3 and 8 hold. Any capability that adds a write or render surface (Apps, sampling, elicitation) carries a security note.
- **Hard:** label pre-release and experimental material as such, and date-stamp all client-support claims.
- **Hypothesis (challengeable):** #1229 ships with no tool-contract change.
- **Hypothesis (challengeable):** stateless serving stays deferred until Claude Code supports `2026-07-28` at GA (the ass-107 trigger). G re-checks the trigger against the value proposition.
- **Hard:** directional only, with no prototype. Questions that need a prototype go under Unanswered Questions, so the human can decide on a follow-up prototype.
- **Hypothesis (challengeable):** Unimatrix is not an orchestrator. Capabilities like Tasks or sampling are only in scope where they serve knowledge delivery.

## Dependencies
- Inputs: ass-105 and ass-107 findings, and the #1229 scope.
- Unblocks: the #1229 scope finalization (F), and follow-on enhancement issues after #1229 merges.

## Tracking
GH #1238. Related: #1229, #1014, #971 (ass-105), #1019 (ass-107).
