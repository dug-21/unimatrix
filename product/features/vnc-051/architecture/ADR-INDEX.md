# ADR Index — vnc-051

ADR content lives in Unimatrix (category `decision`), not in this file. This file is the index.

**List every ADR for this feature:**
`context_lookup({"category": "decision", "topic": "vnc-051", "agent_id": "<your agent type>"})`

**Read one ADR in full:**
`context_get({"id": <Unimatrix ID, integer>, "format": "markdown", "agent_id": "<your agent type>"})`
`context_get` resolves a superseded ID to its current version, so an older ID still returns the live decision.

Only uni-architect creates, corrects, or deprecates ADRs, or edits this file. If you find a conflict, raise it to the scrum master.

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| ADR-001 | 6521 | Slug snapshots go to the archive beside the store base; --project-dir selects nothing in slug mode | `$HOME/archive/<slug>/<YYYYMMDDTHHMMSS.mmmZ>`, derived from the one store base; reserved by an exclusive `.partial` | active, supersedes 6499 |
| ADR-002 | 6555 | Slug snapshots protect stores with one read-only check that resolves missing link targets, run three times, and refuse when it cannot look | Same check in the plan, after creation and before the rename; refuses unreadable entries, and an archive that others can write to or the server's user cannot use, also a HOME in which `archive` cannot be created; names the repair, with a command only for directories in `<HOME>/.unimatrix` or `<HOME>/archive`; one that is itself a link does not count, and with a link in the HOME path there is no command at all (D-089, D-098, D-116); three accepted gaps (D-035, D-124) | active, supersedes 6500, 6507, 6515, 6524, 6533, 6535, 6537, 6542 and 6554 |
| ADR-003 | 6543 | A slug snapshot started as root continues as the server's user, taken from the owner of the store's database | Switch users before the first write; a linked database counts by its target; if the database cannot be examined, the owner of the store base, and no other fallback; no chown; no need for the hash directory; if the owners differ, prints `chown -hR` within the limit of ADR-002 | active, supersedes 6501, 6508, 6517, 6522, 6525, 6530 and 6531 |
| ADR-004 | 6526 | A snapshot copies the index before the database, checks it with the rules of `load`, and counts searchable entries by data ID | Index first, so a retry copies only the index; unusable means empty `vector/` and a warning; an index without checksums is kept with a warning | active, supersedes 6502, 6509 and 6516 |
| ADR-005 | 6556 | Snapshot files are created privately by us, synced, and published by a rename that replaces nothing; a list of created paths drives cleanup | `create_new` 0600 and absolute path for SQLite; refusal in both modes if there is no space for one full copy (D-038, D-110); in slug mode also sync before and after the rename (a failure after it is an error) | active, supersedes 6503, 6510, 6513, 6518, 6527 and 6552 |
| ADR-006 | 6536 | snapshot --dry-run is the planning phase of the real run, for --slug only | Same plan and guards as the real run, unsafe index files and free space included; after a refused caller the permission checks are "not determined" (D-090); usage error without `--slug` | active, supersedes 6504, 6511, 6514, 6519, 6523, 6528, 6532 and 6534 |

Changed ADR of another feature:

| ADR | Unimatrix ID | Title | Decision (one line) | Status |
|-----|--------------|-------|---------------------|--------|
| nan-007 ADR-001 | 6529 | VACUUM INTO via sqlx + block_on Wrapper + Live-DB Path Guard | Split into rules for both modes and guards for `--out` only; private file creation; index check | active, supersedes 6416, 6505, 6512 and 6520 |
