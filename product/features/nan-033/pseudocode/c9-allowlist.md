# C9 — Allowlist line

File: `scripts/ci/noncode-paths.txt`. D-017, D-036, ADR #6283.

## Change

Add exactly one line, after `product/growth/**`:

```
product/process-findings/**
```

No parser, classifier or prune change. The line has the valid form `<dir>/**`.

## Effects

- A change that touches only this path and other allowlisted paths is non-code in `t1-scope`, so also for `t1-macos.yml` and `just ci-pr` (D-036). With one code path added it stays code.
- `t1-provision` deletes the files before every gate except `scope` and `t1-verdict`.
- The change to the list is itself always-code, so this PR runs in full.

## Before the change

Search the T1 recipes, `scripts/ci/**`, `packages/**`, `crates/**` and `product/test/**` for readers of `process-findings`. A reader found is reported to the scrum master, not worked around.

## Error handling

None of its own. A malformed line would make the whole list invalid, which means code.

## Key test scenarios

- `scope.test.js` SC-19: the approved list `B1` gains the same line at the same position. It is the only edit in that file.
- `prune.test.js`, one new case: C11.
