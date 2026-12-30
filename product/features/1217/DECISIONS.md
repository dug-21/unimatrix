# Bugfix #1217 — Decision register

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | discovery | Approve diagnosis and H1 registry reconciliation policy? | Approved for non-force slug import only. Reconcile pristine seeds once in the transaction; reject modified targets and divergent protected policies, restore valid customized cortical-implant policy from trusted backups, retain duplicate rejection and rollback. No provisioning, export, force or path-hash behavior changes. Verify through restart and search. | human | #1217 diagnosis and architecture review; human approval in session | Restore the documented workflow without overwriting local authority. |
| D-002 | bug-review | How should the trusted-backup security advisory be addressed? | Add a warning to the README per-slug restore instructions in this PR. | human | PR #1222 security review and human approval in session | Entry hashes do not authenticate restored agent permissions. |
