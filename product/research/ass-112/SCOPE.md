# ASS-112 — OpenCode 2.6.x capability re-baseline: parity-or-better with Claude Code

Issue: #1093. Input to #998 (OpenCode v2 hook harness) and C18 (#5834).
Status: **DRAFT** — open for contributions from parallel work in other projects (see Contributed inputs).

## Question
On OpenCode 2.6.7 (current), what can Unimatrix actually do — observe, inject, attest — and what would it take to make OpenCode a harness at parity with, or better than, Claude Code?

## Why it matters
North-star direction (human, 2026-12-23): OpenCode becomes a first-class harness, as good as or better than the Claude Code integration. Today it is retrieval-only (C18 🟡); the vnc-049 plugin targets v1, never injects (PreCompact handler ignores its mutable `output`; `emit` is fire-and-forget), and the last evaluation (ass-111 S6) ran on 2.4.1 — two minors and many tags behind. Without a validated 2.6.x baseline, #998 would rebuild against a moving target a second time (ass-111 R7). Advances `personal-cloud` (C14/C18 multi-LLM parity) and `proactive-delivery` (PD1/PD2/PD4 on every supported harness); feeds `trusted-identity` (per-call attested agent type).

## Constraints (fixed)
- Harness-neutral contract: Claude Code must not regress; no goal `done_when` depends on OpenCode alone (ass-111 S6). OpenCode-only depth is additive and degrades cleanly elsewhere.
- Hooks run on the Node client only — never the Rust binary.
- Attestation payload format is Unimatrix-owned; a harness break changes the adapter, never the server contract.
- v2 only. v1 is not supported.
- Fail-open: a plugin fault never breaks the OpenCode session.

## Build on
- `product/research/ass-106/ass-106-findings.md` — v1 extension-surface map and per-event parity table.
- `product/research/ass-111/ass-111-s6-findings.md` — 2.4.1 PoC: P1–P7 attestation, capability matrix, stability evidence, dogfood plugin drift (tool naming, `id`/`result`, no `fork.parentID`), Code Mode.
- `packages/unimatrix/opencode-plugin/` — vnc-049 plugin (v1, observation-only).
- vnc-049 ADR-004 (#5741), ADR-009 (#5746); nan-024 ADR-006 (#5947); C18 (#5834); PD2 (Claude SubagentStart/UserPromptSubmit injection), PD4 (#5534, PreCompact restore).

## Questions
Each answer must be **validated on a real 2.6.7 binary** (V) unless marked otherwise; source-read (S) and docs-only (D) findings are labelled as such.

1. **Delta 2.4.1 → 2.6.7.** Diff the plugin/hook types and session APIs. What broke, what was added, what left experimental? Does the S6 dogfood drift still hold?
2. **Injection — can the model actually see it?** Run each end to end:
   - PreCompact: `experimental.session.compacting` `output.context[]` / `prompt` — is a Unimatrix restore payload present in the post-compaction context? Is the API still experimental?
   - UserPromptSubmit: `chat.message` mutable `parts` — injected retrieval reaches the model.
   - Subagent: `session.hook("context")` (or any newer surface) — inject into a subagent's requests at or before its first turn. Is upstream FR #20387 (pre-spawn hook) resolved?
   - SessionStart equivalent: inject at session start.
   - Latency: what does a synchronous round-trip (plugin → Node client → server → response) cost per hook, and is it within an acceptable budget?
3. **Observation.** Map all 7 canonical events onto 2.6.7. Do first-class hooks now exist for Stop and SessionStart (today bus-derived and degraded; `session.idle` over-count)? Transcript access for PreCompact without a `transcript_path` file.
4. **Identity.** Re-validate P1–P7 (per-call `execute.before.agent`, mutable `input`, Code Mode coverage). Can a plugin now set `_meta` or headers on outbound MCP calls (a channel distinct from LLM-written args)? Has credential confinement from the LLM shell changed?
5. **Better-than-Claude opportunities.** Enumerate what OpenCode enables that Claude Code cannot (per-request context mutation, per-agent tool filtering, agent-definition hashing, local models). Rank by delivery value to Unimatrix's goals; mark each additive vs. requiring a contract change.
6. **Stability and pinning.** v2 release cadence and breakage since 2.4.1; v2 adoption vs v1. Recommend a pinned minor range and the CI fire-test shape (#1000) that catches the next break.
7. **Parity verdict.** For each Claude Code capability (PD1, PD2, PD4, C14 observation, T2 identity): OpenCode 2.6.7 reaches parity / exceeds / cannot, with evidence.

## Contributed inputs
Parallel work in other projects may already answer parts of the questions above. Record each contribution here before the spike runs: source project, the question(s) it answers, OpenCode version tested, and evidence class (V/S/D). The researcher re-validates anything below V on 2.6.7 rather than accepting it as-is.

| Source | Question(s) | OpenCode version | Evidence | Notes |
|---|---|---|---|---|
| _(none yet)_ | | | | |

## Output
`ass-112-findings.md`:
- a parity matrix — Claude Code (current) vs OpenCode 2.6.7, per capability, with evidence class per cell;
- an injection verdict per hook (works / works-experimental / unreachable) with the run that proves it;
- a ranked list of better-than-Claude opportunities;
- a recommended pinned version range and CI fire-test design;
- a rewritten #998 scope (in/out, acceptance criteria) and proposed C18 `done_when` corrections, ready for a design session.

## Out of scope
Building or fixing the plugin (that is #998 delivery). Server-side identity enforcement (PL-4 fail-closed, `trusted-identity` design). Model routing. OpenCode v1.
