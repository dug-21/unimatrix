# Decision Register — bugfix-1089

Issue: #1089 — `project delete --purge` leaves that slug's bearer tokens valid. Labels: bug, security, goal:trusted-identity.

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Does H1 (security posture) apply to this bugfix? | Yes — diagnosis checkpoint and any security-review disposition go to the human | uni-zero-bugfix | authority matrix H1 | fix changes token trust/revocation |
| D-002 | diagnosis | Fix approach | Architect's revision: revoke-on-purge across all `{base}/*/tokens.json` (fail-closed on unreadable table; revoke before destroy; idempotent re-run on dataless slug) + refuse register while active tokens exist for slug | human | — | approved "arch's recommendations" |
| D-003 | diagnosis | Does delete without `--purge` revoke tokens? | No — tokens kept; purge is the only slug-freeing path | human | D-002 | per architect revision |
| D-004 | diagnosis | Multi-slug token on purge | Revoke entirely; print other slugs lost | human | D-002 | per architect revision |
| D-005 | diagnosis | Purge-while-running, stale `[[projects]]` stanza, `delete <path-hash> --purge` defects | Out of scope for this PR; filed as #1121, #1122, #1123 | human | D-002 | architect recommendation |
| D-006 | pr-review | Security finding 1 (pre-upgrade purged+re-registered slug keeps old --headless tokens) | Fix in this PR: document upgrade procedure to list and revoke stale labels, plus restart / leftover `[[projects]]` stanza warnings after purge | human | — | "these procedures need to be documented" |
| D-007 | pr-review | Security finding 2 (partial revoke across differently-owned tables; lost slugs not printed) | Accept for this PR; document the re-run recovery procedure; file follow-up issue | human | — | approved with merge-after-docs instruction |
| D-008 | pr-review | #1125 flaky test | Not quarantined; accepted as known flake for this PR; corrected in #1125 | human | — | "will correct in that issue... accept for this one" |
| D-009 | pr-review | Merge | Approved: squash-merge after D-006/D-007 docs edit lands and T1 passes on new HEAD; then close #1089, stop cycle, retro | human | — | "merge per our protocol" |
