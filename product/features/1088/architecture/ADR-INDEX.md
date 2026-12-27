# ADR Index — bugfix-1088

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List the ADRs created for this fix:**
`context_lookup({"category": "decision", "topic": "bugfix-1088", "agent_id": "<your agent type>"})`

The corrected ADRs keep their original topics (`vnc-050`, `vnc-038`).

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 bugfix-1088 | 6321 | Host token is opt-in, operator-only, capped at `read-write` | Refused by default; no Admin when enabled; never emitted; `rotate-host-token` takes effect without a restart; upgrade order is back up, upgrade, rotate, re-issue | active (corrects 6058, 6052) |
| ADR-005 vnc-050 | 6056 | client-bundle always issues a slug-bound token | Default action mints an `admin`-mode token for the slug; `--headless` stays `read`/`read-write` | active (supersedes 5815) |
| ADR-001 vnc-050 | 6323 | Scoped token table | Adds mode `admin`, server-owned files, read-error retry, rollback behaviour; bugfix-1089: tokens end at `project delete --purge`, across every table under the base; bugfix-1121: new purge order, per-table printing; bugfix-1112: writers lock the data directory (6322), not `tokens.lock` | active (corrects 6220, 6165, 6054, 5814) |
| ADR-003 vnc-050 | 6057 | Token mode is a capability ceiling | Only `admin` mode admits Admin, on its own slug; host token capped at `read-write` | active (corrects 5819, 6055) |
| ADR-008 vnc-038 | 6053 | Client credentials delivered only via the bundle | Bundle carries a scoped token, never the host token | active (corrects 5088) |
