# ADR Index — bugfix-1121

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List the ADRs created for this fix:**
`context_lookup({"category": "decision", "topic": "bugfix-1121", "agent_id": "<your agent type>"})`

The corrected ADRs keep their original topics (`vnc-050`, `vnc-038`).

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 bugfix-1121 | 6219 | Slug-directory lock | A server holds a shared flock on each slug directory it serves until process exit; purge takes it exclusively through the destroy and refuses on any lock error | active (corrects 6217) |
| ADR-002 bugfix-1121 | 6218 | Boot with a missing store | Skip the slug with an ERROR if at least one project loads; fail the boot if none does; never create the store | active |
| ADR-003 bugfix-1121 | 6257 | Model cache permissions | Downloads set explicit modes (dirs 0755, files 0644, hf-hub repo dir 0700); root hands files to the owner of the nearest existing directory; only regular files inside the hf-hub repo dir are installed; a writable model cache is WARNed at load with the remedy, not refused | active (corrects 6226, 6223) |
| ADR-004 bugfix-1121 | 6320 | State permissions and editable project config | Binary ORs 022 into its umask at startup; `~/.unimatrix`, `{slug}/` and `vector/` and the store files in them never have group or other write; existing ones are corrected at boot and by register, never through a symlink; register as root hands the store to the server's user; the primary user can always hand-edit a project's `config.toml`, so both `config.toml` files are 0644; bugfix-1112: every correction is reported, on stderr where there is no log yet | active (corrects 6256, 6246, 6243, 6238, 6237) |
| ADR-001 vnc-050 | 6323 | Scoped token table | Purge order: checks and guard, lock, read tables, remove stanza, revoke, destroy; revoked tokens are printed per table, also on failure; bugfix-1112: writers lock the data directory (6322), not `tokens.lock` | active (corrects 6220, 6165) |
| ADR-007 vnc-038 | 6245 | `[[projects]]` writes and removal | `project delete` removes the stanza; writer sets mode 0644 and follows the tokens.json owner rule; register and purge refuse 16-hex names and non-slug directories | active (corrects 6224, 6222, 6166) |
