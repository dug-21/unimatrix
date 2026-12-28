# Decision Register — bugfix-1190

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | kickoff | Which #1190 findings does this session fix? | Finding 1 only (`snapshot --out` guard misses symlinked `vector/`). Findings 2–4 stay open on #1190. | human | session kickoff; bugfix-1182 D-006 | Finding 1 is the must-fix-before-release item |
| D-002 | diagnosis | H1/H2: guard choice — scan other projects' `vector/` (A) or refuse any existing `{out_parent}/vector` (B)? | Architect assesses B (coverage, ADR #6388 conflict, re-snapshot behavior, dangling-link gap) before choosing | human | issue #1190 comment 8133790043 | B rests on code reading only |
| D-003 | diagnosis | Merge order vs #1195 (same `eval-harness.md` sentence) | Recommend #1195 merges first | uni-zero-bugfix | D-002; #1195 | Avoids conflict on shared sentence |
| D-004 | diagnosis | H1/H2/H11: adopt guard B+ (always `create_dir` `{out_parent}/vector`, refuse if anything exists; keep data-dir guard)? Widens D-001 (new refusal; closes findings 2–4 for new snapshots) | Adopt B+; scan (A) dropped | human | D-002; issue #1190 comment 8134143261 | Architect + reviewer recommend; closes R1–R3 |
| D-005 | diagnosis | H4: accept the missing-target gap (`vector` link to not-yet-existing target) or close it? | Close it: add the link check (same base) | human | issue #1190 comment 8134143261 | Must-fix-before-release class; cheap |
| D-006 | diagnosis | H4: snapshots from earlier versions with no `vector/` can still receive a foreign index | Accept as documented gap; wording in ADR #6388 | human | issue #1190 comment 8134168576 | No code change needed |
