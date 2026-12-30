# Process findings — bugfix-1217

- [ ] `packages/unimatrix/test/hook-client/parity-layer2-uds.test.js:375` — empty Rust stdout assertion omits captured stderr → include a bounded, sanitized stderr excerpt on failure.
