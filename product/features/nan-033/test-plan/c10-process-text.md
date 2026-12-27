# C10 Process text

Files: `.claude/agents/uni/uni-validator.md:151`, `.claude/protocols/uni/uni-delivery-protocol.md:398`. Risk R-24. AC-24.

No selftest: `ci-selftest` runs after the prune, so `.claude/**` is not there. All checks are one-time.

| ID | Check | Expect |
|---|---|---|
| PT-1 | Extract the two "Proposed" blocks from SPECIFICATION.md; `grep -Fxc` each in its file | 1 each |
| PT-2 | `grep -Fxc` the two "Current" blocks | 0 each |
| PT-3 | `git diff --numstat origin/main...HEAD -- .claude CLAUDE.md` | the two files only, `1 1` each |
| PT-4 | `just one-method-guard` | PASS |
| PT-5 | Apply the new text to real output: P-9 (exit 0, cited SHA differs from HEAD) and one EK-03 failure (non-zero exit, differing SHA) | accept; blocker |
| PT-6 | `grep -rnE "headSha|SHA mismatch|t1-evidence" .claude` | no other line rejects a differing SHA; the four lines listed in ARCHITECTURE section 14 are unchanged |

P-9 is this feature's own Gate 3c: the validator runs `just t1-evidence` itself on the current docs-only HEAD. Output pasted by the tester does not count.
