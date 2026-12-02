# nan-025 — Stall Backstop Firings

| # | Timestamp (UTC) | Phase | Child | Step | Note |
|---|-----------------|-------|-------|------|------|
| 1 | 2026-12-01T17:46:35Z | Stage 3b | C6 (infra-001 smoke) | Stage 3b, C6 local smoke | SM stopped "waiting on C6 local smoke run" with no live children; resumed |
| 2 | 2026-12-01T17:56:52Z | Stage 3b | triage agent (C6 cold-run triage) | Stage 3b, C6 triage runs r2–r4 + cargo baseline | SM stopped "still waiting on triage agent" with no live children; resumed |
| 3 | 2026-12-01T18:18:22Z | Stage 3b | C5 (rust-test/quarantine) | Stage 3b, C5 final just rust-test | SM stopped "waiting on C5 notification" with no live children; resumed |
| 4 | 2026-12-01T21:09:14Z | Stage 3c | canary agent (batch 2) | Stage 3c, canary batches | SM stopped claiming canary agent is a live child; harness reported no live children; resumed |
| 5 | 2026-12-02T00:26:16Z | Stage 3c | C6 (rework after canaries) | Stage 3c, C6 local runs | SM stopped "still waiting on C6" with no live children; resumed |
