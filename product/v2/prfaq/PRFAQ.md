# The Development Farm — PRFAQ (with Unimatrix V2 implications)

> **Status: DRAFT 0.3.** Reframed again: working backwards from the **development farm** — ideas and research in, things the owner uses out, learning compounding throughout. Unimatrix is the farm's knowledge and learning layer; V2 is whatever Unimatrix must become for the farm to work. Requirements layered in: **secure** and **efficient**. Quotes illustrative. Open choices **[?]**.
>
> History: 0.1 framed external SaaS GA; 0.2 framed an organization of Programs; 0.3 frames the farm.

---

## Press Release

### An idea goes in. A working, proven thing comes out. Every pass makes the farm smarter.

*The development farm turns the owner's ideas, wild schemes and incoming research into tools they use, answers they wanted, and capabilities they need — with every step attributed, every claim backed by evidence, and every lesson available to the next idea.*

**[Date] [?]** — The farm is wired end to end. The owner drops in an idea, a news item or a research lead. The garage scans and triages it, the proving grounds prove or kill it with real artifacts, design and delivery turn the survivors into working software, and the results land back with the owner. Each Program — Unimatrix, Jurati, collective, the garage, Med Search, whatever comes next — does its part independently and hands off through shared, governed channels instead of the owner carrying context between them by hand.

**The problem.** The parts exist but are not connected. The garage finds a Unimatrix bug, and the owner carries it across. A lesson Jurati learns about gates stays in Jurati. Starting a new Program means a repo, a Unimatrix project, tokens, config and a collective adoption, all done by hand. Agents identify themselves by a name they type, so the farm can't enforce who may do what. Every Program re-pays the same token cost to rediscover context the farm already has. The owner is the integration layer — and the bottleneck.

**The solution.** Three layers, each owned once:
- **Direction and delivery (Jurati, owner):** intent, missions, delivery structure, attested agent identity.
- **Governance and membership (collective):** which Programs exist, their identities, the shared vocabulary and versioned rules they adopt.
- **Knowledge and learning (Unimatrix):** what every Program has decided, learned, proven and killed. Isolated per Program, shared by explicit grant, trustworthy by construction, and better ranked with every use.

The wiring is knowledge: a finding published in one Program becomes discoverable in the Programs granted to read it. Unimatrix answers questions; it never initiates. The flow is driven by Jurati and the owner.

**Secure.** Every call comes from an authenticated principal (owner, CI pipeline via OIDC, or a Jurati-attested agent). An agent's declared name only narrows what it can do. Every change is audited in the same transaction and hash-chained. No secrets live in any database. The farm is private by default. Public-facing Programs (Med Search) run in a separate deployment, never next to the farm's knowledge.

**Efficient.** One binary, minimal infrastructure, sized for one owner. Agents start with the knowledge the farm already has, delivered before they ask. That cuts the tokens and rework spent rediscovering it. Background learning is bounded and measured.

> "I used to be the wire between my own projects. Now the garage's verdict on a technique is in front of the delivery agents the next time it matters, and I find out what got built — not what got lost." — *Owner [illustrative]*

---

## FAQ — the owner

**1. Who is the customer?**
The owner, as the sole operator of a development farm. Nobody else is a constituency until demand is proven (consistent with Jurati's and the garage's posture).

**2. What does "wired" mean, concretely?** **[?] Q-1**
Candidate definition: one idea traverses intake → garage triage → proving grounds → design → delivery → used, with each handoff visible as attributed knowledge, without the owner copying context between repos. Measured on a real idea, not a demo.

**3. What is Unimatrix's job in the wiring, and what isn't?**
Unimatrix's job: per-Program memory; shared spaces with explicit grants and provenance; federated search across a Program's own store and its granted spaces; capability map (goal → capability → evidence); identity-enforced writes; trusted audit; one-call project creation.
Not Unimatrix's job: routing work, notifications, queues, task state, scheduling. Those belong to Jurati/collective.

**4. How does a new idea become a new Program?**
Owner or Jurati triggers it. Collective registers identity and the adopted baseline. Unimatrix creates the project bound to that identity and grants default shared-space reads. The repo is created from a template. Unimatrix supplies one step of this, not the whole flow. **[?] Q-2: who owns the flow.**

**5. How is it secure, specifically?**
- Identity: OAuth for the owner, OIDC for CI, Jurati attestation for agents. No self-asserted capability.
- Isolation: one store per Program. Cross-Program reads only via grant. Public tenants in a separate deployment.
- Integrity: same-transaction audit, hash chains, verifiable heads.
- Exposure: private network access by default. **[?] Q-3: private network vs public HTTPS + OAuth.**
- Secrets: never in any database or repo.

**6. How is it efficient?**
- Compute: one instance and one binary, with background ML bounded (KC1).
- Tokens: the right knowledge delivered up front, fewer rediscovery loops, measured.
- Owner time: no manual setup per Program, no hand-carried context.

---

## Internal FAQ — evaluating how to get there

**1. Is "build the platform, then wire" the right order?**
Not by working backwards. The current V2 plan builds a GA-shaped multi-tenant SaaS (cells, router, fair-share, tenant plane, pricing seams) before anything is wired. Stages 1–3 are unsized, plus ≈28 refactor sessions. That's a large investment made before the farm runs end to end once, so it's made without evidence of which wiring actually matters.

**2. What are the alternatives?**

| Option | What | Secure | Efficient | Risk |
|---|---|---|---|---|
| **A — V2 as planned** | Hosted multi-tenant SaaS, GA-shaped, scale-out cells | Strong design, but a large public attack surface and in-process multi-tenancy | Heavy: cells, router, sagas for one owner | Long time to any wiring value; builds for a customer that's deprioritized |
| **B — Farm instance** | One private, single-owner instance, many Program stores. Shared spaces, identity, trusted audit, project-create API, capability map. Med Search as a separate deployment of the same binary. Tenancy/cells kept as seams only | Smaller surface; isolation between farm and public by deployment | One box, fewer moving parts | Re-plan cost; GA becomes a later re-entry |
| **C — Wire first** | Run one real idea end to end on today's V1 personal cloud plus minimal additions (cross-project read, project-create script). Let measured friction set V2 scope | V1 identity gap remains (accepted, private) | Cheapest path to evidence | Some throwaway glue; V1 audit is untrusted |

**Recommendation:** C, then B. Stage 0 debt continues in parallel either way. Wire one idea through the farm first. That is the firewall principle applied to the plan: no artifact, no claim. Then build B with the friction the wiring revealed. Keep A's seams (two-level authority, qualified ids, router↔cell boundary) only where they are cheap. **[?] Q-4.**

**3. What from the current V2 plan survives under B?**
Survives: trusted audit (G18), vectors in SQLite with inference-free rebuild, the tick cost fix (KC1), the generic inference seam, OAuth/OIDC, attested identity (T2), PCD per project, deterministic/curated/adaptive modes, shared spaces (pulled forward), migration with receipts, export.
Becomes a seam: tenant plane beyond Platform/Owner, cells and router, fair-share across tenants, quotas and pricing, self-serve signup, blast-radius caps, region.

**3a. Shared knowledge — what has to be decided early?**
Two motivations: enterprise cross-team knowledge (platform/shared-services → app teams), and the farm itself. Two shapes:
- *In-engine:* shared stores in one Unimatrix, grants, federated search (current Stage 6).
- *Federated:* every store is just another project/instance; agents hold read claims; a query router fans out and merges.

The expensive-to-retrofit part is the same for both, and it is narrow: qualified ids `(store_id, entry_id)` on the wire, grant-checked reads, cross-store provenance, and "learning never crosses a store". Get those into Stage 1–2 and in-engine vs. router becomes a deployment choice, decided when a use case exists. The plan already reserves the qualified-id wire format in Stage 2. **[?] Q-7: confirm that's the only early commitment.**

**4. Does B weaken the platform/OSS story?**
No. The extension surface (PCD, identity seam, MCP + SDK) is unchanged. Multi-tenant hosting is a deployment shape that can come later on the same seams.

**5. What's the riskiest assumption?**
That cross-Program knowledge measurably helps: a garage verdict changes a delivery decision, a Jurati lesson prevents a repeat elsewhere. It's untested because nothing is wired yet. Option C tests it cheapest.

**6. What would make us stop or change course?**
The wire-first run shows cross-Program knowledge is rarely used, or that the friction is orchestration rather than memory. In that case Unimatrix V2 shrinks to integrity, identity and efficiency, and the investment goes to Jurati/collective. KC1–KC4 still apply.

**7. Success metrics** **[?] Q-5**
- Idea → first proven artifact, elapsed time and owner minutes.
- Hand-carried context events per idea (target → 0).
- Cross-Program knowledge hits that are acted on.
- Tokens per delivered outcome (trend down).
- Committed-without-audit writes = 0, and unauthenticated or self-asserted writes = 0.

---

## Open choices

- **Q-1 — Definition of "wired."** One idea end to end? Which idea?
- **Q-2 — Flow ownership.** Jurati, collective tooling, or a script to start?
- **Q-3 — Exposure.** Private network (e.g. WireGuard/Tailscale) vs public HTTPS + OAuth. This affects how claude.ai connectors and GitHub Actions reach it.
- **Q-4 — Path.** A, B, C, or C→B.
- **Q-5 — Metrics.** Pick 3.
- **Q-6 — Med Search.** Separate deployment (recommended for security), or a tenant on the farm instance?
