## Security review: bugfix-1083-security-reviewer

**Risk level: low. No blocking findings.** Reviewed at af15b1e0.

The fix replaces a shared map with a per-session read of rmcp `peer_info()`. I checked rmcp 1.7.0 source: the `Peer` is built from the initialize params on stdio, UDS and stateful HTTP, and the value is set once. Nothing authorizes, ranks or rate-limits on `client_type`.

### Findings (all non-blocking)

**1. HTTP tool rows still carry no authenticated identity, and the README says they do** (low, pre-existing)
- Location: `README.md:788`, `crates/unimatrix-server/src/services/audit_context.rs:49`, `crates/unimatrix-server/src/mcp/tools.rs:954` and the other tool audit sites.
- The README says `credential_type` records `scoped_token` or `static_token` for token callers. Every MCP tool row writes `"none"`; only `http/router/slug_guard.rs:79` records the real type. After this PR those rows also carry a client-chosen name, so a reader who trusts the README could take the row as better evidence than it is.
- Recommendation: correct the README sentence, or file an issue to fill `credential_type` from `BearerPrincipal`.

**2. The name belongs to the session, not to the token making the call** (low)
- Location: `crates/unimatrix-server/src/server.rs:557`.
- I found no binding between an MCP session and the token that opened it. A second valid token for the same slug that presents another session's `Mcp-Session-Id` would be logged under that session's client name. It needs the session UUID, and the capability ceiling is still computed per request, so there is no privilege gain. Found by reading code, not reproduced.
- Recommendation: note it for the work that sources attribution from a verified credential (ADR #6198).

**3. Control characters in `clientInfo.name` are stored as sent** (low, pre-existing)
- Location: `crates/unimatrix-server/src/mcp/client_type.rs:15`.
- Only length is limited; `session_id` rejects control characters. SQL is parameterized, the JSON is encoder-escaped, and I found no server code that displays the value. HTTP names now reach the table for the first time, so a future viewer or raw terminal query could render escape sequences.
- Recommendation: strip control characters on read, or escape at any future display point.

**4. Two planning docs still describe `client_type_map`** (low)
- Location: `product/v2/plans/dependencies.md:13`, `product/WAVE2-ROADMAP.md:182`.

### OWASP checks
| Check | Result |
|---|---|
| Injection | Bound SQL parameters; metadata built with `serde_json` |
| Access control | Unchanged; ceiling and capability checks untouched |
| Input validation | 256-char cap kept, now applied on read; see finding 3 |
| Deserialization | No new parsing of untrusted data |
| Error handling | No new panic path in production code; one mutex removed |
| Dependencies | No manifest or lockfile change |
| Secrets | None in the diff; GitGuardian passed |

### Blast radius
- Worst case: audit rows with a wrong or blank client name. The log is append-only, so wrong rows cannot be corrected.
- `event_base()` now supplies identity for the search, store, correct, tag and scan-warning rows. A bug there would mislabel all of them. Session id and agent id come from the same fields as before.
- Operations themselves are unaffected: these audit writes are fire-and-forget.

### Regression risk
Low. Behaviour changes:
- Search, store, correct and scan-warning metadata goes from `{}` to `{"client_type": ...}` for named MCP clients. `context_tag` metadata keeps its locked shape.
- A second `initialize` no longer changes a session's name.
- An rmcp upgrade that stops filling `peer_info` would blank attribution; the new HTTP tests would catch it.

### Verification
- Ran the attribution tests locally (`client_type`, `audit_context`, `mcp_attribution` filters): 16 passed, 0 failed. I did not run the full suite.
- When I checked, T1 on af15b1e0 was still running (`rust-test`, `rust-clippy`, `build` pending). The runs cited in the PR are for 82295d99, the head commit's parent. Wait for T1 before merging.

## PR comments
- Posted 1 review comment on PR #1141
- Blocking findings: no

## Knowledge Stewardship
- Queried: `context_briefing`, `context_search` (lesson-learned)
- Unimatrix entries consulted: #6196, #6197, #6198, #5610, #6200
- Stored: nothing novel to store -- the peer_info lesson is already #6189 and the unauthenticated-name rule is in ADR #6198
