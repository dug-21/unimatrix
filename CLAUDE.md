# Unimatrix — Non-Negotiable Rules

1. **Feature work uses swarms** — spawn a dedicated `uni-scrum-master` subagent to lead the session; it reads the protocol for the session type and executes it as the Design/Delivery/Bugfix Leader. You do NOT assume the SM role. The primary runs as `/uni-zero-design`, `/uni-zero-delivery`, or `/uni-zero-bugfix`. Delivery always starts in a fresh session. The primary kicks off the SM, **triages its escalations under the authority matrix** in `.claude/protocols/uni/uni-primary-authority.md` (routine questions are decided and recorded in `DECISIONS.md`; H-items always go to the human), resumes the SM via `SendMessage` (never re-spawn — resume preserves its context), and reports. The SM spawns all specialist agents and never generates content itself.
   | Intent | Session Type | Protocol |
   |--------|-------------|----------|
   | Design, scope, spec | design | `.claude/protocols/uni/uni-design-protocol.md` |
   | Implement, build, code | delivery | `.claude/protocols/uni/uni-delivery-protocol.md` |
   | Bug fix | bugfix | `.claude/protocols/uni/uni-bugfix-protocol.md` |
   | Execute research spike(s) | research | `.claude/protocols/uni/uni-research-protocol.md` |

   **Session type selection rule**: If `product/features/{feature-id}/IMPLEMENTATION-BRIEF.md` does not exist, use **design** regardless of stated intent — delivery cannot proceed without it.

   **Research session rule**: Phase 1 (scope completion) happens interactively with the human (uni-zero session), not in a research session. A research session begins only when SCOPE.md is complete. Single spike → invoke `uni-spike-researcher` directly. Multiple dependent spikes → invoke `uni-research-sm`.

   The spawned SM reads its agent definition (`.claude/agents/uni/uni-scrum-master.md`) for role boundaries, the escalation handshake, and behavioral rules. The protocol defines what to do and when; the SM definition defines how the SM behaves.

   For PR review: `/uni-review-pr`. For retrospective: `/uni-retro`.
2. **Anti-stub**: Never leave TODO, `unimplemented!()`, `todo!()`, or placeholder functions. Ask if blocked.
3. **Never save files to root.** Use project directory structure.
4. **Never use claude's 'question' methods to get human feedback.** Just ask conversationally.
5. **Use the fewest words necessary to convey your message**

---

## Project Layout

```
/crates/unimatrix-{store,vector,embed,core,server}/  - Rust workspace
/product/features/{phase}-{NNN}/                      - Feature docs per feature
/product/research/{ASS}-{NNN}/                        - Research spikes
/.claude/agents/uni/                                  - Agent definitions (active)
/.claude/protocols/uni/                               - Workflow protocols (design, delivery, bugfix)
/.claude/skills/                                      - Skills (/uni-review-pr, /uni-retro, /uni-git, etc.)
/.claude/rules/                                       - Contextual rules
```

Features use `{phase}-{NNN}` naming. Track via **GitHub Issues**; commits reference `(#NNN)`.

| Phase | Prefix | Focus |
|-------|--------|-------|
| Assimilate | `ass` | Research spikes |
| Nexus | `nxs` | Storage, vectors, embedding, schema |
| Collective | `col` | Orchestration & flow |
| Vinculum | `vnc` | MCP server & Connectivity |
| Alcove | `alc` | Agent management |
| Cortical | `crt` | Learning & drift |
| Matrix | `mtx` | UI & dashboards |
| Designation | `dsn` | Project identity |
| Nanoprobes | `nan` | Build, deploy, CI |

---

## Behavioral Rules

- Be concise. Skip preamble, summaries, repetition. Don't narrate tool calls.
- **No editorializing.** State findings and recommendations directly. Cut praise and evaluative framing ("strong", "excellent", "the best X I've seen", "well-reasoned"). Give rationale only where it changes the decision — one clause, not a paragraph. Don't restate the question or recap what you just did.
- Do what was asked; nothing more, nothing less.
- NEVER create files unless necessary. Prefer editing existing files.
- NEVER proactively create documentation unless explicitly requested.
- NEVER store keys/secrets in code. Always in .env
- **Test infrastructure is cumulative** — extend existing fixtures and helpers, never create isolated scaffolding.
- **CI runs only through `just`** — `just ci-pr` locally; T1 runs the same recipes. Gate 3c cites the T1 run via `just t1-evidence`.
- **Search tools, not Bash**: Use `Grep` for content search and `Glob` for file discovery — never `grep`, `rg`, `find`, or `ls` via Bash. Reserve Bash for commands with no dedicated tool (cargo, git, etc.).

---

## Unimatrix

Knowledge engine (MCP server). **Use it.**

- `/uni-store-adr` — after each architectural decision (Unimatrix-only, no ADR files)
- `/uni-record-outcome` — at the end of every session
- `/uni-store-procedure` — when a reusable technique evolves
- `/uni-store-lesson` — after failures and gate rejections

**Single item lookup** — use `context_get` to retrieve full details of any Unimatrix entry by ID. The `id` field is an **integer** — never quote it:

format options:
    {null}              // Summarized content in text
    {markdown}          // Full text in markdown
    {json}              // Full text in json format

Example:
```
mcp__unimatrix__context_get({
  "id": 3267, "feature": "{feature id}, "format": "markdown"
})
```

**MCP Parameter Format Rules** — applies to ALL Unimatrix tool calls:

| Parameter | Correct | Wrong |
|-----------|---------|-------|
| `id`, `original_id` | `3267` (integer) | `"3267"` (string) |
| `tags` | `["adr", "col-031"]` (JSON array) | `"adr, col-031"` or `"[\"adr\"]"` |
| `agent_id` | `"uni-rust-dev"` (bare agent type) | `"col-031-rust-dev"` / `"{feature-id}-delivery-leader"` (feature-suffixed) or omitted |
| String content | `"content here"` | `"content \"quoted\" here"` — avoid escaped quotes inside strings |

**`agent_id` is always the bare agent type name** — your persona (`uni-scrum-master`, `uni-rust-dev`, `uni-architect`, …), never feature-suffixed and never omitted. It identifies *who is acting*, not *which work*. Feature identity rides a different field: `topic` on `context_cycle`, `feature_cycle`/`tags` on knowledge writes. Omitting `agent_id` resolves the caller to `anonymous`, which may lack Write capability; one persona record per agent type is correct — never one per feature.

Do not store workflow choreography in Unimatrix. Protocols live in `.claude/protocols/uni/`.
