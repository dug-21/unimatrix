# Process findings — bugfix-1121

- [ ] `crates/unimatrix-embed/src/cache_perms.rs:51-59` — plain `File::open` on every hub-cache entry with no file-type check; a FIFO planted while the cache was world-writable blocks model download/load → act only on regular files/dirs (as `state_dirs.rs:58`) or open `O_NOFOLLOW|O_NONBLOCK` (as `store_dirs.rs:143`); already tracked in an existing issue (human, 2026-12-27)
- [ ] `cache_perms.rs:51-71`, `state_dirs.rs:49-68`, `store_dirs.rs:129-150` — three safe-chmod/chown helpers with different safeguards (cause of the finding above) → consolidate into one helper
- [ ] `crates/unimatrix-server/src/main.rs` — 2420 lines, over #6020 limit; blocked the #1154 WARN fix (D-H19) → split
- [ ] `.claude/agents/uni/uni-bug-investigator.md` — permission bugs found one path at a time after diagnosis (5 scope additions, D-H11..D-H15) → require running the whole command under umask 0 and as root at diagnosis (agent-definition edit — human: keep in process improvements, 2026-12-27)
- [ ] `.claude/protocols/uni/uni-bugfix-protocol.md` — 66 sleep-poll workarounds despite #6253 → spawn prompts say to wait via background tasks (protocol edit — human: keep in process improvements, 2026-12-27)
- [ ] SM spawn/test instructions — whole Node bin dir on PATH caused a false gate failure (#1158, #6266) → minimal PATH for ci-pr
- [ ] Local gate runs — ci-pr ran concurrently with another session's ci-pr on the same host (#1157) → check host is idle before a gate ci-pr
