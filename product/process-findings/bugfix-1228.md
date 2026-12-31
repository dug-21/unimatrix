# Process findings — bugfix-1228

- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:568-579` — tells agents to rely on `run_in_background` + completion notification, conflicting with #6488 (bounded waiter on a named artifact); caused the gate-3c stall → replace with pointer to #6488; validator spawn prompt (:340-348) names its gate comment as the completion artifact
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:408` — `gh pr create --body` has no required contents; PR omitted ADR-014 (#6347) `CI machinery` line and security disclosures → add a PR body template (T1 run ID, CI machinery line, security disclosures)
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:434` — post-gate DECISIONS.md/STALLS.md commits moved HEAD twice, each needing fresh T1 citation → batch merge-time register entries into one commit; note T1 re-citation per #6436
