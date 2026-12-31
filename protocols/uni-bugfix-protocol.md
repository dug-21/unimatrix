# Bug Fix Protocol (Single-Session)

Triggers on: bug, fix, bugfix, defect, regression, broken, failing, error, crash.

---

## Execution Model

A single-session workflow that takes a bug report from diagnosis through merge. The session includes a human checkpoint after diagnosis — the human must agree with the root cause analysis before any code changes are made.

**This protocol is executed by a dedicated `uni-scrum-master` subagent — the Bugfix Leader — not by the primary agent.**

**Primary agent** (runs as `/uni-zero-bugfix`): you do NOT run this protocol. You (1) spawn `uni-scrum-master` with the bug report and session type `bugfix`, recording its agent ID; (2) triage each escalation it returns under `.claude/protocols/uni/uni-primary-authority.md` — decide and record routine items in `DECISIONS.md`, take H-items to the human — and resume the SM via `SendMessage` (to that agent ID) with the decision — never re-spawn; (3) present the final PR + assessment to the human. Kickoff spawn:

```
Task(subagent_type: "uni-scrum-master",
  prompt: "You are the Bugfix Leader. Session type: bugfix.
    Execute .claude/protocols/uni/uni-bugfix-protocol.md end to end.
    Bug report: {GH Issue URL or description}
    Escalate at each human gate per the Escalation Handshake and stop;
    I will resume you via SendMessage with the human's decision.")
```

**Bugfix Leader (the spawned uni-scrum-master, referred to as "you" below)**: read the SM agent definition (`.claude/agents/uni/uni-scrum-master.md`) for your role boundaries and the Escalation Handshake. You orchestrate — you NEVER generate content. Spawn specialist agents for all work. You cannot talk to the human — every checkpoint below is an escalation-and-resume, not a live prompt.

```
Bugfix Leader (you)                                  Specialist Agents
───────────────────                                  ─────────────────
read protocol + bug report
spawn investigator (Phase 1) ───────────────────────► diagnosis + proposed fix
◄────────────────────────────────────────────────────
spawn architect (Phase 1b) ─────────────────────────► design review of proposed fix
◄────────────────────────────────────────────────────
spawn uni-zero-reviewer (Phase 1c) ─────────────────► advisory product review → GH comment
◄────────────────────────────────────────────────────
present diagnosis + design review to human
★ HUMAN CHECKPOINT ★ (primary may decide per /uni-zero-bugfix §2)
human approves diagnosis + design
create branch (Phase 2)
spawn rust-dev ─────────────────────────────────────► implement fix + tests
◄────────────────────────────────────────────────────
spawn tester (Phase 3) ─────────────────────────────► full test suite results
◄────────────────────────────────────────────────────
spawn validator (Gate 3) ───────────────────────────► validate fix
◄──────────────────────────────────────────────────── PASS / REWORKABLE FAIL / SCOPE FAIL
on PASS: open PR
spawn security-reviewer ────────────────────────────► review PR diff (fresh context)
◄────────────────────────────────────────────────────
spawn uni-zero-reviewer (pr-review) ────────────────► advisory product review → PR comment
◄────────────────────────────────────────────────────
◄──────────────────────────────  present PR + security assessment
human reviews and merges
```

**The Bugfix Manager runs the session autonomously after human approves diagnosis and design.** Human re-enters only on scope/feasibility failures, rework exhaustion, or final PR review.

### Concurrency Rules

- ALWAYS batch ALL file reads/writes/edits in ONE message
- ALWAYS batch ALL Bash commands in ONE message
- Bug fix phases are mostly sequential — only one specialist active at a time

### Bugfix Rules

- Agents return: file paths + test pass/fail + issues (NOT file contents)
- Max 2 rework iterations at the validation gate — protects context window
- Cargo output truncated to first error + summary line
- The coordinator never generates fix code or diagnoses bugs — only orchestrates

---

## Initialization

The human starts a bug fix session by providing a bug report. This can be:
- A GH Issue URL
- A description of the bug (symptoms, reproduction steps, affected area)

The Bugfix Manager:
1. Reads the bug report (fetches GH Issue if URL provided)
2. Identifies the feature area and any related feature directories
3. **Declares feature cycle** — before any agent spawning:
   ```
   mcp__unimatrix__context_cycle({
     "type": "start",
     "topic": "bugfix-{issue-number}",
     "goal": "{1-2 sentence summary of the goal or problem to be fixed}",
     "next_phase": "discovery",
     "agent_id": "uni-scrum-master"
   })
   ```
   > **Resuming an interrupted session**: On re-entering a broken or resumed session, the leader's FIRST action is to re-issue `context_cycle(type:"start", topic:"bugfix-{issue-number}")` (idempotent server-side — `AlreadyMatches`; recreates the client tracker).
4. Passes relevant info & goal to the investigator in Phase 1

Worker agents are spawned with `isolation: "worktree"` for branch isolation (see `/uni-git` Worktree Isolation).

---

## Phase 1: Discovery

**Agent**: uni-bug-investigator

The Bugfix Manager spawns `uni-bug-investigator` to diagnose the root cause:

```
Task(subagent_type: "uni-bug-investigator",
  prompt: "Your agent ID: {issue-number}-investigator

    Bug report:
    {bug description or GH Issue URL}

    Affected area (if known): {area hint}

    Explore the codebase, trace the affected code paths,
    identify the root cause, and propose a targeted fix.

    Return: root cause analysis, affected files, proposed fix approach,
    risk assessment, missing test identification.")
```

Wait for the investigator to complete.

---

## Phase 1b: Design Review

**Agent**: uni-architect

After the investigator returns, the Bugfix Manager spawns `uni-architect` to review the proposed fix design **before any human checkpoint or code changes**:

```
Task(subagent_type: "uni-architect",
  prompt: "Your agent ID: {issue-number}-design-reviewer

    DESIGN REVIEW — proposed bug fix approach only. Do NOT implement.

    Bug report: {bug description}
    Investigator's proposed fix: {proposed fix approach from investigator}
    Affected files: {from investigator}

    Review the proposed fix for:
    1. Hot-path risks — does the fix introduce DB reads, locks, or I/O on a
       background tick, request handler, or other hot path? If so, flag and
       propose a safer alternative (cache, pagination, SQL filter pushed down).
    2. Blast radius — what is the worst case if the fix has a subtle bug?
    3. Architectural fit — does the approach follow established patterns for
       this subsystem? Query Unimatrix for relevant ADRs and conventions.
    4. Missing constraints — are there caps, idempotency guards, or error
       recovery steps missing from the proposed approach?
    5. Security surface — any new trust boundaries, input validation gaps, or
       privilege changes introduced by the approach?

    Post your design-review summary as a comment on the GH issue(s), including
    the ## Knowledge Stewardship block — the gate validator checks for it.

    Return:
    - Design assessment: APPROVED / APPROVED WITH NOTES / REWORK NEEDED
    - Findings: list of concerns with severity (blocking / non-blocking)
    - Revised fix approach (if REWORK NEEDED): concrete amendments to the
      investigator's proposal that address the findings
    - ## Knowledge Stewardship block with Queried: and Stored:/Declined: entries")
```

Wait for the architect to complete.

**If REWORK NEEDED**: The Bugfix Manager incorporates the architect's revised approach into the fix plan presented to the human. The investigator is NOT re-spawned — the architect's revised approach supersedes the investigator's proposal for the affected parts.

---

## Phase 1c: Product Review (Advisory)

**Agent**: uni-zero-reviewer

After the architect returns, the Bugfix Manager spawns `uni-zero-reviewer` for an independent, fresh-context product-lens review of the proposed solution:

```
Task(subagent_type: "uni-zero-reviewer",
  prompt: "Your agent ID: {issue-number}-zero-approach

    GATE: fix-approach
    Issue: #{issue-number}
    Review inputs: GH Issue #{issue-number} — body and phase comments
    (investigator diagnosis + architect design review)")
```

**Product Review Rules** (apply at every `uni-zero-reviewer` spawn):
- **Reviewers are always freshly spawned (PR review).** Every PR review — including a re-review after rework — spawns a NEW `uni-security-reviewer` / `uni-zero-reviewer`. Never resume a prior reviewer via `SendMessage`, even one from this same session. The new reviewer MAY read prior review comments on the PR (`gh pr view {n} --json comments,reviews`) to check whether earlier findings were addressed; the spawn prompt states only that prior reviews exist, never what they concluded. (Applies to the pr-review spawn and to the `/uni-review-pr` security reviewer.)
- The spawn prompt carries ONLY agent ID, gate, and issue/PR identifiers — never summaries, conclusions, or framing from this session. The fresh, disconnected context is the point.
- The reviewer posts an advisory comment on the GH Issue. The Bugfix Leader returns stance + comment link unaltered at the checkpoint and NEVER acts on or gates on it. The primary may use it to decide or recommend. Advisory — does not block.

### Human Checkpoint (MANDATORY — Escalation Handshake, do NOT proceed without human approval)

After the investigator, architect, and product reviewer return, the Bugfix Manager **returns the escalation block below to the primary agent and stops** (Escalation Handshake — the primary presents it to the human and resumes you via `SendMessage` with the decision):

```
DIAGNOSIS + DESIGN REVIEW COMPLETE — Awaiting approval.

Root Cause: {summary from investigator}
Affected Files: {list from investigator}
Proposed Fix: {approach — investigator's if APPROVED, architect's revised approach if REWORK NEEDED}
Design Review: {APPROVED | APPROVED WITH NOTES | REWORK NEEDED} — {architect findings summary}
Risk Assessment: {from investigator + architect}
Missing Test: {what test should have caught this}
Product Review (advisory): {stance} — {comment link}

Human action required: Review diagnosis and design, then approve to proceed with fix.
If either the diagnosis or design is wrong, provide feedback and I will re-investigate.
```

**On resume with the human's approval** (the primary `SendMessage`s you the decision):

```
mcp__unimatrix__context_cycle({
  "type": "phase-end",
  "topic": "bugfix-{issue-number}",
  "phase": "discovery",
  "outcome": {1-2 sentence brief summary of phase result},
  "next_phase": "fix",
  "agent_id": "uni-scrum-master"
})
```
then proceed to Phase 2

**If the primary resumes you with the human's disagreement**: Re-spawn the investigator with the feedback:

```
Task(subagent_type: "uni-bug-investigator",
  prompt: "Your agent ID: {issue-number}-investigator-v2

    REWORK: Human disagrees with initial diagnosis.

    Human feedback: {feedback}
    Previous diagnosis report: {path to investigator report}

    Read your previous report first from issue, then re-investigate
    with the human's feedback in mind.

    Return: revised root cause analysis, affected files,
    revised fix approach, risk assessment.")
```

---

## Phase 2: Fix Execution

**Prerequisite**: Human has approved the diagnosis.  You are STILL the scrum master.

**Agent**: uni-rust-dev or uni-js-dev — select by the language of the code being fixed (Rust `crates/**/*.rs` → uni-rust-dev; JS/TS edge client + Node tooling `packages/unimatrix/**` → uni-js-dev). A fix spanning both languages spawns one of each, scoped to its own files.

The Bugfix Manager:
1. Creates the bug fix branch: `git checkout -b bugfix/{issue-number}-{short-description}`
2. Spawns the matching dev agent with the agreed fix approach:

```
Task(subagent_type: "uni-rust-dev",
  prompt: "Your agent ID: {issue-number}-agent-1-fix

    BUG FIX — not a feature implementation.

    Bug report: {bug description}
    Root cause: {from approved diagnosis}
    Affected files: {from diagnosis}
    Proposed fix approach: {from approved diagnosis}
    Missing test: {from diagnosis}

    YOUR TASK:
    1. Implement the fix as described in the approved approach
    2. Write targeted test(s) that reproduce the bug and verify the fix
    3. Ensure the fix is minimal — do not include unrelated changes
    4. Run component-level tests during development

    RETURN FORMAT:
    1. Files modified: [paths]
    2. New tests: [test function names]
    3. Tests: pass/fail count
    4. Issues: [blockers]")
```

Wait for the rust-dev to complete. Provide updates back to the GH issue periodically.

```
mcp__unimatrix__context_cycle({
  "type": "phase-end",
  "topic": "bugfix-{issue-number}",
  "phase": "fix",
  "outcome": {1-2 sentence brief summary of phase result},
  "next_phase": "testing",
  "agent_id": "uni-scrum-master"
})
```

---

## Phase 3: Testing

**Agent**: uni-tester (execution mode)

The Bugfix Manager spawns `uni-tester` to run the full test suite:

```
Task(subagent_type: "uni-tester",
  prompt: "Your agent ID: {issue-number}-agent-2-verify

    PHASE: Test Execution (Bug Fix Verification)

    Read: product/test/infra-001/USAGE-PROTOCOL.md

    Execute:
    1. The new bug-specific tests written by the developer (`cargo test -p <crate> <filter>`)
    2. Merge `origin/main` into the branch first (`git fetch origin main && git merge origin/main`),
       so the tested code is the code that merges. Push the branch; run `just ci-pr` (fmt, clippy, rust-test, infra-smoke, ...)
    3. Integration suites relevant to the bug area via `just infra-suite "<suites>"` (see USAGE-PROTOCOL.md suite table)
    4. Wait for T1 on HEAD, then `just t1-evidence` and post the run ID and the `just t1-macos-status` line

    INTEGRATION TEST FAILURE TRIAGE (CRITICAL):
    - CAUSED BY THIS BUG FIX → Report back to Bugfix Leader for rework.
    - PRE-EXISTING / UNRELATED → Do NOT fix. File a GH Issue, mark the test
      @pytest.mark.xfail(reason='Pre-existing: GH#NNN — description').
    - BAD TEST ASSERTION → Fix the test. Document in results.
    Agents must NEVER fix integration test failures unrelated to the bug fix.

    If the bug was discovered by an integration test (GH Issue references
    a specific test), verify that specific test now passes and remove its
    @pytest.mark.xfail marker.

    Return: `just ci-pr` table, `t1-evidence` run ID and the `just t1-macos-status` line, any failures,
            integration test counts, any GH Issues filed.")
```

Wait for the tester to complete.
Write updates back to GH issue

---

## Gate 3: Validation

**Agent**: uni-validator

Spawn `uni-validator` with the bugfix check set:

```
Task(subagent_type: "uni-validator",
  prompt: "Your agent ID: {issue-number}-gate-bugfix

    GATE: Bug Fix Validation
    Issue: #{issue-number}

    Validate FROM ARTIFACTS — read the diff and the tester's already-posted results
    (its GH Issue comment). Run only `just ci-pr`, `just t1-evidence` and `just t1-macos-status` (FR-58/D-019);
    do not run ad-hoc cargo, clippy, or pytest suites yourself. Gate needs `gh` auth;
    branch must be pushed and T1 complete before validation. If the tester's results
    are missing or ambiguous, return REWORKABLE FAIL rather than re-running — the gap
    is the tester's to close.

    Validate:
    - Fix addresses the diagnosed root cause (not just symptoms)
    - No todo!(), unimplemented!(), TODO, FIXME, or placeholder functions
    - `just ci-pr` passed (table posted)
    - No unsafe code introduced
    - Fix is minimal (no unrelated changes included)
    - New test(s) would have caught the original bug
    - `just t1-evidence` passes on HEAD under the shared rule (run ID cited)

    **Shared rule (T1 evidence):** `just t1-evidence` exit 0 is the pass. Exit 3 (SCOPE-SKIP) is accepted only when the change under review has no code; cite the marker line. For any code change, exit 3 is a blocker. macOS is not part of T1. Report the `just t1-macos-status` line as it is: `missing`, `pending` or `failed` never blocks and is never written as passed. Do not wait for it. Copy the `CI machinery` line into your report.

    - Any xfail markers added have corresponding GH Issues
    - If bug was discovered by integration test, that test's xfail marker was removed
    - Knowledge stewardship: investigator, architect, and rust-dev phase comments each contain
      a ## Knowledge Stewardship block with Queried/Stored/Declined entries

    To verify Knowledge Stewardship:
      Run: gh issue view {issue-number} --json body,comments
      Read all phase comments. Verify each of the three agents has a ## Knowledge Stewardship
      block. Missing block = REWORKABLE FAIL. Present with no reason after "nothing novel" = WARN.

    Bug report: {bug description}
    Root cause diagnosis: {from approved diagnosis}
    Changed files: {from rust-dev return}
    New tests: {from rust-dev return}

    Post report as a comment on GH Issue #{issue-number}.

    Return: PASS / REWORKABLE FAIL / SCOPE FAIL, specific issues.")
```

**Gate results:**
- **PASS** →
  1. ```
     mcp__unimatrix__context_cycle({
       "type": "phase-end",
       "topic": "bugfix-{issue-number}",
       "phase": "testing",
       "outcome": {1-2 sentence brief summary of phase result},
       "next_phase": "bug-review",
       "agent_id": "uni-scrum-master"
     })
     ```
  2. Commit fix code + tests, open PR, proceed to Phase 4
- **REWORKABLE FAIL** → Loop back to Phase 2 with failure details (max 2 iterations). Include the gate report path in the re-spawn prompt.
- **SCOPE FAIL** → Session stops. Return to human with recommendation.

On PASS, the Bugfix Manager:
1. Stages and commits fix code, tests, and feature artifacts:
   ```bash
   git add product/features/{issue-number}/
   git commit -m "fix: {description} (#{issue-number})"
   ```
2. Pushes branch: `git push -u origin bugfix/{issue-number}-{short-description}`
3. Opens PR: `gh pr create --title "fix: {description} (#{issue-number})" --body "..."`

---

## Phase 4: PR Review (bug-review)

After the PR is opened, invoke `/uni-review-pr` with the PR number, feature/issue ID, and GH Issue number. This spawns a fresh-context security reviewer and assesses merge readiness.

For bugfix PRs, the review verifies the single gate report (not three delivery gates).

After the security review returns, spawn `uni-zero-reviewer` — an independent product-lens review of the fix delivery as a whole, including the security review's findings. It does NOT re-run the security review:

```
Task(subagent_type: "uni-zero-reviewer",
  prompt: "Your agent ID: {issue-number}-zero-pr

    GATE: pr-review
    Issue: #{issue-number}
    PR: #{pr-number}
    Review inputs: GH Issue #{issue-number} phase comments
    (gate report, security review)")
```

Product Review Rules apply (see Phase 1c). The reviewer posts an advisory comment with recommended actions; reviewer failure → note "product review failed" and proceed.

**Everything the cycle produces before merge goes in the PR**: gate reports and their delta notes,
security and re-review reports, `DECISIONS.md`, `STALLS.md`. Commit them to the branch before the merge
escalation. After merge, only `/uni-retro` commits to `main`.

When the security review returns with no blocking findings, **KEEP the bug-review phase OPEN and proceed
to Phase 5 (Human Review & Merge). Do NOT stop the cycle yet** — the merge/rework activity must be
attributed to the still-open cycle. If the review returns blocking findings, resolve them before
proceeding to merge.

**ONCE THE HUMAN MERGES** (strict order — **merge → close → retro**):

```
1. mcp__unimatrix__context_cycle({
     "type": "phase-end",
     "topic": "bugfix-{issue-number}",
     "phase": "bug-review",
     "outcome": {1-2 sentence brief summary of phase result},
     "agent_id": "uni-scrum-master"
   })

2. mcp__unimatrix__context_cycle({
     "type": "stop",
     "topic": "bugfix-{issue-number}",
     "outcome": "Bugfix complete. Merged. Root cause: {summary}. PR: {url}",
     "agent_id": "uni-scrum-master"
   })

3. /uni-retro   # post-close verbatim-candidate harvest; retrieval is repeatable + non-destructive
```

`context_cycle(stop)` is non-purging — it drains only the retrospective queue and writes an audit row
(ADR-005), and the review never purges, so the post-close `/uni-retro` reads an intact buffer and may
retrieve repeatedly. A close before merge, or a retro before close, is a defect.

---

## Phase 5: Human Review & Merge

The Bugfix Manager **returns the escalation block below to the primary agent and stops** (Escalation Handshake — the primary presents the PR to the human and resumes you via `SendMessage` once the human decides):

```
BUG FIX COMPLETE — PR ready for review.

PR: {PR URL}
Branch: bugfix/{issue-number}-{short-description}

Fix Summary:
- Root cause: {summary}
- Files changed: {list}
- New tests: {list}
- All tests passing: yes/no

Gate: Bug Fix Validation — PASS
Security Review: {risk level} — {summary of findings}
Blocking findings: {yes/no + details}
Product Review (advisory): {stance} — {comment link}

Reports:
- Link to GH issue

Human action required: Review PR and approve merge.
```

**On resume with the human's approval to merge**, the Bugfix Manager:
1. Checks the branch is current: `gh pr view {pr} --json mergeStateStatus,headRefOid`. If `BEHIND`, or HEAD is not the SHA the gate cited, re-gate per procedure #6350 (rebase or merge `origin/main`, push, `just t1-evidence` on the new SHA, re-gate section in the report) and return to the primary before merging.
2. Merges the PR with `gh pr merge --squash --delete-branch` (if human requests it) — squash preferred: one commit = one revert target if backout is needed
3. Closes the GH Issue with reference to the PR (if applicable)

---

## GH Issue Lifecycle

If the bug has a GH Issue:

1. **Phase 1 complete**: Comment with diagnosis summary
2. **Phase 2 complete**: Comment with fix summary and changed files
3. **Gate PASS**: Comment with gate result and PR link
4. **Merge**: Close issue with reference to merged PR

**Comment format** (post after each phase):
```
## {Phase Name} — {Status}
- Summary: {brief description}
- Files: [paths]
- Tests: X passed, Y new
- Issues: [if any]
```

---

## Rework Protocol

### Reworkable Failures
Fix doesn't address root cause, test gaps exist, code quality issues. Loop back to Phase 2 agents with failure details.

**Max 2 rework iterations.** If still failing after 2 iterations, escalate as SCOPE FAIL.

When re-spawning agents for rework:
1. Include the gate report path in the prompt
2. List specific failures to address
3. Instruct agent to read the gate report first

### Scope/Feasibility Failures
Root cause is deeper than expected, fix requires architectural changes, bug is actually a design issue.

**Session stops immediately.** The Bugfix Manager returns to the human with:
- What failed and why
- Recommendation: simple fix insufficient, needs feature work or design change
- All artifacts produced so far

---

## CI Commands and Output Truncation (CRITICAL)

Always truncate output. CI runs only through `just` (same recipes locally and in T1):
```bash
# Build: first error + summary
cargo build --workspace 2>&1 | grep -A5 "^error" | head -20
cargo build --workspace 2>&1 | tail -3

# Gates (the only CI method; same recipes as T1). Each prints a final `T1-GATE <gate> <result>` line.
just rust-fmt        # formatting
just rust-clippy     # clippy, -D warnings, pinned by `rust_pin`
just rust-test       # nextest + quarantine + doctests; hardened timeout/setsid inside
just deny            # cargo-deny advisories/bans/licenses (warn-only)
just ci-pr           # whole Linux subset; prints the gate table + NOT RUN LOCALLY list
```
Inner loop stays `cargo test -p <crate>` / `cargo check -p <crate>`.

NEVER pipe full cargo output into context.

---

## Agent Polling (CRITICAL)

Never use `sleep` to wait for background agents or tasks. Use `run_in_background` + `TaskOutput`:

```
# Launch agent in background
Task(subagent_type: "uni-tester", run_in_background: true, ...)
# -> returns task ID, e.g. "btask123"

# Read output when notified
TaskOutput("btask123")
```

You will be automatically notified when a background task completes. Do NOT sleep, poll, or proactively check before the notification arrives.

---

## Quick Reference: Message Map

```
BUGFIX LEADER (you):
  Init:       /uni-query-patterns + /uni-knowledge-search — prior knowledge
              mcp__unimatrix__context_cycle({ "type": "start", "topic": "bugfix-{issue-number}",
                "goal": "{summary}", "next_phase": "discovery", "agent_id": "uni-scrum-master" })
  Phase 1:    Task(uni-bug-investigator) — diagnose root cause → GH Issue comment
              ...wait...
  Phase 1b:   Task(uni-architect) — design review of proposed fix
  Phase 1c:   Task(uni-zero-reviewer, GATE: fix-approach) — advisory product review → GH comment
              ...escalate diagnosis + design review + product review to primary; STOP...
              ★ HUMAN CHECKPOINT (via primary) — resume via SendMessage on approval ★
              mcp__unimatrix__context_cycle({ "type": "phase-end", "topic": "bugfix-{issue-number}",
                "phase": "discovery", "next_phase": "fix", "agent_id": "uni-scrum-master" })
  Phase 2:    git checkout -b bugfix/{issue}-{desc}
              Task(uni-rust-dev) — implement fix + tests → GH Issue comment
              ...wait...
              mcp__unimatrix__context_cycle({ "type": "phase-end", "topic": "bugfix-{issue-number}",
                "phase": "fix", "next_phase": "testing", "agent_id": "uni-scrum-master" })
  Phase 3:    Task(uni-tester) — full test suite verification → GH Issue comment
              ...wait...
  Gate 3:     Task(uni-validator, bugfix check set) → GH Issue comment
              ...PASS → mcp__unimatrix__context_cycle({ "type": "phase-end", "topic": "bugfix-{issue-number}",
                          "phase": "testing", "next_phase": "bug-review", "agent_id": "..." })
                       → commit + push + PR
              ...FAIL → rework or stop...
  Phase 4:    /uni-review-pr — security review + merge readiness → GH Issue comment
              Task(uni-zero-reviewer, GATE: pr-review) — advisory product review → PR comment
              ...wait...
              ...no blocking findings → bug-review phase stays OPEN; proceed to Phase 5. Do NOT stop yet.
  Phase 5:    Escalate PR + security assessment to primary; STOP
              ★ HUMAN MERGE GATE (via primary) — resume via SendMessage once merged ★
              ...ONCE RESUMED WITH 'MERGED' (strict order — merge → close → retro):
                mcp__unimatrix__context_cycle({ "type": "phase-end", "topic": "bugfix-{issue-number}",
                  "phase": "bug-review", "agent_id": "uni-scrum-master" })
                mcp__unimatrix__context_cycle({ "type": "stop", "topic": "bugfix-{issue-number}",
                  "outcome": "Bugfix complete. Merged. Root cause: {summary}. PR: {url}", "agent_id": "..." })
                /uni-retro — post-close verbatim-candidate harvest (repeatable, non-destructive)
                /uni-store-lesson (if generalizable)
              SESSION ENDS
```

---

## Outcome Recording

The bug-review phase stays OPEN through the human merge decision. **Once the human merges** (Phase 5) —
and only then — close the bug-review phase, stop the cycle, then run `/uni-retro`. Strict order:
**merge → close → retro**. See Phase 4 for the full call syntax. `context_cycle(stop)` is non-purging
(ADR-005) and the review never purges, so the post-close retro reads an intact buffer.

Then use Unimatrix skills as applicable:

1. **If root cause is generalizable**: `/uni-store-lesson` — persist the root cause pattern so future investigators find it via `/uni-knowledge-search`. Tag with `caused_by_feature:{feature-id}` when applicable. Include what could have been done during the originating feature's design phase to prevent the bug.
2. **If diagnostic/repair sequence is reproducible**: `/uni-store-procedure` — store the technique so future agents can find it.

### Stewardship Compliance

The bugfix gate validator checks stewardship compliance for all three agents via `gh issue view {issue-number} --json body,comments`:
- Investigator phase comment must include `## Knowledge Stewardship` with `Queried:` and `Stored:`/`Declined:` entries
- Architect phase comment must include `## Knowledge Stewardship` with `Queried:` and `Stored:`/`Declined:` entries
- Rust-dev phase comment must include `## Knowledge Stewardship` with `Queried:` and `Stored:`/`Declined:` entries
- Missing stewardship block = REWORKABLE FAIL

All phase outputs (diagnosis, fix summary, gate results, security review) are posted as **GH Issue comments** — never written to the filesystem.
