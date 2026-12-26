# C6 — Node floor

Commit A, subject exactly `feat!: require Node.js >= 22, drop Node 18 and 20 (#1133)`. D-008, D-014, D-018.

| File | Change |
|---|---|
| `packages/unimatrix/package.json`, `packages/unimatrix/opencode-plugin/package.json` | `engines.node`: `">=22"` |
| `README.md` | **Four places**, lines 31, 162, 174, 265 at the current base: `Node.js >= 18` / `Node >= 18` -> 22 |
| `docs/client-setup.md` | Line 7 `Node.js >= 18` -> 22; line 363 `node-version: 20` -> 24 |
| `.devcontainer/devcontainer.json` | `"ghcr.io/devcontainers/features/node:1": {"version": "24"}` |
| `packages/test-package-structure.js` | Test renamed `test_root_package_engines_node_22`, expects `">=22"` |
| `packages/unimatrix/test/run-hook-client.js` | Header comment, see below |
| `packages/unimatrix/test/hook-client/run-hook-client.test.js:216` | "A line may be split where a pipe chunk ends, so count characters, not lines." |
| `packages/unimatrix/test/hook-client/mcp-bridge.test.js:792` | "on Node 18/20/22" -> "on Node 22" |
| `packages/unimatrix/test/check-zero-deps.js:36` | "builtinModules; also accept the `node:` prefix form." |

SCOPE Background 6 lists only README line 31. Lines 162, 174 and 265 state the same floor and fall under AC-17, whose verification searches all of `README.md`.

`run-hook-client.js` comment, corrected by #6203 (the old reason was the wrong way round):

```
// Why this exists: `node --test <directory>` fails on Node 24 (MODULE_NOT_FOUND). An explicit
// file list works the same on every supported version (22, 24) and OS.
```

No change: `CHANGELOG.md` (generated), `release.yml` (24), `q9-windows-mcp-proof.yml` (22), `packages/unimatrix/lib/**`, historical text under `docs/research/` and `product/`. Nothing checks the Node version at run time.

## Error handling

None: data and text only. `packages/unimatrix/package.json` is in `negative-proof-paths.txt`, so this commit runs the full proof.

`packages/test-package-structure.js` is run by nothing and has other stale assertions (`0.6.2`). Change only the Node assertion.

## Key test scenarios

- AC-13, AC-14, AC-17, AC-21 file checks; `devcontainer.json` still parses.
- Search for 18 and 20 as supported versions in `packages/`, `scripts/`, `README.md`, `docs/`. One accepted remainder: `node=20` in the `runKind` case "Before the scope gate", which models an old run.
- Packed tarballs: `npm install` warns `EBADENGINE` on Node 20, not on 22 or 24.
