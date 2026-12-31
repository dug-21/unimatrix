# vnc-051-agent-10-investigator Report: D-106

Both causes were found and reproduced on demand. Both are in code that vnc-051 does not change, and both reproduce at the merge base ac711b71 and at a9d56c36. The disposition is a human decision (H8).

## 1. test_ac14_correlated_sweep_non_vacuous

### Cause
A race in the evaluation setup: the real ONNX model replaces the test's embedding provider while the test runs.

1. `EvalServiceLayer::from_profile` (`eval/profile/layer.rs:267-276`) calls `embed_handle.start_loading`, which loads the real model in the background.
2. `run_fixture_sweep` (`eval/runner/sweep.rs:149-152`) then injects the test's provider with `set_ready_with_provider`. The state is now `Ready`, so `wait_for_embed_model` returns at once.
3. When the load ends, `EmbedServiceHandle::spawn_load_task` (`infra/embed_handle.rs`) sets the state to `Ready(onnx)` without checking what is there.
4. From then on that profile embeds queries with MiniLM, while the corpus vectors came from the test's provider.

Each of the three profiles has its own handle and load. If the replacement falls between the `baseline` and `baseline_repro` queries, their scores differ (line 318: 0.427 against 0.0140 for the same entry). If it falls earlier, the expected entries are missing from the results (line 218).

### Evidence
200 runs per row, only this test in the process, model in the local cache.

| Binary | Parallel | Failed | Line 218 / 318 |
|---|---|---|---|
| ac711b71 | 1 | 8 | 0 / 8 |
| a9d56c36 | 1 | 8 | 1 / 7 |
| ac711b71 | 8 | 141 | 74 / 67 |
| a9d56c36 | 8 | 144 | 76 / 68 |
| ac711b71, log line added | 8 | 153 | 83 / 70 |
| a9d56c36, log line added | 8 | 139 | 65 / 74 |
| ac711b71, load may not replace `Ready` | 8 | **0** | |
| a9d56c36, load may not replace `Ready` | 8 | **0** | |

- With the log line, all 292 failed runs had at least two replacements by the end of the replay. Most passing runs had them too, too late to matter to an assertion.
- Forced order (a9d56c36, 5 s wait before the replay): 20 of 20 failed, all at line 218. The same with the guard: 0 of 20.
- The rate depends on how long the load takes compared with the replay. That can explain the 77 and 64 of 200 seen earlier; those runs were not repeated under their conditions.

### Can vnc-051 reach it?
Not the cause: `infra/`, `services/`, `eval/runner`, `eval/corpus`, `unimatrix-embed` and `unimatrix-core` are unchanged since ac711b71. In `eval/profile`, only a comment in `layer_tests.rs` changed.
The test does run one changed function: `VectorIndex::load` now checks files through `saved_index::verify`. With the race removed, both commits passed 200 of 200.

### Fix options
- **A (recommended): do not start the load when a provider is injected.** Give `from_profile` an optional provider, passed by `run_fixture_sweep`. This removes the race, and also the wasted loads and any model download in the test. `from_profile` has two callers outside its tests.
- **B: the load does not replace an existing `Ready`** (one check under the write lock in `spawn_load_task`). Smallest change; this is what was measured above. It touches the handle that the server uses. There the state is not `Ready` before the first load or a retry, so no change is expected. The three model loads remain.
- Not a fix: retries, a longer wait, or fewer threads. A longer wait makes it fail every time.

By reading only: if the load fails (for example no cached model and no network), the same write replaces the provider with `Failed`, and the searches then return an error.

### Missing test
Inject a provider, let a background load finish, and check that the handle still returns the injected provider. For B this needs a way to complete the load without the real model.

### Related
- `scripts/ci/quarantine.json` excludes this test from nextest under #833 as a "flake under parallelism". Parallelism only changes the timing. Open issues on the same test: #746, #790, #833, #1038, #1235.
- Lesson #4990 and #746 explain line 218 by HNSW randomness. The guard results contradict this for hnsw_rs 0.3.5; 0.3.4 was not measured.
- Separate weakness: `DeterministicProvider` gives every text one of two vectors (all components equal, plus or minus). The index offset is lost in the `f32` rounding. All entries therefore tie or are opposite, so the test says little about ranking. This does not cause the failures.

## 2. Hang in bridge::tests

### Cause
`test_do_bridge_returns_ok_when_peer_closes` hangs when the stdin of `cargo test` is open and idle.

1. `do_bridge` (`bridge.rs:144`) copies from `tokio::io::stdin()`. Tokio does this with a blocking read on a runtime thread, which cannot be cancelled (stated in its documentation).
2. The peer closes, the `select!` ends and `do_bridge` returns.
3. At the end of the test the runtime is dropped, and this waits for the blocked read. It ends only when stdin gets data or is closed.

### Evidence

| stdin | ac711b71 | a9d56c36 |
|---|---|---|
| open idle pipe | 40 of 40 hung (stopped after 8 s) | 40 of 40 hung |
| pipe at EOF | 0 of 300 | 0 of 300 |
| `/dev/null` | 0 of 300 | 0 of 300 |

- 20 runs in parallel. In a hung process, one tokio thread was in `pipe_read` on fd 0, and the test thread was waiting on a futex.
- The other 8 `bridge::tests` pass with an open pipe. None of them reads stdin.
- Same finding as open issue #1126, which had not traced it.

**Proven:** the mechanism, and that stdin alone decides the result.
**Not proven:** that the run in the 7b report was this case. The report names neither the test nor its stdin. It is the only test in the module that reads stdin, and the later pass fits a different stdin.

### Can vnc-051 reach it?
No. `bridge.rs` and `Cargo.lock` are unchanged, and the test calls no changed code.

### Production has the same behaviour
Checked with the real binary and a stand-in daemon: after the daemon closed the connection, the bridge logged "bridge session ended" but was still running 10 s later. It exited (code 0) as soon as stdin was closed. So a client that keeps stdin open does not see the process end when the daemon stops.

### Fix options
- **A (recommended for the test): `do_bridge` takes its reader and writer as parameters**; `run_bridge` passes stdin and stdout, the test in-memory streams. Production behaviour stays the same.
- **B (production too): end the bridge process when `run_bridge` returns**, with `Runtime::shutdown_background` or `process::exit` after flushing stdout. This changes what clients see, so it needs its own decision. It does not fix the test, so A is still needed.
- **Until then:** `cargo test -p unimatrix-server </dev/null`.

### Missing test
The current test with an in-memory reader that stays open. For B: a process test with stdin held open that expects the bridge to exit after the daemon closes.

## Risk and confidence
- Confidence: high for both causes; medium that the hang in the 7b run was this one.
- Blast radius: 1A the evaluation code only; 1B the embedding handle of the server; 2A `bridge.rs` only; 2B every stdio client.

## Method
Separate worktrees and target directories in the scratchpad, removed afterwards. A first series was discarded, because both worktrees shared one target directory and overwrote each other's test binary. Not run: the full `cargo test -p unimatrix-server`. No issue was filed or changed.

## Unimatrix entries consulted
#4990, #6191, #5381, #6274, #3734 (read in full); #2380, #4174, #4881 (search results only). The vnc-051 ADRs were read in the index only; none covers this code.

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- 20 entries, none on these causes; the searches found #4990
- Stored: entry #6548 on the provider race and entry #6549 on the stdin hang, via context_store
- #4990 not corrected: its line 218 explanation was made on hnsw_rs 0.3.4, which was not measured here
