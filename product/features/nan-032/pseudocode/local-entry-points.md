# C7 — Local entry points

## justfile `ci-selftest` (commit A)

```
[linux]
ci-selftest:
    shopt -s failglob; node --test scripts/ci/test/*.test.js
```

- The justfile shell is `bash -euo pipefail -c`, so the glob is expanded by bash. Do not quote it: Node 18 cannot expand a pattern itself.
- No match: `failglob` aborts the command line, exit 1. A failing test file: exit 1 from node.
- The glob does not descend. All `*.test.js` files must sit directly in `scripts/ci/test/`; helpers stay in `scripts/ci/test-support/`.
- Baseline measured on the delivery base: 362 tests, 0 skipped, 47 s on Node 18.20.8.
- Other `ci-*` recipes: cache-cleanup.md (commit P).

## ci-pr.sh (commit C)

In the final report, before the "Node versions other than local" line:

```
other_arch():
    case "$(uname -m)" in
      x86_64)         "every linux-arm64 job"
      aarch64|arm64)  "every linux-x64 job"
      *)              "every linux-x64 and linux-arm64 job (unknown local architecture)"

echo "  - $(other_arch)"
```

`GATES` does not change. Exit code and row format do not change. `tools-check` runs locally without `CI`, `GITHUB_JOB` or `T1_GRAPH`, so neither new check applies.

## Error handling

`uname` failing gives an empty string and falls into the last branch; never fatal.

## Key test scenarios

- Copy of the recipe line in an empty directory layout: non-zero exit. With one failing file: non-zero. (Run the command, do not match its text.)
- Extend SC-36 (`scope.test.js`), which already runs `ci-pr.sh` with a stub `just`: add a stub `uname` returning `x86_64`, `aarch64` and `riscv64`, and check the line. Stub only for the `-m` argument; pass other calls to the real `uname`.
- AC-15: count from the T1 log on Node 24 at least the higher of 362 and the delivery-base count; same count on Node 18.
