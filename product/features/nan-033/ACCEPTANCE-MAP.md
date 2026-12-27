# nan-033 Acceptance Criteria Map

AC text condensed; `DECISIONS.md` is authoritative, then `SCOPE.md`. Test files are under `scripts/ci/test/` and run with `just ci-selftest`. AC-25, AC-26 and the fork PR start are never reported as proven before merge; the delivery PR lists them in a checklist the human confirms (D-035).

| AC-ID | Description | Verification Method | Verification Detail | Status |
|-------|-------------|--------------------|--------------------|--------|
| AC-01 | Docs-only push on a same-repo PR branch after a qualifying source runs no gating, warn or report-only job; verdict green | shell | Real run on this PR: `gh run view <id> --json jobs` for the docs-only commit shows only scope and verdict executed | PENDING |
| AC-02 | Push to `main` with proven code runs only `scope` and `t1-verdict`, green, also behind a shortened PR head; a Rust cache-key or `model.lock` change gives a full run | test | Stand-in job lists of both merges; `just ci-selftest` carry.test.js, one case per rust-cache-paths.txt pattern (ten, `scripts/ci/model.lock` included, D-024) | PENDING |
| AC-03 | Shortened run records source id, attempt, SHA and own SHA in log, summary and record | test | verdict-carry.test.js on all three outputs; inspect one real run | PENDING |
| AC-04 | A shortened run or scope-skip is never a source | test | carry/evidence-carry tests with each as only candidate; real: two docs-only commits name the same full run | PENDING |
| AC-05 | `one-method-guard` runs on HEAD in every shortened run; violation is red | manual | Stand-in: docs-only commit with a retired command form on a qualifying source; verdict red with file and line | PENDING |
| AC-06 | Any non-allowlisted difference gives a full run | test | carry.test.js: test file, workflow, scripts/ci, justfile, allowlist, rename out of crates/, code below docs-only tip; real code commit | PENDING |
| AC-07 | Full run (never red or shortcut) for missing, failed, cancelled, incomplete, running, disqualified (runs of the last 7 days), too old, unrecorded, unreadable source, API or git failure | test | carry.test.js and source.test.js, one case per condition, real failing command; missing source commit with equal tree id refused (D-025) | PENDING |
| AC-08 | Fork, other workflow or other event is never a source; fork PRs never shortened | test | source.test.js and workflow-carry.test.js, one case each | PENDING |
| AC-09 | Dispatch always full; nothing forces a shortened run or picks its source | test | carry.test.js dispatch plus caller-settable env variables; one real dispatch | PENDING |
| AC-10 | Verdict green for `carried` only with scope success, complete source, all gates skipped | test | verdict-carry.test.js full generated table | PENDING |
| AC-11 | `t1-evidence` checks every source rule, exits 0, cites source, cells, both SHAs, confirming run | test | evidence-carry.test.js; real output on the docs-only HEAD | PENDING |
| AC-12 | `t1-evidence` fails if any check fails, including a later disqualifying run | test | evidence-carry.test.js, one case per Q rule with a green shortened run; missing commit exit 1, failed fetch exit 2 | PENDING |
| AC-13 | `t1-main-status` answers from the source, prints both; later failure red until a dispatch or a passing re-run of the failed run; unproven never green nor passed over | test | main-status.test.js incl. dispatch and passing re-run; stand-in for the green case | PENDING |
| AC-14 | Full-run and scope-skip results unchanged in all three readers | test | `just ci-selftest`; existing tests pass, diff reviewed for fixture-only changes | PENDING |
| AC-15 | Part (a) on real runs: full, docs-only shortened, code commit full | manual | Three run ids recorded in the evidence | PENDING |
| AC-16 | Part (b) on a stand-in main, including a merge with a shortened PR head | manual | Stand-in run ids and the byte check of #6105 | PENDING |
| AC-17 | Stand-in: a change to a Rust or model cache-key input (`scripts/ci/model.lock` included) runs full despite an equal-content source | manual | Run id and the id of the unused source | PENDING |
| AC-18 | ADRs #6228, #6225, #6101, #6080, #6078 amended; #6234 unchanged | file-check | ADR-INDEX.md lists #6288, #6310, #6283, #6311, #6285 as current | PENDING |
| AC-19 | If HEAD needs the full negative proof, a source without `full_proof: true` is rejected by lookup and `t1-evidence` | test | false/null/missing in carry and evidence tests; base equal to SHA, non-ancestor, merge-base mismatch | PENDING |
| AC-20 | Lookup has its own limit under 5 minutes; expiry gives a full run, not red | test | carry.test.js with a real hang and grandchild ignoring TERM; elapsed time measured | PENDING |
| AC-21 | `actions: read` for the scope job only; others `contents: read`; fork PRs still start | test | workflow-carry.test.js on three files; real same-repo run downloads a record. Fork start unproven at merge; PR checklist item (D-035) | PENDING |
| AC-22 | A source within age as of the shortened run does not go stale for readers | test | evidence-carry.test.js: read 30 days later exit 0; record gone exit 2; re-run source prints both attempts | PENDING |
| AC-23 | `product/process-findings/**` plus allowlisted paths is non-code and pruned | test | New case in prune.test.js: non-code by the real list, pruned, code-root check green; scope.test.js gets only the SC-19 allowlist line | PENDING |
| AC-24 | Process wording accepts a differing cited SHA, still requires fresh `t1-evidence`; wording approved in D-032 | grep | Diff of uni-validator.md and uni-delivery-protocol.md equals the text approved in D-032 | PENDING |
| AC-25 | First qualifying real merge is shortened on `main`; `just t1-main-status` answers from the source | manual | Post-merge: delivery PR checklist, human confirms (D-035) | PENDING |
| AC-26 | First real `main` push changing a cache-key input (`scripts/ci/model.lock` included) runs full and saves the Rust or model caches whose key changed | manual | Post-merge: delivery PR checklist, human confirms (D-035) | PENDING |
| AC-27 | Re-running a shortened run never gives green from a source currently refused | test | carry/verdict-carry tests; real: verdict alone red, then Re-run all jobs | PENDING |
| AC-28 | Scope-only failure or cancel without failed gate does not disqualify | test | source.test.js with verdict at failure, plus counter-cases from the specification | PENDING |
