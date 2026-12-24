# nan-031 retro architect report

Mode: retrospective. No ADR created, corrected or deprecated; ADR-INDEX.md unchanged.

## Stewardship and corrections

| Was | Now | Kind | Change |
|---|---|---|---|
| #6106 | #6120 | pattern | Placeholder title "hook-client: pattern" replaced; What/Why/How |
| #6083 | #6123 | pattern | Proven by CAN-6 attempt 2; ADR ref #6076 → #6094; `abandoned` (#6114) |
| #6039 → #6121 | #6128 | pattern | Step 4 "post-merge only" overturned by stand-in main (#6105); freshness/repeat rule; macOS out of T1; own-new-test flakes |
| #6038 | #6122 | procedure | t1-evidence exit 0/1/2/3, CI machinery line, manifest agreement; t1-macos-status, t1-main-status; batch doc commits before final T1; bounded background CI wait command; final-HEAD flake rule (D-068) |
| #6029 | #6124 | procedure | Node grid by platform mode, macOS own workflow, scope gate + prune, suite-mode declaration, test-counts listing, 180 s file timeout |
| #6035 | #6125 | lesson | Child notifications reach the primary, not the SM; primary resumes SM via SendMessage; copy-paste CI wait command |
| #5964 | #6126 | lesson | Generalized to delivery: approved phrase for deferred findings, concept-level leak check, submitted reviews cannot be deleted |
| #5102 | #6127 | lesson | Stray markup removed, tags restored |

Kept as is: #6068, #6107, #6108, #6109, #6110, #6111, #6114, #6116, #6118.

## ADR validation

nan-031 ADR-001..010 (#6094, #6101, #6117, #6071, #6072, #6112, #6086, #6077, #6115, #6105) and nan-025 ADR-010 #6078, ADR-014 #6113 match shipped code (spot-checked: prune guard, T1_MAIN constants, SHA grouping on main, `abandoned` handling, 180 s file timeout, uds-clock helper). None needs supersession.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- nan-025/nan-031 ADRs, canary pattern #6039, sleep lesson #6028/#6035
- Stored: nothing new; 9 corrections (#6120, #6122, #6123, #6124, #6125, #6126, #6127, #6128; #6121 intermediate). Edges: none.

Unimatrix entries consulted: #6035, #5102, #5964, #6038, #6039, #6029, #6068, #6083, #6106, #6107, #6108, #6109, #6110, #6111, #6114, #6116, #6118, #6094, #6101, #6105, #6112, #6113, #6115, #6117, #6078
