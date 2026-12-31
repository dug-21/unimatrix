# bugfix-1228-retro-architect report

Mode: retrospective. Feature: bugfix-1228 (GH #1228, PR #1242, merged as 02e9d1c4).

## Stored
- #6496 pattern (topic tls): a rustls patch can change the listener's key-exchange group order. Since 0.23.48, ring prefers P-384, so Node and curl get a HelloRetryRequest and pay one more round trip. Remote hooks pay it on every event: a fresh socket each time under a 750 ms connect deadline, so the highest workable RTT falls from about 375 ms to about 250 ms.
- #6497 procedure (topic dependency-management): Dependabot alert triage. Covers the alerts API, alerts per manifest path, the cargo tree -i check, picking the version, research lockfiles, what "passes" means for deny, the lockfile guard, and the check after merge.

## Fix-phase entries assessed
- #6491 (design reviewer, corrected #6490): accurate, keep. The D-003 choice of 0.23.49 with `#[expect(deprecated)]` matches it.
- #6494 (ORT and ci-pr in a private mount namespace): accurate, keep.

## ADR status
- #4669 ADR-005 vnc-021 (rustls 0.23, tokio-rustls 0.26): still valid, flagged. It names no provider; the code now uses ring through `#[expect(deprecated)]`. The #1237 ADR must say which provider it chooses and correct #4669.
- #4668 ADR-004 vnc-021 (pre-TLS semaphore): valid. The HelloRetryRequest adds pre-auth CPU, and the semaphore and timeout still bound it.
- #5994 ADR-013 (deny warn-only): valid. D-004 follows it.
- #4755 ADR-005 vnc-026 (fail-open): valid. Hooks past the connect deadline fail open.
- No ADR covers hook-client connectMs.

## Lessons
None new. The gate-3c stall (SM returned while its validator's ci-pr was running) is covered by #6488. The merge-time T1 re-cite is covered by #6436. `just` missing from PATH is covered by #6494.

## Edges
None.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing, context_search "bugfix-1228", searches on rustls/TLS, Dependabot triage and the SM stall; lookup vnc-021, vnc-026 decisions. Consulted #6491, #4687, #6494, #6488, #6436, #4668, #4669, #5994, #4755, #5622.
- Stored: entry #6496 "A rustls patch can change the listener's key-exchange group order..." via /uni-store-pattern; entry #6497 "How to triage and clear Dependabot alerts on Rust dependencies" via /uni-store-procedure. No ADRs: a retrospective makes no new decision.
