# Decision Register — bugfix-1092

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | H5: move all macOS T1 cells from arm64 to `macos-26-intel` (option F), dropping Apple Silicon coverage from T1? | Approved. Windows install-action bump to v2.90.19 approved with it. | human | — | Unblock CI for pending bugfixes now; Mac support is Node client only; permanent platform fix in an upcoming issue. |
| D-002 | diagnosis | H3: correct ADR #6043 to reflect option F? | Approved; uni-architect corrects via context_correct. | human | — | Follows D-001. |
