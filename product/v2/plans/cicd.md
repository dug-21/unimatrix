# V2 Plan — CI/CD Tier Model

> Parent: [V2-DeliveryPlan](../V2-DeliveryPlan.md) §3, Stage 0 steps 1–2 and 4. **Status: DRAFT.**

## Principles

- **Build once, promote by digest.** The tag runs no new tests; it publishes artifacts already proven.
- **Same entry points everywhere.** Local, CI and delivery Gate 3c call the same targets (`just ci-pr`, etc.).
- **Behavioral gates are layout-resilient.** infra-001 (MCP + hook boundary) and the eval odometer decide refactor safety. Unit tests are informational for modules under split until they are under cap.
- **Repo is public.** GH-hosted runners (incl. macOS/Windows) are free; all logs and artifacts are public.
- **Test only what ships, where it ships.** Linux x64/arm64 run server + local client + remote client; macOS/Windows run the remote (HTTPS) client only. One platform-support declaration drives the client's guards and the CI matrix. Every Node suite declares `local` or `remote`. No local-mode suite runs off Linux, and every supported platform is proven before the tag.

## Tiers

| Tier | Trigger | Budget | Runs on | What it proves |
|---|---|---|---|---|
| **T0 Dev** | Edit / pre-push | ≤2 min | Local | `fmt`, `clippy` on changed crates, `nextest` affected crates |
| **T1 PR** (required) | Every PR | ≤15 min | GH-hosted Linux x64 (+ macOS/Windows remote-only set until nan-027 moves it to T2) | Build release binary once (artifact); `fmt`/`clippy -D`; W0 size ratchet; `cargo-deny` (warn-only, promoted per check). Unit tests (quarantine list). **infra-001 smoke against the built binary.** **DB:** fixture stores from every released schema version → migrate → verify; schema snapshot diff. **Client:** Node lint + unit; real `init` into temp home against the built binary (P1); MCP tool-schema contract test (#907) |
| **T2 Main** (stop-the-line) | Merge to `main` / `release/**` | 30–60 min | GH-hosted Linux x64 + arm64; macOS + Windows for the remote-mode Node set only | Full infra-001; HTTPS parity; container build + smoke; linux-arm64 build + Rust tests + local smoke; remote-mode Node client on macOS/Windows (#1057); version skew new-client×last-server and reverse (R26). **Emits SHA-tagged candidate artifacts** (binary x64 + arm64, npm tarballs, image digests) to scratch tags — the routine dry run |
| **T3a Eval regression** | Nightly | hours | GH-hosted | Eval odometer on committed **synthetic corpus** (relative: did results move); soak + SIGKILL/write-hog probes (Stage 1); flake detector; pinned-download check (#1046); outdated report |
| **T3b Calibration** | `workflow_dispatch` only | hours | **Self-hosted** (see below) | Eval on a **live-data snapshot**: tunes search/return weights; before/after ML-stack upgrades and W2 splits. Emits aggregates and proposed weights only |
| **T4 Release** | Tag | minutes | GH-hosted | No tests. Verify tagged SHA has green T2 + complete candidate set; promote in reversibility order: image manifest → GH release + assets → **npm last** (all-or-nothing, P2) |
| **T5 Deploy** (Stage 3+) | `main` green | continuous | Hosted | Image digest → two-cell staging → synthetic checks → prod. Rollback = previous digest |

`release/v1` runs T1 + T2 on its branch; T4 restricted to the V1 tag pattern; no T5.

## Rust + DB + client specifics

- **Migrations are forward-only:** fixture store per shipped version; every V1 release adds one; backup-before-migrate test.
- **Client/server contract:** tool schemas and hook payloads contract-tested in T1; cross-version matrix in T2.
- **ONNX model cached by hash** (`actions/cache`) — T1 never downloads it; readiness flakes (#1062) stop gating PRs.
- **Decouple infra builder from `cargo test --lib`** (#979) so a unit flake cannot block the integration gate.
- **Smoke timing unknown** — measure on first non-required T1 run. If >~10 min, split: subset in T1, rest in T2.

## Self-hosted runner (T3b only)

Fork PRs run their own workflow files, so a PR could target the runner. Required controls:

1. Only `workflow_dispatch` / `schedule` on `main` target the `self-hosted` label; no `pull_request` workflow does.
2. Repo setting: require approval for fork PR workflows from all outside contributors.
3. Isolated ephemeral runner (container/VM, separate user, `--ephemeral`); no access to dev home, `~/.unimatrix`, live daemons or credentials.
4. Snapshot mounted read-only, copied in by a host-side job; the runner never reaches a live store.
5. Output is aggregates only — enforced in the eval reporter; no entry content in logs or artifacts.
6. No repo secrets exposed to the runner.

Personal account → no runner groups; controls 1–2 carry the weight.

## Pain points this closes (from v0.12.0, #1060)

| # | Pain point | Evidence | Closed by |
|---|---|---|---|
| P1 | Tag-only gates; no PR `init` into temp home; install-layout drift reached the tag | #1060, #1053 | T1 |
| P2 | Release publishes before it verifies | run 46024469866 | T4 ordering |
| P3 | Pre-tag check too weak; dry run overwrites `:latest-<arch>` | #1060 | T2 candidates |
| P4 | No check that every declared gate executed | #1061 review | Gate-execution manifest (T1/T2) |
| P5 | Flaky and leaky tests | #1038, #1051, #1054, #1055 | Green baseline + quarantine |
| P6 | CI/local toolchain drift; no clippy | #1044 | T1 |
| P7 | PR workflow not runnable before Gate 3c | #1039 | T1 |
| P8 | Unverified external downloads | #1046 | T3a |
| P9 | Direct pushes to `main` | v0.12.0, `6bf2afb0` | Release branch/PR or narrow bypass |
| P10 | Misleading readiness signal | #1062 | Bugfix |
| P11 | Local-only (UDS) suites run on macOS/Windows, which are remote-only | #1051, `transport-uds.test.js` | nan-031 |
| P12 | linux-arm64 is first built and tested at the tag; skipped entirely on dispatch dry run | `release.yml` `build-linux-arm64` `if:` | nan-027 |
| P13 | Release build retries tests (`cargo test … \|\| cargo test …`), so a flake passes on the second try | `release.yml:98,192` | nan-028 |

## New work items (to file)

- Synthetic eval corpus + odometer baseline on it (T3a).
- Self-hosted calibration runner with the controls above (T3b).
- Gate-execution manifest (P4).

## Feature breakdown

| Feature | Outcome | Absorbs | Done when |
|---|---|---|---|
| **nan-025** T1 PR gate | A PR cannot merge if behavior breaks | #1044, #1039, #979, #756, #688, #1063 (init part) | T1 runs on every PR; injected-bad MCP response / install layout turns it red; smoke timing measured. Required after baseline sweep |
| *Green-baseline sweep* (bugfix sessions) | Red means red | #1038/#833/#790, #1054, #1055, #958, #757, #746, #815, #976, 15 xfail | T1 green for a week; quarantine list shrinking |
| **nan-026** Contract gate (T1) | Client/server and store compatibility cannot silently drift | #907 | Changing a tool schema or migration without its contract fails the PR. Precedes rmcp |
| **nan-031** T1 scope gate (#1080) | T1 runs only what the change set and supported platforms require | #1051 | Docs-only PR skips gates with recorded reason; no local suite runs off Linux; T1 ≤15 min |
| **nan-027** T2 main tier | Every merge yields proven candidates | #1053, #814, #781, P4 | Merge → complete SHA-tagged candidate set, or red naming the gate; candidates include linux-arm64, built and tested; macOS/Windows run the remote set only |
| **nan-028** T4 release promotion | A tag publishes proven artifacts, all or nothing | #908, #794, #793, P9 | Injected failure at any step leaves nothing published; no test retry in any release job. Gates the `release/v1` cut |
| **nan-029** T3a nightly | Quality and external drift watched without the human | #1046 | Deliberate ranking change detected overnight. Gates ML-stack upgrades + W2 |
| **nan-030** T3b calibration runner | Weights tuned on live data without leaking it | — | Manual run emits weights + metrics; no entry content in logs. Gates ML-stack upgrades |

**Order:** nan-025 → baseline sweep → T1 required; nan-026 → rmcp 3.x; nan-027 → nan-028 → first release through the new pipeline (rmcp + V1 security fixes) → cut `release/v1`. nan-029/030 before ML-stack upgrades and W2 splits. Nothing ships on the old pipeline.

**Design sessions:** each feature separately. nan-025's architecture defines the shared T1 entry points and job layout, designed for nan-026–030 to plug in.
