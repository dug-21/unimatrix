# Unimatrix V2 — PRFAQ

> **Status: DRAFT 0.1** — first pass for iteration. Launch framed at **GA** (external self-serve). Quotes are illustrative, not real customers. Open choices are marked **[?]** and collected at the end.

---

## Press Release

### Unimatrix launches hosted memory that AI agents can trust — and that gets better every time they work

*Sign in, run one command, and every agent on your project — in your editor, your CI pipeline, and your chat apps — shares one attributed, tamper-evident memory that learns what matters from how your team actually works.*

**[City] — [GA date] [?]** — Unimatrix today announced general availability of Unimatrix, a hosted knowledge engine for AI agents. Teams building with coding agents, autonomous pipelines and chat assistants can now give all of them a shared, durable memory of decisions, patterns and lessons — with every entry attributed to who wrote it, chained so it cannot be silently altered, and correctable with full history. Unimatrix learns from real usage which knowledge helps, and when an agent says where it is in its work, Unimatrix delivers the relevant knowledge before the agent asks.

**The problem.** AI agents forget everything between sessions. Teams compensate with hand-maintained files — `CLAUDE.md`, rules files, wikis — that go stale, contradict each other, and say nothing about who decided what or whether it still holds. Each agent re-learns the same lessons, relitigates settled decisions, and confidently repeats past mistakes. The knowledge an agent produces in CI never reaches the agent in the editor. And when an agent acts on bad knowledge, nobody can tell where it came from. Self-hosted memory tools ask teams to run and secure infrastructure; hosted ones ask them to trust a black box.

**The solution.** Unimatrix makes knowledge curation part of the work itself. Agents search, store and correct knowledge as they go: an architect agent records a decision, a reviewer agent captures a lesson from a failed gate, a CI job stores a finding. Every write is tied to an authenticated person, pipeline or service — not a name the agent typed. Knowledge is typed and linked (this supersedes that, this contradicts that), so agents see why something is true, not just that it was retrieved. Usage signals tune ranking per project, automatically. And because each project is its own isolated store, a project's knowledge and learning never leak into anyone else's.

**How it works.** A developer runs `npx unimatrix init`, signs in with GitHub, and their project is attached — no server to run, no secrets in the repo. Claude Code, other MCP-capable agents, GitHub Actions (via OIDC, no stored tokens) and claude.ai connectors all reach the same project. Owners invite Writers, Readers and Auditors. Domain solutions — a delivery harness, a research pipeline, a medical-literature service — configure the engine through a versioned project contract instead of forking it. Any team can export its project, audit chain included, and leave.

> "Our agents used to argue with decisions we made three months ago. Now they cite them — with who made the call and when it was last corrected. The knowledge our CI agents capture shows up in the editor the next morning." — *[Illustrative: engineering lead, team of 6 using Claude Code + GitHub Actions]*

> "We serve medical-research answers to the public. We need to show exactly which source supports an answer, pull a retracted paper everywhere at once, and guarantee the public can't skew what we return. Unimatrix gives us that out of the box." — *[Illustrative: Med Search, β tenant]*

> "Agents are only as good as what they remember. We built Unimatrix so that memory is something you can trust, audit and own — and so it improves every time you use it." — *[Spokesperson]*

**Availability.** Unimatrix is available today at [URL] [?]. [Pricing / free tier [?]]. Get started: `npx unimatrix init`.

---

## External FAQ (customers)

**1. Who is this for?**
Developers and small teams running AI coding agents (Claude Code and other MCP clients) who want those agents to stop forgetting; teams whose CI pipelines and chat assistants should share that memory; and builders of domain solutions who want a trusted knowledge layer instead of building one. **[?] primary customer — see Q-A.**

**2. How is this different from a `CLAUDE.md` or rules file?**
Those are static instructions you maintain by hand. Unimatrix holds the *living* layer — decisions, lessons, patterns — that agents write and correct themselves as they work, with attribution, history, typed links and usage-based ranking. Keep your static instructions where they are; Unimatrix doesn't host them.

**3. How is this different from vector-DB or agent-memory products?**
Three things. (a) **Trust:** every entry and every change is attributed to an authenticated principal and hash-chained; you can verify your own chain head without trusting us. (b) **Workflow awareness:** declare your cycle, phase and goal, and Unimatrix delivers knowledge proactively; don't, and you get the full engine anyway. (c) **Curation as a first-class act:** correct, supersede, deprecate and quarantine are core operations with provenance, not deletes.

**4. Does it work if I don't use a structured workflow?**
Yes. Workflow context is additive. Without it, search, store, correct and the integrity guarantees work identically — tested for parity.

**5. Which clients are supported?**
Any MCP client over HTTPS (Claude Code, OpenCode, others); GitHub Actions via OIDC exchange; claude.ai custom connectors; the Node SDK. Read-only public access for published projects. **[?] confirm K5 public read is GA scope.**

**6. Is my data isolated from other customers?**
Each project is a physically separate store — its own database, vector index, chains, audit log and learned state. No query spans two stores. Isolation is tested in both directions on every change, including while a project moves between servers.

**7. Does Unimatrix train on my data?**
Learning stays inside your project. Nothing learned from one project influences another, and per project you can choose **adaptive**, **curated** (learning off, human-ranked) or **deterministic** (same query, same answer) mode. **[?] confirm no operator-level model training stance.**

**8. Can my agents be impersonated?**
Every call carries an authenticated identity — a user via OAuth, a pipeline via OIDC, or a scoped service token. The `agent_id` an agent declares can only *narrow* what it may do, never widen it. Attested agent identity (signed per-tool-call) is available for Claude Code and OpenCode. **[?] T2 at GA?**

**9. What does "tamper-evident" mean in practice?**
Every change to your knowledge is written to an audit log in the same transaction — if the audit write fails, the change doesn't happen. The log is a hash chain anchored outside your store. You can fetch your chain heads and verify them yourself, and they ride along in exports.

**10. Can I leave?**
Yes. Export includes every entry, edge and audit column plus chain heads. Purge removes the whole project and is itself audited.

**11. What about availability and data loss?**
[RPO ≤ 60 s; HA posture per D3; region [?]]. Background jobs are fair-shared so another tenant's load cannot degrade yours beyond a published bound.

**12. How much does it cost?** **[?]**

**13. I use Unimatrix V1 self-hosted. What happens?**
Migrate with the importer; you get a receipt with your V1 audit digest, your new genesis chain head, and any declared history gaps. Local single-project mode remains available for development and exit, unsupported.

**14. Can I share knowledge across projects?**
Within your organization, yes — through shared spaces with explicit, accepted grants and published provenance. Across organizations, not yet.

---

## Internal FAQ (stakeholders)

**1. Why hosted, and why now?**
V1 proved the engine (agentic delivery, autonomous research). Its adoption ceiling is the operator burden: run a container, issue bearer tokens, register slugs, restart. The customers with the strongest pull (CI agents, chat apps, a second-tenant domain like Med Search) can't or won't self-host. Hosting is also where trusted identity becomes real: V1's self-asserted `agent_id` cannot be fixed without a server-side identity authority.

**2. What is the riskiest assumption?**
That teams will put agent memory in a third-party service. Integrity guarantees, tenant-verifiable chain heads, isolation by construction and full export are the answer — they must be visible in the product, not only in the architecture. **[?] Is there evidence beyond the founder's own use? See Q-B.**

**3. What must be true before GA?**
KC1 cost (100 mixed projects on one 16-core cell); KC2 bidirectional isolation across two cells including a project move; trusted audit (census test: every mutating path → exactly one in-transaction row); fair-share and cold-start bounds measured; α (own projects, V1 retired) and β (Med Search) exited; HA, erasure/retention, region, pricing and a security review settled.

**4. Why not rewrite?**
Refactor-then-evolve (D20): same binary, same codebase on `main`. The engine is the asset; the V2 work is tenancy, identity, audit and scale-out around it.

**5. What does it cost to run, and what does it cost to build?**
Standard cell 8 vCPU / 32 GB after Stage 1; Hetzner recommended (D28). Build effort for Stages 1–3 and the hosted AS are **unsized** — KC4 re-confirms GO after sizing. One maintainer across two release lines is risk R8.

**6. Why would someone choose this over a generic memory API?**
Generic memory stores what you give it. Unimatrix's differentiation is the combination of (a) provenance-grade integrity, (b) a typed graph of why knowledge relates, (c) per-project self-learning ranking, and (d) workflow-conditioned proactive delivery. If customers only value (b)–(c), we're competing on retrieval quality alone. **[?] Q-C.**

**7. What are we explicitly not doing?**
Orchestration, task state, locks, queues, notifications, webhooks, hosting harness definitions, supported self-hosting, cross-tenant sharing, Kubernetes. Unimatrix answers; it never initiates.

**8. What's the platform story, concretely?**
Three presented seams: **L1** the project contract (PCD: categories, relation vocabulary, domain packs); **L2** identity and attestation; **L3** MCP + Node SDK. Med Search is the proof: a different domain, deterministic mode, public read, retraction — no engine fork.

**9. What would make us stop?**
KC1–KC4 (cost, isolation, backup, effort). An isolation defect is a cross-customer incident (R5) — the KC2 gate exists because that risk ends the product.

**10. How will we know it's working?**
**[?] Q-D** — candidate metrics: time from `init` to first useful retrieval; % of sessions where proactively delivered knowledge is used; correction/supersede rate; retrieval-quality delta in adaptive projects over 30 days; weekly active projects; export-and-leave rate.

---

## Open choices to iterate

- **Q-A — Primary customer.** Solo developer / small team with coding agents? Domain-solution builders (Med Search-type)? Both are in the docs; a PRFAQ should lead with one.
- **Q-B — Launch moment.** GA (external self-serve) as drafted, or β (Med Search) as a narrower, more provable story?
- **Q-C — Lead differentiator.** Trust/integrity, self-learning relevance, or proactive workflow-aware delivery? The vision says workflow-awareness; the V2 work is mostly trust and tenancy.
- **Q-D — Success metrics.** None are defined in the V2 docs.
- **Q-E — Name and pricing.** "Unimatrix" vs a hosted product name; free tier shape.
- **Q-F — GA scope edges.** K5 public read, T2 attested identity, shared spaces, Auditor viewer UI — in or out of the launch story.
