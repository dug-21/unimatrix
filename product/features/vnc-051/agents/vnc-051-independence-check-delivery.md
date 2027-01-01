# vnc-051 Independence Check — delivery entries (uni-zero-reviewer)

Scope: every `Decided-by: uni-zero-delivery` entry in `DECISIONS.md` (D-084–D-087, D-093–D-097, D-100–D-109, D-112–D-115), judged against the human entries, cited sources, the listed artifacts and `.claude/protocols/uni/uni-primary-authority.md`. Advisory only.

Spawn prompt: IDs, paths and task only; no contract violation.

Unimatrix entries consulted: #6536 (ADR-006), #6543 (ADR-003), #6552 (ADR-005), #6333; briefing for vnc-051.

## Result

22 entries: 21 concur (3 with notes), 1 dissent (D-087, part 5). The dissent is an H7 item that should have gone to the human.

| ID | Verdict | Reason / note |
|----|---------|---------------|
| D-084 | Concur | `projects/delete.rs`: without `--purge` it only de-registers (line 1, 64). It replaces half of D-075, which uni-zero-design decided, not the human, so H11 does not apply. D-072's requirement (say which repair to use) is still met by `chown -hR`. AC-23 is amended to match. |
| D-085 | Concur | Adds test files only. Follows the CLAUDE.md cumulative-fixture rule and the 1,000-line limit. |
| D-086 | Concur, with note | RTS R-02 fixes no CI route for scenario 3, so running it by hand with a cited commit and output is fine. Note: R-02.3 says "each new smoke check fails when broken", but the cited control (`release-gate-snapshot-slug-logic-test.sh`, 38/38) breaks the shared check functions, not each case in `snapshot-slug-cases-lib.sh` (RISK-COVERAGE-REPORT). If the human counts that as partial coverage of R-02.3, it is an unrecorded H4 item. This is not a fault in D-086. |
| D-087 | **Dissent (part 5 only)**; parts 1–4 concur | Parts 1–4 follow from D-022, D-023, D-027, D-028, D-060 and D-061. Part 5, "AC-47 tested with a pipe that has no reader", changes the AC's condition even though the rationale says "no AC changes". AC-47 says *"If stdout is closed when the path is printed, the exit code, the error and the snapshot are the same"*. On Linux the Rust runtime reopens a closed fd 1 as `/dev/null`. I checked this with a minimal Rust binary run with `>&-`: the write returned Ok and it exited 0. So with stdout literally closed, the real command exits 0 and silently drops the snapshot path, which contradicts the AC text. Only a broken pipe produces the AC's behaviour, and that is the only case `test_closed_stdout_and_stderr` tests. Narrowing an AC's condition is H7, or H4 if the literal case ships as a gap. **Human action:** either amend AC-47 to "stdout with no reader (broken pipe)" and record that a closed fd 1 becomes `/dev/null` (path lost, exit 0), or decide that behaviour needs a change. Impact is low: operators capture stdout through pipes or `$(...)`. |
| D-093 | Concur | (1) ADR-003 #6543 says "If the switch fails, refuse". (2) Follows D-059. (3) Matches ADR-006 #6536 as the architect amended it for human D-090: only the rule-3 permission checks are skipped and the other guards still run. (4) Follows human D-088 ("`just rust-test` requires `strace` and passwordless sudo"). These are CI machinery changes that must be called out at merge (Gate 3c lists them). |
| D-094 | Concur | ID bookkeeping; correct when written. |
| D-095 | Concur | `chown -hR` on the store directory does reach a link target inside that directory. ADR-003 now states this. |
| D-096 | Concur | Makes the error text true. No behaviour change. |
| D-097 | Concur | New files fit the 500-line limit. Refusing an unresolvable target follows D-076 and the D-003 integrity boundary (fail closed). The smoke run still executes the AC-23 commands in the image's shell (D-079). |
| D-100 | Concur | ID bookkeeping. |
| D-101 | Concur | Docs follow from D-098 and D-018. `docs/client-setup.md:188` also covers the later human D-116 (link in the `HOME` path). |
| D-102 | Concur | Follows D-008. D-021's no-read-write-fallback rule covers slug mode only. |
| D-103 | Concur | The refusal is new in this feature (D-019); only its text changes. |
| D-104 | Concur, with note | Text only, with no change to exit codes or behaviour. It fits AC-19 and #6434 (errors name what was created). It is still a local-mode change that FR-36 does not list, and FR-36 says "any other difference is a regression" (human D-008). Recommend adding an FR-36 row or mentioning it at merge. Not an H-item, because D-008's purpose is back-compat and no caller depends on the false text. |
| D-105 | Concur | Same kind as D-097. |
| D-106 | Concur | Leaves the H8 call to the human, as the matrix requires. The human decided it in D-118. |
| D-107 | Concur | Same kind as D-097 and D-085. |
| D-108 | Concur | The architect already made this call in ADR-006 #6536 ("usage error without `--slug`"), which D-028 delegated to the architect. This entry records it. |
| D-109 | Concur | Adds a new check; removes none. It runs in `just docker-smoke` and in the smoke-amd64/arm64 release legs. Skipping it only in the time-limited nan-021 leg waives no protocol gate (not H8). The `gate-credentials-lib.sh` diff only adds an optional session-ID argument to a test helper, with no security-posture effect (not H1). |
| D-112 | Concur, with note | Correct when written, but now stale: ADR-002 was re-stored as #6554 for D-116 (ADR-INDEX.md), and no later register entry updates the ADR set. RTS lines 233 and 447 still cite #6542, which resolves to the current ADR through supersession. Recommend a bookkeeping entry listing the current set (ADR-002 #6554). |
| D-113 | Concur | Architecture local step 6 counts "the index files of step 5". Step 5 treats an unreadable index as damaged (human D-026, D-027), so leaving those files out keeps the count determinable, and ADR-005's "cannot be determined, refuse" still applies to the database and WAL. ADR-005's text does not mention the exclusion. An architect note would remove the ambiguity. |
| D-114 | Concur | Closes the gap rather than accepting it, which avoids H4. `test_needed_space_unknown` and `test_out_needed_space_unknown` are in RISK-COVERAGE-REPORT, and AC-42 passes. |
| D-115 | Concur | The brief now cites ADR-005 #6552. The stale R-12.6 note in `test-plan/cli-dispatch.md` has been replaced by the D-110 free-space section. |

## Entries that should have been human decisions

- **D-087 part 5 (AC-47 test condition): H7.** See above.

No other entry crosses H1–H11. D-093(1), D-097 and D-113 all touch guard or trust behaviour, but each is grounded in an ADR or a human entry and fails closed.

## Other observations (outside the entries)

- The register's latest ADR-set entry (D-112) lags ADR-INDEX.md (#6554).
- The Gate 3c image evidence is x86_64 only. arm64 container behaviour is first exercised at the tag. This is consistent with D-047 and D-099 as written, but the human should know it at merge.
