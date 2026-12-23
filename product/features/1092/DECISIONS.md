# Decision Register — bugfix-1092

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | H5: move all macOS T1 cells from arm64 to `macos-26-intel` (option F), dropping Apple Silicon coverage from T1? | Approved. Windows install-action bump to v2.90.19 approved with it. | human | — | Unblock CI for pending bugfixes now; Mac support is Node client only; permanent platform fix in an upcoming issue. |
| D-002 | diagnosis | H3: correct ADR #6043 to reflect option F? | Approved; uni-architect corrects via context_correct. | human | — | Follows D-001. |
| D-003 | implementation | H2: fix clock-race flake in `state.test.js` (`test_pruneoffsets_deletes_only_files_older_than_7_days`) within PR #1095? | Option A: pin `Date.now` for the test (pattern from `queue.test.js:213-225`), restore in `finally`; keep exact-cutoff assertion. | human | — | Green T1 needed to unblock other bugfixes; test-only change. |
| D-004 | implementation | Continue #1092 (option A: UDS suite Linux-only) or close? | Close #1092 unmerged; PR #1095 closed. Install-action pin bump (v2.90.19) and state.test.js clock fix move into #1080 (nan-031) design. | human | — | Test-only macOS scoping would be a stopgap redone by #1080; Intel macOS surfaced a new timing flake each run. Supersedes D-001 (option F) and D-003 delivery. |
