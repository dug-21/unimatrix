# V2 Plan — Dependency Upgrade Track

> Parent: [V2-DeliveryPlan](../V2-DeliveryPlan.md) §3 step 5. Decision DEP. **Status: DRAFT.**

**Why:** V2 needs current dependencies — MCP stateless revision (rmcp 3.x), security alerts, and a pre-release ONNX runtime are on the critical path. Vision P14.

**Placement:** behind required CI ([cicd](cicd.md)). rmcp lands **before** the V1 cut ([v1-maintenance](v1-maintenance.md)); everything else after the cut, so `release/v1` keeps the known-good set. Before W2 splits where possible, so splits land on the final surface.

## Known surface (`Cargo.toml`)

| Dependency | Current | Note |
|---|---|---|
| `rmcp` / `rmcp-macros` | `=1.7.0` | → 3.x (#1024, ass-107). **Before V1 cut.** Couples with G14 client attribution via `peer_info()` (R17) |
| `ort` / `ort-sys` | `=2.0.0-rc.9` | Pre-release pin; runtime from hash-pinned wheel (#1049). Affects R14 determinism |
| `sqlx` | 0.8 | Store layer; 413 store-crate SQL sites |
| `tokenizers` | 0.21 | Embedding pipeline |
| `hnsw_rs` | 0.3 + patched `anndists` | Local patch for edition 2024 — check upstream |
| `bincode` | 2 | Persisted-state serialization |
| `tokio-rustls` / `rustls-pemfile` | 0.26 / 2 | TLS; OAuth resource server depends on it |
| Node client (`packages/`) | — | npm deps for the V2 client line |

## Steps

1. Inventory — `cargo outdated` / `npm outdated` + open Dependabot alerts (20: 4 high, 8 moderate, 8 low).
2. Classify — patch/minor (batch) vs major/breaking (one per delivery).
3. Order — security first (rmcp); then ML stack (`ort`, `tokenizers`) with T3b calibration before/after; then `sqlx`.
4. Gate each — CI green + T3a eval unchanged beyond noise.

**Open:** exact scope ("most if not all").
