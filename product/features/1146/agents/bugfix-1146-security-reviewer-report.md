# Security Review: bugfix-1146-security-reviewer

PR #1184, head `a5824fb5` (code commit `830e485c`)

## Risk Level: low

## Summary
No blocking findings. The PR closes a missing capability check and a missing audit trail and opens no new input path. Three low-severity, non-blocking findings.

## Findings

### 1. Two `context_cycle_review` returns can write and leave no audit row, and no open issue tracks them
- **Severity**: low (pre-existing)
- **Location**: `crates/unimatrix-server/src/mcp/tools.rs:2817` (`maybe_auto_close`), returns at `:2926` (cached metrics) and `:2930` (no data)
- **Description**: With `auto_close=true`, a `cycle_stop` can be written before either return, and neither return emits an audit row. The no-data return also reports an error although the `cycle_stop` stays. The cached-metrics return can include verbatim transcript candidates. D-007 dropped this citing D-005, which D-010 later reversed; D-010 does not say whether D-007 still stands. #1160 does not list it.
- **Recommendation**: Confirm D-007 still holds, and add both returns to #1160.
- **Blocking**: no

### 2. `context_edge` has no write rate limit, and each call now adds a permanent row
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/mcp/tools.rs:3830`, `crates/unimatrix-server/src/mcp/edge_mutation.rs:214`
- **Description**: `context_store`, `context_correct` and `context_tag` call `check_write_rate`; `context_edge` does not. Before this PR a repeated no-op call stored nothing. Now each one adds an `audit_log` row, and that table is append-only with no garbage collection. A looping or hostile Write caller can grow the database without limit.
- **Recommendation**: #1160 item 4 covers the missing limit. Note there that calls now have a permanent storage cost, and raise its priority.
- **Blocking**: no

### 3. Redirect does not check the old `target_id`, which is now recorded in the audit row
- **Severity**: low
- **Location**: `crates/unimatrix-server/src/mcp/tools.rs:3923`
- **Description**: By design (ADR #6306) the old target need not exist, so `target_ids` can hold an ID that was never an entry. The `removed` list is empty in that case, so the row is still accurate.
- **Recommendation**: None for this PR. Audit readers should use `removed` and `inserted`, not `target_ids`, to see what changed.
- **Blocking**: no

## OWASP Checks

| Check | Result |
|---|---|
| Access control | `require_cap(Write)` runs right after the context is built, before validation and any store access. It applies both the token ceiling and the agent registry. All 15 tools are pinned by name to one gate. `agent_id` is still self-asserted within a token's ceiling (documented, pre-existing). |
| Injection | All SQL values are bound. The table and column names are constants. Audit `detail` and metadata use enum strings and integers; metadata is built with serde. |
| Input validation | Handler validation is unchanged and in the same order. No check was removed. |
| Deserialization | Rows are decoded before commit; a decode failure rolls back (tested). |
| Error handling | SQL errors return the generic storage error; a test checks that SQL text does not leak. Remove and redirect previously returned SQL text. |
| Dependencies | No manifest or lockfile change. |
| Secrets | None found in the diff; GitGuardian passes. |

## Blast Radius Assessment
- `apply_edge_change` now also serves `context_correct` redirects and the background repoint tick, through `redirect_graph_edge`.
- Worst case: a wrong `WHERE` clause in the shared delete would silently remove unrelated graph edges. I checked the predicate: the `OR` pair is parenthesised and bound to `relation_type`, and for one-directional types the second pair repeats the first. Tests cover the reverse edge surviving.
- A failure inside the function rolls back and returns an error. In the tick, an edge that cannot be repointed is left for compaction, which deletes it, as before.
- A crash or failed audit write just after commit loses the audit row. This is an accepted gap (ADR #6304).

## Regression Risk
- Low in code. I ran 59 targeted tests (edge mutation, capability ceiling, redirect): all pass. T1 run 52140771801 passed on `830e485c`; the head commit adds only `STALLS.md`.
- Medium in operation. HTTP `read` tokens and agents without Write lose `context_cycle_review`. This is intended and in the CHANGELOG. `/uni-retro` now passes `uni-scrum-master`, which is denied under `default_trust = "strict"` unless enrolled with Write.
- Callers that match on "edge added" for a repeated add now get "no change: ...".

## Scope
The diff matches the two issues. The `uni-retro` skill edit is recorded as approved (D-011).

## PR Comments
- Posted 1 review comment on PR #1184
- Blocking findings: no

## Knowledge Stewardship
- Stored: nothing novel to store -- #6284 (ungated tool) and #6241 (unaudited tool) already cover the general lessons
- Unimatrix entries consulted: #6304, #6312, #6306, #6279 in full; #6284, #6241, #6252, #4411 as search results
