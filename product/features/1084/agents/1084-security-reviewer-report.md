# Security Review: 1084-security-reviewer

PR #1114, reviewed at `5b2bf3ce` against `origin/main`.

## Risk Level: low

## Summary
No blocking findings. The new write uses bound parameters and validated input, touches one row, and removes the queued write that zeroed the counters. Two low-severity residual risks are noted below.

## Findings

### 1. The queued full-row write is still public
- **Severity**: low
- **Location**: `crates/unimatrix-store/src/topic_deliveries.rs:73`
- **Description**: `upsert_topic_delivery` has no production caller left, but a future caller could reintroduce the overwrite: the drain resets counters, `status`, `completed_at`, `github_issue` and `phases_completed`. Only a doc comment warns against this.
- **Recommendation**: Remove it, or make it test-only, under #1085.
- **Blocking**: no

### 2. A failed counter write is not retried
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/mcp/tools.rs:3219`
- **Description**: A write error (for example the 5 s pool timeout) logs a WARN only. If the review is then stored, later reviews are memo hits and skip Step 17. The counters stay missing or stale until a full recompute such as `force=true`, while observations still exist. This was already the case before the PR and was accepted in design review.
- **Recommendation**: None for this PR. Settle it before anything reads the table (#1085).
- **Blocking**: no

## OWASP Checks

| Check | Result |
|-------|--------|
| Injection | Static SQL, all values bound. |
| Input validation | Unchanged. `feature_cycle` must be non-empty, at most 128 long, with no U+0000-U+001F characters, so it cannot add a newline to the new WARN text. |
| Access control | Not changed by this diff. |
| Deserialization | No new deserialization. |
| Error handling | Errors stay in the log. If `TopicDeliveryNotFound` ever reached an MCP response, the catch-all returns a generic message. No new panic path. |
| Dependencies | No manifest or lockfile change. |
| Secrets | None in the diff; GitGuardian passed. |

## Blast Radius Assessment
Worst case is silent corruption of one `topic_deliveries` row per review, for example a wrong conflict list resetting `status` or `github_issue`. The SQL updates only the three counters, and a store test checks every other column on a completed row. Step 17's old existence check was the only production reader, and the review response does not use the table.

## Regression Risk
Low.
- Step 17 now does one direct write instead of a read, a direct update and a queued insert. It is awaited, with no `block_in_place` or `spawn_blocking` (#2266).
- The new `StoreError` variant could break an exhaustive match outside this workspace. T1 compiled the workspace.
- Test move: no test was dropped. Two existing tests gained variant assertions and two tests are new.
- The size-baseline change only lowers or removes limits.

## Verification
- I ran the store tests matching `topic_deliver`: 19 passed, 0 failed. I did not run the infra-001 handler test.
- T1 run 51694703142 succeeded at `4d3eed01`. HEAD adds only `STALLS.md`. T1 and macOS runs on HEAD were still in progress when checked.

## PR Comments
- Posted 1 review comment on PR #1114
- Blocking findings: no

## Knowledge Stewardship
- Queried: context_briefing, context_search, context_get -- #6050, #865, #3793, #2266 applied
- Stored: nothing novel to store -- #6050 already records the lesson from this bug

Unimatrix entries consulted: #6050, #865, #3793, #2266
