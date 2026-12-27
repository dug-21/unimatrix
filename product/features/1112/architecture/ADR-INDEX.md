# ADR Index — bugfix-1112

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List the ADRs created for this fix:**
`context_lookup({"category": "decision", "topic": "bugfix-1112", "agent_id": "<your agent type>"})`

The corrected ADRs keep their original topics (`vnc-050`, `bugfix-1121`, `bugfix-1088`).

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 bugfix-1112 | 6322 | Lock on the data directory | Credential writers take an exclusive flock on `{data_dir}` itself, waiting at most 30 s; there is no lock file, and a leftover `tokens.lock` is never touched | active |
| ADR-001 vnc-050 | 6323 | Scoped token table | Writers use the lock of 6322 instead of `tokens.lock`; the purge output gap (#1163) is recorded | active (corrects 6220) |
| ADR-004 bugfix-1121 | 6320 | State permissions and editable project config | Corrections of `~/.unimatrix`, the data directory and its `vector/` are reported on stderr, and in the daemon log by the launcher; `health` keeps correcting and warns | active (corrects 6256) |
| ADR-001 bugfix-1088 | 6321 | Host token is opt-in, operator-only, capped at `read-write` | `rotate-host-token` uses the lock of 6322; nothing else changed | active (corrects 6058) |
