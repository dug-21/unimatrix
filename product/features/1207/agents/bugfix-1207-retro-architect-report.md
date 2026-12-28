# bugfix-1207-retro-architect report

- Stewardship: #6439 (supersedes #5978) and #6440 kept unchanged; no duplicates.
- Pattern stored: #6444 (pipefail + `| grep -q` false green; corrected from #6442 then #6443 after measuring the safe forms).
- Procedures: none. #6439 takeaway 6 already covers running the patched smoke against the pushed image.
- ADR #6322 validated: the smoke now asserts no tokens.lock on a fresh volume.
- Lessons: none new.
- Edges: none.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_search "bugfix-1207" k20, pipefail/SIGPIPE, stall backstop -- #6439, #6440, #6322, #5978 (deprecated), #5261, #5345, #6253; no pipefail/SIGPIPE entry existed
- Stored: entry #6444 "Under pipefail, `producer | grep -q` is not a reliable test; for an absence check it is a false green" (pattern; corrected from #6442 and #6443)
