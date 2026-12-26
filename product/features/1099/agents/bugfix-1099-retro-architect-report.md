# bugfix-1099-retro-architect Report

Mode: retrospective. Merged as d4f80545 (PR #1130).

## Unimatrix changes
| Entry | Action |
|---|---|
| #6149 → #6191 (lesson) | Corrected: fix has shipped, how to tell whether an index is repaired, sampling advice aligned with ADR #6170. Unrelated `Supports` edge to #6077 removed |
| #6168 → #6192 (lesson) | Corrected: shipped noise is 0.2, not 0.3; added the per-defect proof, the margin rule and the false D-006 coverage claim. `Supports` #6170 kept |
| #6122 → #6195 (procedure) | Corrected: step 10 chooses runs from the failure rate instead of N>=5; quarantine upkeep; arm64 gap in step 8 |
| #6193 (pattern) | New: no size-dependent work before the daemon binds its MCP socket |
| #6194 (pattern) | New: builder revision and background rebuild for derived on-disk artifacts |
| #6145, #6174 | No change (#6145 is already superseded) |

## ADR validation
| ADR | Status | Note |
|---|---|---|
| #6159 | Validated | Omits that the revision is saved only at graceful shutdown, so an install that is always killed rebuilds on every start |
| #6169 | Validated | "CI runner was not measured" is outdated: 88.7-90.5 s on T1, limit 150 s |
| #6170 | Validated | arm64 still not run (#1133) |
| #6160 | Validated | |
| #6161 | Validated | Defect #1118 still open |
| #5381, #5315 | Flagged | Basis is random levels with no seed; 0.3.5 uses a fixed seed. Re-measure the residual flip and the signed C0 exception |

No ADR was changed.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries; #6159, #6161, #6149, #6168, #6170, #5381 relevant
- Stored: #6193, #6194 (new); #6191, #6192, #6195 (corrections)
- Declined: separate lessons for quarantine moves (#6174), waiting (#6185), gh failures (#6183) and forward-only fixes (#6188), already held
