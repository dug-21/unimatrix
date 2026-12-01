# nan-025 Wave 1 nextest triage (R-02, FR-26, RT-1)

Host: 16 cores, 62 GB. HEAD 68ca2235 + quarantine. Test-binary build cache warm for all runs (cold *build* not measured here).

## Wall times (`just rust-test`, end-to-end incl. list, override check, doctests)

| Run | Model cache | Wall | nextest phase | Result |
|---|---|---|---|---|
| r1 | cold (`UNIMATRIX_MODEL_CACHE`=empty dir) | 94 s | 30.3 s | FAIL — harness artifact, see below |
| r2 | cold (`XDG_CACHE_HOME`=empty dir; 167 MB downloaded) | 39 s | 28.5 s | FAIL (2) |
| r3 | warm | 39 s | 29.2 s | FAIL (1) |
| r4 | warm | 38 s | 29.4 s | PASS |
| r5 | warm, 3 quarantined | 40 s | 29.2 s | FAIL (1, new flake) |
| r6–r8 | warm, 4 quarantined | 38–40 s | 28.6–29.8 s | PASS x3 |

Warm budget 15 min: met (~40 s). Zero slow-timeout kills (RT-4). slow-timeout unchanged.

`cargo test --workspace` (hardened, setsid -w timeout 1200): run A 59 s rc=101 (stops at first failing binary); run B `--no-fail-fast` 50 s rc=0, 7244 passed.

## Failing-set comparison

| Test | nextest fails | cargo test fails | Class | Resolution |
|---|---|---|---|---|
| unimatrix-server::cert_provisioner `test_concurrent_first_boot_converges` | 2/5 (pre-quarantine) | 0/2 | pre-existing flake, nextest-amplified; intra-test thread race (no cross-test shared resource, serial would not fix) | quarantine, #757 (commented) |
| unimatrix-vector `index::tests::test_self_search_50_entries` | 1/5 | 0/2 | pre-existing flake (HNSW approximate) | quarantine, #1072 (new) |
| unimatrix-store::sqlite_parity_specialized `test_wal_mode_creates_wal_file` | 1/5 | 0/2 | pre-existing flake (WAL removed on close; own TempDir) | quarantine, #1073 (new) |
| unimatrix-server `eval::runner::sweep_tests::test_ac14_correlated_sweep_non_vacuous` | 0/8 | 1/2 | pre-existing flake (#833, dup #1038) | quarantine, #833 (commented) |
| unimatrix-embed `config::tests::test_resolve_cache_dir_default` | r1 only | n/a | harness artifact: test asserts path contains `unimatrix`+`models` and reads ambient `UNIMATRIX_MODEL_CACHE`. justfile/CI default (`$XDG_CACHE_HOME/unimatrix/models`) passes | none; cold runs must vary `XDG_CACHE_HOME`, not set an arbitrary `UNIMATRIX_MODEL_CACHE` |

Serial overrides added: none (no delta traced to a shared path/static/port). Model-cache fix: none required.
