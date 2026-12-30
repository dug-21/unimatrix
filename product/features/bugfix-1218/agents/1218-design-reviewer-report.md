# Phase 1b design review — #1218: APPROVED WITH NOTES

No blocking findings. `import/mod.rs:209–255,380–430` confirms the wipe precedes `BEGIN IMMEDIATE`; `inserters.rs:22` can replace the target marker even without force. Missing markers read as version zero (`migration.rs:64–71`). The proposal restores nan-002's atomic database boundary without changing migrations or the dump format.

**Non-blocking implementation notes**

- **Hot path:** CLI only. The writer lock now spans the existing deletes too; no extra reads, tick or request work. Keep preflight and warning count before acquiring the sole writer. Pass the same `&mut SqliteConnection` through ordered deletes, ingest and hash verification. Release it before embedding and provenance; those failures remain post-commit, not rollback cases.
- **Blast radius and recovery:** Both slug and path-hash restores risk losing the whole target or making it unopenable. Route all failures after BEGIN through one rollback path, including late DELETE and failed COMMIT if still active. Preserve the originating error; do not return a connection with an unresolved transaction to the pool. No automatic repair of already damaged stores.
- **Security and fit:** No new privileges or input channel. Preserve live-PID and audit refusals, append-only audit exclusion, non-force seed handling, newer-header rejection and the existing hash oracle. Exclude `schema_version` from DELETE and skip every such decoded counter before upsert and counting in both modes, independent of hash skipping. Ordinary counters remain portable. Summary and provenance will count actual inserts.
- **Evidence:** Seed distinct originals, then fail after valid replacement rows on parse and separately chain validation. Inject a late DELETE abort to exercise partial wipe. Assert specific errors, original rows/tags/counters and no replacements after real reopen. For missing or contradictory marker rows on successful restores, inspect the raw stored marker **before** reopen too: migration could mask a downgrade. Exercise non-force replay and the reported slug path. Reuse fixtures; both `import/mod.rs` and `tests/import_integration.rs` are size-baselined, so prefer a sibling test module over growing those files.

## Knowledge Stewardship
- Queried: `context_briefing`, `context_lookup`, `context_get` — single-writer, atomic restore, post-commit indexing and slug safety. Unimatrix entries consulted: #336, #1143, #1144, #1145, #1146, #2145, #4640, #5697, #6020, #6273, #6456.
- Declined: nothing novel to store — #6456 covers the restore lesson; no ADR change.
