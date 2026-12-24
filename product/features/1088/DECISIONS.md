# Decision Register — bugfix-1088

Client bundle token not scoped to its slug (GH #1088). Labels: bug, security, goal:trusted-identity (#5734). Security → diagnosis checkpoint is H1 (human).

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve root cause + approach (default client-bundle mints slug-bound token; registered slug required; architect B1-B4) | Approved | human | GH #1088 diagnosis + design review | H1/H3 security + ADR #5815 supersession |
| D-002 | diagnosis | (A) When is host-wide token refused by default? | Now, in this release: legacy_token_enabled defaults off; existing slugs must be re-issued bundles on upgrade | human | — | Only 3 live projects + 1 test project; re-issue is cheap |
| D-003 | diagnosis | (B) Default bundles lose Admin (context_quarantine, context_enroll)? | No — default bundle retains Admin, scoped to its slug | human | — | No other quarantine path exists; a separate admin interface is future work |
| D-004 | diagnosis | (C) Include reviewer R1-R3? | Yes. R2 rotation command must run via `docker exec` against the running container (no shell) | human | GH #1088 product review | Operator practice is docker exec |
| D-005 | diagnosis | (D) Follow-up issues | File: `project delete --purge` leaves tokens valid; separate admin interface. 0.13.0 flip issue dropped (superseded by D-002) | uni-zero-bugfix | D-002, D-003 | Flip now makes the 0.13.0 issue moot; D-003 implies admin-interface follow-up |
| D-006 | delivery | (H-1) Re-enabled host token keeps Admin on every project? | No — host token limited to read-write when enabled; no credential carries cross-project Admin. Correct ADR #6055 | human | GH #1088 comment 8006364345 | Operator rollout (release → rotate → re-issue) avoids it; this limits exposure on mistake |
| D-007 | delivery | Rollback to 0.12.x rejects tokens.json with admin-mode records | Accepted with docs: upgrade docs instruct back up/restore tokens.json | human | SM H-1 message | Human acknowledged risk |
| D-008 | bug-review | T1 waiver (product review open question) | Not needed: T1 run 51680450233 green on 4cb08e5d after the CI fix on main and rebase | uni-scrum-master | T1 run 51680450233 | Waiver question is moot |
| D-009 | bug-review | F3 remedy: D-004 asks for `docker exec`, which cannot re-own `tokens.lock` in the distroless image | Docs give `docker exec -u 0` to complete the command, then a busybox sidecar `chown` as the permanent repair. Pending primary confirmation | uni-scrum-master (proposed) | PR #1094 comment 8048733777 | Verified on a live container |
