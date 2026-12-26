# Decision Register — bugfix-1081

Issue: #1081 — mcp-bridge hangs silently on 401/403/connect failure instead of failing the MCP handshake.
Orientation: no `goal:*` label → Vision + Architectural Principles only (Principle 3: transport auth precondition; Principle 6: client is an adapter).
Watch: H1 (auth-path error surfacing), H2 (issue "Also:" hook-client 403 latching — separate component).

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Where does bugfix work happen? | Dedicated git worktree; no code edits in main checkout | human | — | human directive |
| D-002 | diagnosis | Approve diagnosis + architect's revised fix (request-id replies, 401/403-first fixed text, 15 s initialize deadline, one stderr line per class, exit 1 on failed initialize) | Approved | human | — | root cause evidenced; architect + reviewer concur |
| D-003 | diagnosis | H1: auth-failure surfacing | No server text/token/URL/slug/session id; stderr uses err.code only; 403 text `auth 403: token not permitted for slug or request refused`; failed initialize exits 1 | human | — | disclosure-safe; body unread |
| D-004 | diagnosis | H2a: include rmcp 404 no-Content-Type fix (#830 re-init) | Include | human | — | falls out of dispatch ordering at no extra cost |
| D-005 | diagnosis | H2b: hook-client 403 latching ("Also:") | Out of scope; file separate issue with #5826 amendment | human | ADR #5826 | different root cause/code; naive latch drops events after URL fix |
| D-006 | diagnosis | Size cap (ADR #5372) | Raise to 115,500 stripped / 203,700 raw | human | ADR #5372 | complete fix 217/263 B over; leaves ~270/380 B headroom |
| D-007 | pr-review | HTTP 422 stderr line in healthy sessions (Claude Code server/discover probe) | Accept as documented; suppression filed as a follow-up issue | human | — | size headroom 75/127 B |
| D-008 | pr-review | H4: a 404 or success response that stalls after headers can take 120 s and be re-sent once | Accept gap | human | — | reported no-reply bug is fixed |
| D-009 | pr-review | Post-checkpoint changes (no echo of content type on bad 200; stderr line for bad 200 and malformed JSON; 202 = accepted; error body read only on 404; ADR #6172) | Accept as within D-002/D-003 | human | ADR #6172 | refinements of the approved contract |
| D-010 | pr-review | Merge PR #1124 | Merge without a macOS re-run | human | — | T1 PASS run 51855110222; macOS non-blocking |
