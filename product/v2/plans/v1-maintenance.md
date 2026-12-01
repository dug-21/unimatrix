# V2 Plan — V1 Maintenance Line

> Parent: [V2-DeliveryPlan](../V2-DeliveryPlan.md) §1 Branching, §3 steps 3–5. Decisions D2, D22, D27, DEP. **Status: DRAFT.**

## Rule (proposed D22)

V1 is **maintenance only** until α exit: security fixes, data-loss bugs, release-pipeline fixes. Shipped as `v0.12.x` from `release/v1`. **No new V1 features.** Rationale: one maintainer, two release lines (R8).

Default: no V2 change is backported. A V1 fix lands on `main` first and is cherry-picked to `release/v1` only if it meets the rule.

## Order before the cut

1. CI tier T1 required on `main` ([cicd](cicd.md)).
2. **rmcp 1.7.0 → 3.x** (#1024) — pulled ahead of the cut (decided) so `release/v1` carries the fix for the 4 high alerts. Gated by infra-001 (the MCP wire boundary).
3. V1 security fixes: `context_cycle_review` missing `require_cap`; #1057; #1030. `agent_id:"human"` → Admin is **not** changed — see Accepted risk.
4. D27 (a): V1 export/import carries every audit column.
5. Ship rmcp + fixes together as one release **through the new pipeline** (nan-028) — nothing ships on the old pipeline (sole user; no urgency). Restart the live daemon on it.
6. Narrow V1 release workflow to V1-only tag pattern + channel-aware `latest`; cut `release/v1` + branch-point tag (fixes the V1 export format).

## After the cut

- `release/v1` runs T1 + T2; T4 on V1 tags only.
- Other dependency upgrades land on `main` only; `release/v1` keeps its pinned set.
- Retired at α exit.

## Accepted risk — `agent_id:"human"` → Admin

V1 grants Admin to any caller asserting `agent_id:"human"`. It **cannot be fully eliminated in V1**: there is no other method of performing administration, so removing it removes administration. It cannot be narrowed either: administration is used over both local (stdio) and HTTPS deployments, so restricting it by transport removes administration from one of them. No V1 change is made.

**Closes in V2:** Admin derives only from an authenticated human Owner (Tenant level) or Platform Owner on the separate admin plane — OAuth 2.1 behind the OIDC seam (Stage 3, G6). Until then the risk is accepted and stated, not fixed.
