| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | discovery | Approve #1218 diagnosis and fix? | Make force deletion, ingestion and validation atomic; preserve target schema_version in both modes; verify rollback, reopen and retry. | human | #1218 diagnosis and reviews; explicit approval | Failed imports must leave the original target usable. |
