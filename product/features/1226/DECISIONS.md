# Decision Register — #1226 (bugfix-1226)

Retire dogfood install/switchover tooling (superseded by npm install + personal-cloud). Run under bugfix protocol as a chore at human request.

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Run a non-bug chore under the bugfix protocol, in a worktree? | Yes; "diagnosis" = inventory of references to removed files and the five Unimatrix entries; "fix" = the issue's In-scope list only | human | — | Human instruction at session start |
| D-002 | diagnosis | Approve the in-scope inventory (delete 2 scripts + dogfood-effect test + its test-counts line; no justfile/CI/guard edits needed)? | Approved for in-scope items; carry-commit, AC rewording, extra entries pending human (H2/H7) | uni-zero-bugfix | Issue #1226 In-scope list; architect review | Inventory evidenced, matches issue scope exactly |
| D-003 | diagnosis | Carry config commit 6a00ce91? | Not needed: already on origin/main; branch from origin/main | human | — | Verified `git branch -r --contains 6a00ce91` → origin/main |
| D-004 | diagnosis | Reword Done-when search/grep criteria? | Drop all search/briefing-result criteria (we don't control ranking). Done-when = associated records verified deprecated or corrected (status check by ID). Grep criterion: `git grep -E 'dogfood-install\|dogfood-switchover'` matches only product/features/ and product/research/ | human | — | Human: "You do not control the search algo" |
| D-005 | diagnosis | Handle entries beyond issue's five? | Yes. Rule: entry wholly about dogfood → deprecate; entry covering many things with dogfood content → correct to remove the dogfood content. Architect applies rule (proposed: deprecate #4927 #4928 #4932 #5837; correct #4923; keep #4941) | human | — | Human direction |
| D-006 | diagnosis | Duplicate context_search result (#5900)? | Open a tracking issue for post-personal-cloud-migration anomalous retrieval behavior; record this as first observation; future anomalies added as comments; no fix until a trend appears | human | — | Recent prod DB migration + quarantine removal; wait for trend |
| D-007 | bug-review | #4941 keep→deprecate; correct-list wider than D-005 proposal (14 entries incl. borderline #4938 #4940 #4942)? | Approved: architect's plan (issue comment 8235767368) — deprecate 10, correct 14, keep 10; generic "dogfood" usages left untouched | uni-zero-bugfix | D-005 (human rule; list was a proposal) | Plan applies the D-005 rule; borderline entries contain dogfood-client content, so correct per rule |
| D-008 | merge | Merge PR #1231? | Approved; rebase-merged at 6e853efa | human | — | H6 |
| D-009 | merge | Close #1025 (multi-harness dogfood)? | Closed as not planned; superseded by #1226 | human | — | Dogfood client retired |
