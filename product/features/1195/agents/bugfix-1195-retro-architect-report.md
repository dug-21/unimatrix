# bugfix-1195 retro — uni-architect

Unimatrix entries consulted: #6405, #6396, #6400, #6406, #6409, #6386, #4085

## Results
- ADR #6405 (ADR-005 nan-008): validated; decision unchanged, commands match code (snapshot/eval clap args). No change.
- #6396, #6400, #6409: verified against main.rs, eval/mod.rs, embed_handle.rs, nli_handle.rs. No defects.
- #6406 -> #6412: added #1200 caveat (weights-only candidate inert); report section list updated to match render.rs.
- #6386 -> #6413: never commit snap-*/ until #1201; step 2 aligned to new empty dir, mode 700, delete-on-failure.
- Lesson #6414 stored: verify every command/flag/output/config snippet against source before correcting an entry or publishing docs examples.
- Edges: none.
- No ADR-INDEX.md: bugfix has no architecture/ directory; no new ADRs.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- returned #6396, #4085; no prior lesson on verifying corrections against code
- Stored: entry #6414 "Check every command, flag, output and config snippet against source before storing a correction or docs example"; corrected #6406 -> #6412, #6386 -> #6413
