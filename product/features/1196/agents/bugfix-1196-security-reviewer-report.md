# Security Review: bugfix-1196-security-reviewer

PR #1203, reviewed at `1fc5b95c` against `origin/main`.

## Risk Level: low

## Summary
The read/write split, the bound on the limiter map and the limit-0 fix are correct and match ADR #6401. No blocking findings; one documentation wording point.

## Findings

### 1. Limit-0 wording is broader than the setting
- **Severity**: low
- **Location**: `README.md:584`, `CHANGELOG.md:13`
- **Description**: "refuses all writes by rate-limited callers" does not say which tools the setting covers. It applies to the four tools that share the write budget: `context_store`, `context_correct`, `context_tag`, `context_edge`.
- **Recommendation**: Say "refuses every call to these four tools".
- **Blocking**: no

## Checks
| Check | Result |
|---|---|
| Access control | Class is part of the window key, so searches cannot use write budget. Each write tool checks the `Write` capability before the limiter. The UDS exemption is unchanged and `HttpBearer` is not exempt. |
| Resource exhaustion | At most 1000 windows per class, ids over 256 bytes keyed by digest, rejected calls create no window. The scan for a new key covers at most 2000 windows. |
| Log injection | `agent_id` is cut to 64 characters by `chars()` and Debug-escaped (newline, ESC and bidi controls checked). Bearer values are never logged. |
| Log volume | One line per limited episode, one eviction line per class per window. All are emitted after the lock is released. |
| Panics | The `expect` reachable with a limit of 0 is gone. Lock poisoning is recovered. No `unwrap` or `unsafe` in non-test code. |
| Input validation | None removed. No new external input. |
| Dependencies | No manifest or lockfile change; `sha2` was already a dependency. |
| Secrets | None in the diff. |
| Moved tests | `gateway_tests.rs` matches the old inline tests apart from formatting. |

Ran the limiter, gateway and HTTP client-type tests on HEAD: 63 passed, 0 failed.

## Blast Radius Assessment
Six tools: `context_search`, `context_briefing`, `context_store`, `context_correct`, `context_tag`, `context_edge`. The worst case for a limiter bug is a caller wrongly refused for up to one window, or a limit not enforced. Neither can corrupt stored data. State is in memory and resets on restart.

## Regression Risk
Low. Public signatures, default limits, error format and env parsing are unchanged. The combined ceiling per caller rises from 300 to 360 calls per hour, as approved in D-001. Caller identity is out of scope here: #1187.

## PR Comments
- Posted 1 comment on PR #1203
- Blocking findings: no

## Knowledge Stewardship
- Queried: `context_briefing`, one search; used #6401, #6404, #6391, #4680.
- Stored: nothing novel to store -- #6391 already covers the shared-window lesson.
