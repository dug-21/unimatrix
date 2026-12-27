# Stalls — bugfix-1112

| Timestamp | Phase | Child | Step |
|---|---|---|---|
| 2026-12-27T03:01:24Z | fix | Rust dev (test run + image build) | SM stopped with no live background children while saying it was waiting on the child; resumed to continue implementation and the gates |
| 2026-12-27T03:01:36Z | fix | — | Previous firing was false: the Rust dev was still running (commits 21067413, 4fc7e0e8, 4dfbae0f in its worktree; smoke image building). Retro item: the SM's stop notice cannot tell a live grandchild from a stall |
