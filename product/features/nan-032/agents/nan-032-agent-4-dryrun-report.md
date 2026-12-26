# nan-032-agent-4-dryrun report (C9, dry run only)

Record: `testing/dry-run.md`. No commit made in the nan-032 worktree.

- Aliases work in a called workflow. `GITHUB_JOB` is the called job's id.
- All suites pass on arm64 except one test in `rust-test` (F-1), a test fault. With the test-only fix below, `rust-test` passes 3 of 3 on arm64 and on x64.
- No product defect that needs a fix was found.
- Runs: 51957537249, 51959603449 (dry run); 51957537240, 51959603470 (T1 x64).
- Clean-up done. `git push --delete` hung in the VS Code credential helper; the branch was deleted with `gh api` instead.

## Open for the delivery leader

1. F-1 fix is **not** on `feature/nan-032`. Apply the patch below before commit C, or `rust-test-arm64` is red.
2. `DistDot` accepts vectors that are not unit length on arm64 (#4277). Existing behaviour; decide whether it needs an issue.

## Patch for F-1 (applies to b2aa82e7; proven in run 51959603449)

```diff
diff --git a/crates/unimatrix-vector/src/graph_rebuild_tests.rs b/crates/unimatrix-vector/src/graph_rebuild_tests.rs
index f7a071fd..4f805896 100644
--- a/crates/unimatrix-vector/src/graph_rebuild_tests.rs
+++ b/crates/unimatrix-vector/src/graph_rebuild_tests.rs
@@ -273,22 +273,26 @@ async fn test_incomplete_replacement_keeps_old_graph() {
 #[tokio::test]
 async fn test_panic_in_rebuild_keeps_old_graph() {
     let vectors = seeded_unit_vectors(7, 20, DIM);
-    let flagged = Flagged::new(&vectors).await;
-    let index = &flagged.index;
-    // DistDot panics on a dot product above 1, so the build panics on these two points.
-    let long: Vec<f32> = vectors[0].iter().map(|x| x * 3.0).collect();
-    {
-        let mut state = index.graph_write();
-        state.hnsw = new_graph(index.config());
-        state.hnsw.insert_slice((&long, 0));
-        // The point is stored before its distances are computed.
-        let second = catch_unwind(AssertUnwindSafe(|| state.hnsw.insert_slice((&long, 1))));
-        assert!(second.is_err(), "precondition: the distance panics");
-        assert_eq!(state.hnsw.get_nb_point(), 2);
-    }
+    let Flagged { index, dir } = Flagged::new(&vectors).await;
+    drop(index);
+    // Loading does not build a graph, so this capacity panics only in the rebuild, and on
+    // every architecture.
+    let broken = VectorConfig {
+        max_elements: usize::MAX,
+        ..config()
+    };
+    assert!(
+        catch_unwind(|| drop(new_graph(&broken))).is_err(),
+        "precondition: building a graph panics"
+    );
+    let store = open_store(dir.path()).await;
+    let loaded = VectorIndex::load(store, broken, &dir.path().join("vector")).await;
+    let index = Arc::new(loaded.unwrap());
 
-    assert_eq!(rebuild_gated(&Arc::downgrade(index)), Outcome::Failed);
+    assert_eq!(rebuild_gated(&Arc::downgrade(&index)), Outcome::Failed);
     assert!(index.needs_rebuild());
+    let all: Vec<u64> = (0..20).collect();
+    assert_eq!(missing(&index, &vectors[0], &all), Vec::<u64>::new());
 }
 
 /// Two flagged indexes wait for the gate without delaying their caller, and both finish.
```

## Knowledge Stewardship
- Queried: mcp__unimatrix__context_briefing -- T1 CI model, nan-032 ADRs, flake triage. Read: #6221, #6173, #6170, #4277.
- Stored: nothing novel to store -- the x86/arm64 `DistDot` difference is already #4277.
