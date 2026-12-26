# Process findings — bugfix-1089

- [ ] `.claude/skills/uni-retro/SKILL.md:260-266` — architect spawn template lists only design-feature artifacts; bugfix evidence lives in GH comments, and `gh issue/pr view --comments` fails (Projects-classic GraphQL error) → add bugfix variant using `gh issue view N --json body,comments` / `gh pr view N --json comments,reviews`, and read artifacts from `origin/main`
- [ ] session scratchpad (investigator repro scripts) — leftover named pipe made a glob `wc -c` hang to the 120s timeout → agents remove pipes/repro files on completion
