# Process findings — bugfix-1211

- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md:566-579`: says to wait for automatic background-completion notifications, but child notifications go to the primary, not the SM, so the SM idles unwoken → replace with #6253 rule 1: one bounded background waiter on the child's GH comment, with its task id named before ending the turn
- [ ] `.claude/agents/uni/uni-scrum-master.md:230`: same wrong "wait for the completion notification" model → same fix as above, citing #6253
- [ ] `.claude/protocols/uni/uni-primary-authority.md:65`: the stall backstop only fires after a child completes, so an SM that idles naming a "running" child with no live waiter goes unrecorded → also fire, and log to STALLS.md, when the SM ends its turn naming a running child without a background task id
- [ ] `.claude/skills/uni-zero-bugfix/SKILL.md:20`: the diagnosis checkpoint watches H1/H2/H3 but not H4, which let D-002's bundled deferral pass as a scope call → add an H4 check: classify every deferred follow-up as a false pass or a false failure; any false pass goes to the human (#6453)
- [ ] `.claude/agents/uni/uni-tester.md:118`: has no guidance on waiting; the tester sleep-polled 42 times → wait for T1 with one bounded background `gh run watch` on the exact HEAD, and run image builds with run_in_background (#6253 rules 3-4)
