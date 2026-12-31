# Agent Report: vnc-051-agent-5-architect

**Task:** amend ADR-002 (D-089) and ADR-006 (D-090); update `architecture/ADR-INDEX.md` and `architecture/ARCHITECTURE.md`, also for D-084 and D-091.

**ADRs:** ADR-002 is #6537 (was #6533; #6535 is an intermediate version from this session). ADR-006 is #6536 (was #6534).

**ARCHITECTURE.md:** limit on repair commands (D-089); permission checks skipped after a refused caller (D-090); `chown -hR` as the only repair for a root-owned store (D-084). D-091: nothing to remove, there was no macOS-specific root or user-switch handling.

**Interface changes that follow from the decisions:**
- `guards::check` gets `caller_refused: bool` and returns the permission checks as their own guard, "archive permissions". Without that, the dry run could not show them as "not determined" separately from "store protection".
- `guards::repair` takes `base` instead of `home` and returns `Option<String>`, `None` outside the limit.

**Conflicts and open points:**
1. `pseudocode/store-protection.md` skips the permission checks if `geteuid() != owner.uid`. That misses a refused root when the database belongs to root and the store base does not: the IDs match, so the checks run. It also has one guard name, the old signatures and no D-089 limit. `pseudocode/slug-mode.md` lists the guard names without "archive permissions", calls `check` without the flag, and has the "Open point" that D-090 settles.
2. ADR-003 (#6531) prints `chown -hR` for the store directory without the D-089 limit. ADR-002 now says that the limit applies to it, as FR-16 does. ADR-003 itself was not amended, because the task did not include it.
3. D-090 read as rule 3 of ADR-002 only (`access` checks). Two other results after a refused caller also depend on who looks: "cannot examine" (rule 7) and an unreadable `vector`. They still run, and can report a directory that the server's user can read. The caller refusal stays first. To be confirmed.
4. FR-33 calls the skipped checks "the FR-10 checks". FR-10 also has the link, bind-mount and "others can write" checks, which still run under ADR-006.
5. Old ADR IDs #6533 and #6534 remain in D-082, SPECIFICATION.md, ACCEPTANCE-MAP.md, RISK-TEST-STRATEGY.md, IMPLEMENTATION-BRIEF.md and `test-plan/OVERVIEW.md`. `context_get` resolves them to the current versions.
6. The D-075 text about `project delete` and `project register`, replaced by D-084, remains in IMPLEMENTATION-BRIEF.md, RISK-TEST-STRATEGY.md, `pseudocode/docs.md` and `test-plan/docs.md`.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 3 entries, the vnc-051 ADRs #6521, #6533 and #6534
- Unimatrix entries consulted: #6521, #6527, #6531, #6533, #6534
- Stored: entry #6537 (ADR-002) and #6536 (ADR-006) via context_correct
