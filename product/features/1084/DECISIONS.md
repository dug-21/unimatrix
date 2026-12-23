# Decision Register — bugfix #1084

| ID | Phase | Question | Decision | Decided-by | Source | Rationale |
|----|-------|----------|----------|------------|--------|-----------|
| D-001 | diagnosis | Approve proposed fix (single INSERT…ON CONFLICT counter upsert on write_pool, drop Step 17 enqueue, StoreError::TopicDeliveryNotFound, architect notes)? | Approved | human | — | Restores #1084 expected behavior |
| D-002 | diagnosis | Backfill existing all-zero topic_deliveries rows? | No backfill; accepted gap (H4) | human | — | No production reader of the table |
| D-003 | diagnosis | File follow-ups for topic_deliveries reader-or-retire and ADR #865 Abandoned-session drift? | File both as separate issues | human | — | Out of #1084 scope |
