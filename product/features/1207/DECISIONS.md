# Decision Register — bugfix-1207

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve diagnosis and fix (gate 3 loops tokens.json/token only; assert no tokens.lock)? | Approved | uni-zero-bugfix | #1207 diagnosis + design review comments; ADR via #1117 | Evidenced on v0.13.0 image; architect concurs; test-script-only, restores issue's expected behavior; nan-021 parity shares cause |
| D-002 | test | Accept planted-lock negative run + full amd64 smoke pass as the "would have caught it" test, no new stub test (H4)? | Accepted; #1063 stays open | human | — | — |
| D-003 | triage | File parity-lane hidden smoke stdout as its own issue? | Filed #1208; out of this PR | human | — | — |
| D-004 | triage | Release recovery for v0.13.0 container? | Cut new patch release v0.13.1 after merge | human | — | — |
| D-005 | triage | File ungated bare `:latest` push as its own issue? | Filed #1209; out of this PR; land before v0.13.1 tag | human | — | — |
| D-006 | test | Classify `just ci-pr` `parity-layer2` failure (`test_replay_http_origin_frames_over_uds`) as pre-existing flake (H8)? | Accepted as #1161 | human | — | — |
| D-007 | pr-review | Disposition of security finding: token-leak grep under pipefail (gate-credentials-lib.sh:48, from #1088) (H1)? | File as #1211; out of this PR; fix before v0.13.1 tag | human | — | — |
| D-008 | pr-review | Merge PR #1210 (H6)? | Approved | human | — | — |
