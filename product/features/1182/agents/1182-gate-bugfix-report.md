## Re-gate note (Bugfix Leader, procedure #6350)
- Gate PASS below was on `57ec3435`.
- HEAD before this record: `a6e171e9`; base `origin/main` `62531c87`, unmoved, so no rebase (range-diff not applicable).
- `57ec3435..a6e171e9`: the security review report only, under `product/features/1182/`.
- `T1-GATE t1-evidence PASS run=52167957493 attempt=1 sha=57ec3435 head=a6e171e9 confirmed_by=52175398304 ci_machinery=unchanged`
- The commit adding this file also changes only `product/features/1182/`; its T1 line is posted on #1182 before merge.

---

# Gate Bugfix: 1182-gate-bugfix (#1182, #1183)

**Result: PASS** on `57ec3435f0d4d18b608dd775c7be71d847c5a0b2` (branch pushed, origin = HEAD).

| Check | Status | Evidence |
|---|---|---|
| Root causes addressed | PASS | ID limit 2^62 applied in parse, `read_next_data_id`, `next_free`, empty start; `dump` cleans exact temp names before and after failure and turns the `hnsw_rs` panic into `Err`; compaction reads entries after the slot; `snapshot` uses `saved_basename`, rejects non-regular files, guards project directories |
| Architect [R] items | PASS | One boundary; exact-name matching with survival test; only `file_dump` in `catch_unwind`, cleanup afterwards; read after slot, error returned; `saved_basename` exported, old parser removed; guard resolves `out.parent()` and `vector`, only NotFound is absent; symlink check on all three files; tests moved to `snapshot_tests.rs` |
| Product review conditions | PASS | All snapshot checks precede `VACUUM INTO`; staged metadata file created before `file_dump`; two-project start test present |
| D-002..D-005 | PASS | Fixes and `--out` guard in the diff; gaps filed as #1189, #1190, #1191; ADRs #6375, #6376, #6377 active with the reviewed wording |
| Stubs / unsafe / unwrap | PASS | No `todo!`, `unimplemented!`, `TODO`, `FIXME`, `unsafe`, or new non-test `unwrap`/`expect` in added lines |
| Fix minimality | PASS | Beyond the fix: `det_embedding` test helper, `test_eval_offline.py` (4 tests failed on main; test-only commit), docs and `--out` help for the new refusal, ADR-INDEX update |
| New tests catch the bugs | PASS | All 15 listed tests exist. Tester ran them against restored old behaviour: defect tests fail there; the two guard tests pass as expected; `saved_basename` test not applicable |
| `just ci-pr` | PASS | Table posted by the tester, exit 0 on `c2369a43` (WARN: size-ratchet, deny-advisories, deny-licenses). `57ec3435` changes only `test_eval_offline.py`. Not re-run |
| Size rule | PASS | Tester: `just size-ratchet-gate` passes on `57ec3435` |
| T1 evidence | PASS | `just t1-evidence` exit 0, run below, every gating cell success |
| xfail hygiene | PASS | No markers added |
| Knowledge stewardship | PASS | Investigator, design reviewer (architect) and rust-dev comments on #1182 and #1183 each have the block with Queried and Stored/Declined |

## T1 (run by this gate)
```
CI machinery unchanged
T1-GATE t1-evidence PASS run=52167957493 attempt=1 sha=57ec3435f0d4d18b608dd775c7be71d847c5a0b2 ci_machinery=unchanged
T1-GATE t1-macos-status PASS run=52167957414 attempt=1 sha=57ec3435f0d4d18b608dd775c7be71d847c5a0b2
```

## Non-blocking, for the PR
- No PR is open yet. Per the product review, its text should say finding 3 also fixes wrong results (not only memory), and note the new `snapshot` refusal.
- #1180 is open and includes "4 eval result tests fail"; `57ec3435` appears to fix that part. Note it on the PR or on #1180.
- `test_eval_offline.py` is run by no CI job (tester report).

## Knowledge Stewardship
- Queried: `context_briefing`; `context_get` #6375, #6376, #6377
- Stored: nothing novel to store -- the gate passed and found no recurring failure pattern

Unimatrix entries consulted: #6375, #6376, #6377

