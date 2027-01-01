# Evaluation Harness

The evaluation harness is the mandatory gate between any Unimatrix intelligence
change and production. Before a retrieval model swap, confidence weight adjustment,
NLI re-ranking integration, or GGUF model lands, a developer runs the harness to
produce a quantified evidence report. Regressions are caught early; improvements
are demonstrated, not assumed; the human reviewer sees exactly what changed and why.

## Contents

- [When to use it](#when-to-use-it)
- [Overview](#overview)
- [nan-018 capabilities — tunability, trust, cost, fixture corpus, drift guard](#nan-018-capabilities)
- [Step 1 — Snapshot the database](#step-1--snapshot-the-database)
- [Step 2 — Extract eval scenarios](#step-2--extract-eval-scenarios)
- [Step 3 — Run the evaluation](#step-3--run-the-evaluation)
- [Step 4 — Generate the report](#step-4--generate-the-report)
- [Step 5 — Record the baseline](#step-5--record-the-baseline)
- [Writing profile TOMLs](#writing-profile-tomls)
- [Reading the report](#reading-the-report)
- [Understanding the metrics](#understanding-the-metrics)
- [Hand-authored scenarios](#hand-authored-scenarios)
- [Live-path clients (D5/D6)](#live-path-clients-d5d6)
- [Safety constraints](#safety-constraints)

---

## When to use it

Run the offline harness (D1–D4) before shipping:

| Change type | Gate |
|---|---|
| Retrieval model swap (embedding ONNX file) | D1–D4 required |
| Confidence weight tuning (`ConfidenceWeights`) | D1–D4 required |
| NLI re-ranking integration (W1-4) | D1–D4 required |
| GGUF model integration (W2-4) | D1–D4 required |
| New scoring or ranking logic in `unimatrix-engine` | D1–D4 recommended |
| Schema or storage changes only (no ranking impact) | Optional |
| Documentation changes | Not needed |

Run the live-path clients (D5/D6) before shipping:

| Change type | Gate |
|---|---|
| Hook IPC processing changes (W3-1 GNN training) | D6 required |
| MCP tool response changes | D5 recommended |
| Context injection logic changes | D5 recommended |

---

## Overview

The harness consists of six components:

```
D1  unimatrix snapshot         -- full DB copy (all tables, no daemon writes)
D2  unimatrix eval scenarios   -- mine query_log → JSONL eval scenarios
D3  unimatrix eval run         -- replay scenarios through A/B config profiles
D4  unimatrix eval report      -- aggregate results → Markdown report

D5  UnimatrixUdsClient (Python) -- MCP tool calls over the daemon's UDS socket
D6  UnimatrixHookClient (Python) -- hook IPC calls over the daemon's hook socket
```

D1–D4 are **offline**: they operate against a frozen snapshot, require no running
daemon during evaluation, and produce no writes to any live database. D5–D6 are
**live**: they connect to a running daemon and are used for integration-level
observation and pipeline testing.

---

## nan-018 capabilities

nan-018 upgraded the harness from a positive-relevance-only instrument into one
that also measures **trust** (correctness/negative properties), **cost**
(token-weighted noise), and **tunability** (sweepable status-penalty levers),
validated against a **durable fixture corpus** guarded by a **retrieval-shape
hash**. This section is the capability-level overview; each capability links to a
Band-2 guide with the detail needed to author / migrate / sweep.

| Capability | What it adds | Detail |
|---|---|---|
| **Tunable `[graph_penalty]` config** | The crt-014 status-penalty `const`s become per-profile, sweepable levers (7 levers + an optional multiplier). Defaults reproduce current behavior **bit-for-bit**; the section is **eval-only**, not a deploy re-tune. | [Config-knob reference](./eval-config-knobs.md) |
| **Trust / negative metric class** | `forbidden_absent` (absence) + `rank_below` (relative rank) assertions, plus `redirect_to_head`, evaluated **in the harness** so they ride A/B sweeps and the regression gate. | [Fixture-corpus authoring guide](./eval-fixture-authoring.md) |
| **Token-weighted cost** | `cost_tokens = Σ token_proxy(result)` — the tokens an agent pays to read the set; `k` is a secondary axis. `token_proxy` is a documented **proxy**, not a real tokenizer. | [Config-knob reference §cost](./eval-config-knobs.md) |
| **Fixture corpus + property assertions** | Hand-authored entry-graphs (the five status shapes) with property-based ground truth, never literal ids. The durable primary corpus. | [Fixture-corpus authoring guide](./eval-fixture-authoring.md) |
| **Two-corpus model** | Fixture = primary/durable (trust authority, carries the stamp); snapshot = realism/ephemeral (P@5/MRR baselines, re-snapshot on drift). | [Two-corpus model](./eval-two-corpus-model.md) |
| **Drift guard (retrieval-shape hash)** | The fixture corpus carries a shape-hash stamp; the harness **hard-errors** (primary) / **warns** (snapshot) on a mismatch with the running schema's shape. | [Schema-migration runbook](./eval-corpus-migration.md) |

### The new metrics in the report

The report adds a correlated section **`## 5C. Correlated Trust / Relevance /
Cost`** — for the same scenarios in one table, the trust verdict (PASS only when
both `absence_pass` and `rank_pass` hold) + P@K + MRR + cost + Δ cost vs baseline.
This is what makes a steepness sweep read as "steepness X → trust held AND
relevance did not regress AND cost did not inflate" in a single run.

The Zero-Regression Check (Section 5) is extended: a candidate is flagged as a
regression for any of `mrr`, `p@k`, **`trust`** (a trust verdict flips
pass→fail), or **`cost`** (cost grew vs baseline). Trust-flip and cost-growth
follow the same **OR / fail-in-body-only** semantics as the existing MRR/P@K
check — `eval report` exit code is unchanged.

<a id="cost-growth-is-advisory"></a>
**Cost growth is advisory (ε = 0.0).** Any cost growth vs baseline (`cost_delta >
0.0`) is *reported* in the regression block, but it **blocks nothing** — eval is
the instrument, not a workflow gate. The ε = 0.0 threshold means "report any
growth"; it introduces no passing tolerance band and does not affect the exit
code. A non-zero blocking threshold would be premature tuning (the cost threshold
is ASS-037 authority, and no cost distribution yet exists to set a defensible
number against).

> **Eval is NOT a workflow quality gate.** Wiring eval execution into the dev
> workflow as a standing decision gate (CI-on-every-PR, blocking regression
> policy) is a separate future design, explicitly out of scope. The drift guard's
> hard-error is the one exception, and it protects *corpus validity* (a
> precondition), not the body-only *quality verdict* — re-stamping a drifted
> corpus is asset maintenance, not gating eval results. A migration may run the
> corpus **once** to validate; it does not make eval results a standing gate.

---

## Step 1 — Snapshot the database

Take a full, self-contained copy of the active database before touching any code.
The snapshot is the fixed input for all subsequent eval steps — it must not change
between runs.

```bash
# A new directory for each snapshot: its index is stored next to it in vector/.
SNAP_DIR=$HOME/unimatrix-eval/$(date +%Y%m%d-%H%M%S)
mkdir -p -m 700 "$HOME/unimatrix-eval" && mkdir -m 700 "$SNAP_DIR" &&
  unimatrix snapshot --out "$SNAP_DIR/snap.db"
  # Delete "$SNAP_DIR" when the evaluation is done: it holds sensitive data.
```

This runs `VACUUM INTO` against the active database and writes a read-only SQLite
file containing **all tables** (entries, query\_log, graph\_edges, co\_access,
sessions, observations, shadow\_evaluations, and all analytics tables). The
`export` command excludes analytics tables; `snapshot` does not.

The `snapshot` command also copies a sibling `vector/` directory containing the
HNSW index files (`unimatrix.hnsw.graph`, `unimatrix.hnsw.data`,
`unimatrix-vector.meta`) alongside the snapshot database file. When `eval run`
constructs an `EvalServiceLayer` from the snapshot, it automatically loads the
vector index from this sibling directory, restoring full search fidelity. If the
live index has never been dumped, the `vector/` directory is empty and `eval run`
falls back to a fresh empty index (backward-compatible with pre-fix snapshots, which
have no `vector/`).

**Use a new, empty directory for each snapshot.** The index is always written to
`vector/` next to the snapshot file, whatever the file is called. A second snapshot in
the same directory is refused. Earlier versions replaced the index of the first, so
`eval run` on the first can silently find nothing by vector search, or use the wrong
vectors. If you move a snapshot, move its `vector/` directory with it. If you already
have several snapshots in one directory, do not rely on eval results from them; take a
new snapshot in its own directory. A failed run removes what it created.

The later steps use `$SNAP_DIR`. In a new shell, set it to the existing directory; do
not run the `date` line again. Delete `$SNAP_DIR` when the evaluation is done: the
snapshot holds agent IDs, session IDs and the full query history.

`snapshot --out` refuses anything that exists at the `--out` path, also a link. It also
refuses a directory that holds a `unimatrix.db` (a project's data directory) or an entry
named `vector`, because the `vector/` files could replace the index of a project or of
another snapshot, and a project's `vector` that is a link to the directory it would
create. Choose a new path then; do not delete the existing `vector`, which may be a live
index.

The directory of `--out` needs free space for one full copy: the database, its WAL and the
index files. If there is less, or the space cannot be determined, the command refuses
before it copies anything. Free some space, or choose a directory on another disk.

An unusable index does not fail the snapshot: the command writes an empty `vector/` and
a warning. A partly searchable index is copied with a warning that gives the counts.
Links in the index are still refused. On a server project, `snapshot --slug <slug>` writes to
`$HOME/archive/<slug>/<UTC-timestamp>/` instead, prints that path, and `--dry-run` shows
the plan first. Its index limits are in [client-setup](../client-setup.md#snapshots-of-a-project).

**Flags:**

| Flag | Required | Description |
|---|---|---|
| `--out <path>` | Yes | Destination file. Must not resolve to the active DB path. |
| `--project-dir <path>` | No | Override project directory (default: standard discovery). |

**Snapshot sensitivity warning:** Snapshots contain the full agent interaction
history including query text, retrieved entries, confidence scores, and session
identifiers. Do not commit snapshots to the repository. Store them in a scratch
directory outside the workspace.

**Guard:** The command resolves `--out` via `canonicalize()` and refuses with a
non-zero exit code if the resolved path matches the active database path — including
through symlinks. This prevents accidental self-overwrite of the live database.

---

## Step 2 — Extract eval scenarios

Mine the `query_log` table from the snapshot to produce JSONL eval scenarios.
Each scenario is one real query from a previous agent session, with its actual
retrieved results recorded as soft ground truth.

```bash
unimatrix eval scenarios \
  --db "$SNAP_DIR/snap.db" \
  --out "$SNAP_DIR/scenarios.jsonl"
```

**Flags:**

| Flag | Required | Default | Description |
|---|---|---|---|
| `--db <path>` | Yes | — | Snapshot SQLite file (read-only). |
| `--out <path>` | Yes | — | Output JSONL file. |
| `--limit <N>` | No | (all) | Maximum number of scenarios to emit. |

> **Note:** `--retrieval-mode` (filter by mcp/uds source) is planned but not
> yet implemented. See [#326](https://github.com/dug-21/unimatrix/issues/326).
> All query_log entries are emitted regardless of transport source.

**Paired-snapshot requirement:** The scenarios file and the snapshot DB used for `eval run`
must originate from the same DB state. `build_scenarios.py` writes a `scenarios_meta.json`
sidecar alongside `scenarios.jsonl` recording the source DB hash. `run_eval.py` validates
this hash at run time and exits non-zero if the snapshot has drifted.

Do not generate scenarios from one DB state and run eval against a fresh snapshot — the
soft ground truth will reflect the old KB state, and MRR will measure KB drift, not
retrieval quality. This was the root cause of the spurious MRR 0.2732 vs 0.2875
comparison in GH #500.

**Output format** (one JSON object per line):

```jsonc
{
  "id": "q-a1b2c3d4",
  "query": "what is the confidence scoring formula",
  "context": {
    "agent_id": "uni-rust-dev",
    "feature_cycle": "crt-022",
    "session_id": "sess-abc123",
    "retrieval_mode": "flexible",
    "phase": "delivery"         // populated from query_log.phase; absent when null
  },
  "baseline": {
    "entry_ids": [42, 17, 103],
    "scores": [0.94, 0.87, 0.81]
  },
  "source": "mcp",
  "expected": null          // null for query-log-sourced scenarios
}
```

The `baseline` field records the actual results the current production system
returned for this query. It serves as soft ground truth for P@K and MRR when
`expected` is null. If you have domain knowledge about what the correct results
should be, write [hand-authored scenarios](#hand-authored-scenarios) and set
`expected` to a list of entry IDs instead.

**Note on schema:** The `agent_id` and `feature_cycle` fields in `context` are
populated from `session_id` as a proxy — the `query_log` table does not store these
fields directly. They are informational only.

**`context.phase`**: The workflow phase of the session that issued this query.
Populated from `query_log.phase`, which is set by `context_cycle` at session start.
Phase is populated only for MCP-sourced sessions that called `context_cycle`. Rows
inserted via the UDS transport, and all rows predating col-028 (GH #403), have
`phase = NULL`.

Phase is present in the JSONL only when the source `query_log` row has a non-null
value — null-phase records omit the key entirely. Consumers should use
`#[serde(default)]` to tolerate absent keys.

**Known phase vocabulary (snapshot at nan-009, not a fixed allowlist):**
`"design"`, `"delivery"`, `"bugfix"`. Session types introduced after nan-009
will produce new phase values in the per-phase report automatically, without a
harness code change. If historical rows need relabeling (e.g., a session type
was renamed), apply a `query_log` data migration:

    UPDATE query_log SET phase = 'new-name' WHERE phase = 'old-name';

No schema change is needed — `phase` is free-form TEXT.

**Corpus note:** An `eval scenarios` run against a pre-col-028 snapshot or a
UDS-only corpus will produce no `phase` keys in the JSONL output, and `eval report`
will omit section 6.

---

## Step 3 — Run the evaluation

Replay the scenarios in-process through one or more configuration profile TOMLs.
Each profile represents a different configuration of the retrieval stack (different
model, different confidence weights, etc.). One of the profiles should be the
**baseline** (empty TOML = compiled defaults). The rest are candidates.

```bash
unimatrix eval run \
  --db       "$SNAP_DIR/snap.db" \
  --scenarios "$SNAP_DIR/scenarios.jsonl" \
  --configs  $HOME/unimatrix-eval/baseline.toml,$HOME/unimatrix-eval/candidate.toml \
  --out      "$SNAP_DIR/results/" \
  --k        5
```

This produces one JSON result file per scenario in `--out`, named by scenario ID,
plus a `profile-meta.json` sidecar in the same directory.

**Flags:**

| Flag | Required | Default | Description |
|---|---|---|---|
| `--db <path>` | Yes | — | Snapshot file. Must not be the live DB. |
| `--scenarios <path>` | Yes | — | JSONL file from `eval scenarios`. |
| `--configs <paths>` | Yes | — | Comma-separated profile TOML paths. First = baseline. |
| `--out <dir>` | Yes | — | Output directory for result JSON files. |
| `--k <N>` | No | `5` | K for P@K (precision at K). |

**What happens internally:**

1. For each profile, an `EvalServiceLayer` is constructed from the snapshot — a
   read-only in-process search stack with the profile's configuration applied. The
   analytics write queue is suppressed; no writes reach the snapshot or the live DB.
2. Each scenario is replayed: the query is re-run against the snapshot's vector
   index with the profile's ranking weights. Results, scores, and latency are
   recorded.
3. Per scenario, the following metrics are computed across profiles:
   - **P@K** — how many of the top K results match ground truth
   - **MRR** — mean reciprocal rank of the first correct result
   - **Kendall tau** — rank correlation between baseline and candidate result lists
   - **MRR delta** and **P@K delta** relative to baseline
   - **Latency overhead** in milliseconds

**Result JSON format** (one file per scenario):

```jsonc
{
  "scenario_id": "q-a1b2c3d4",
  "query": "what is the confidence scoring formula",
  "phase": "delivery",          // copied from context.phase; null when unset
  "profiles": {
    "baseline": {
      "entries": [/* ScoredEntry list — each entry has a "category" field */],
      "latency_ms": 12,
      "p_at_k": 0.8,
      "mrr": 0.92,
      "cc_at_k": 0.71,   // fraction of configured_categories covered in top-k
      "icd": 1.3219      // raw Shannon entropy of category distribution
    },
    "nli-candidate": {
      "entries": [/* ScoredEntry list */],
      "latency_ms": 38,
      "p_at_k": 0.9,
      "mrr": 0.95,
      "cc_at_k": 0.86,
      "icd": 1.5041
    }
  },
  "comparison": {
    "kendall_tau": 0.87,
    "mrr_delta": 0.03,
    "p_at_k_delta": 0.10,
    "latency_overhead_ms": 26,
    "cc_at_k_delta": 0.15,   // candidate.cc_at_k - baseline.cc_at_k
    "icd_delta": 0.1822,     // candidate.icd - baseline.icd
    "rank_changes": [
      { "entry_id": 103, "from_rank": 3, "to_rank": 1 }
    ]
  }
}
```

**`phase`**: The workflow phase of the originating session, copied from
`context.phase`. Always present as either a phase string (e.g., `"delivery"`) or
`null` — the key is never absent from result JSON files produced by `eval run`.

**Guard:** `eval run` applies the same live-DB path guard as `snapshot`. If `--db`
resolves to the active daemon's database path (checked via `canonicalize()`), the
command refuses with a non-zero exit code before opening any pool.

**`profile-meta.json` sidecar:** After the eval loop completes, `eval run` writes
`<--out>/profile-meta.json`. This file records the distribution-change configuration
of each profile so `eval report` can dispatch Section 5 rendering correctly:

```jsonc
{
  "version": 1,
  "profiles": {
    "baseline":      { "distribution_change": false, "distribution_targets": null },
    "ppr-candidate": {
      "distribution_change": true,
      "distribution_targets": { "cc_at_k_min": 0.60, "icd_min": 1.20, "mrr_floor": 0.35 }
    }
  }
}
```

`eval report` reads this file to decide whether to render the Zero-Regression Check
or the Distribution Gate for each profile. If the sidecar is absent, `eval report`
treats all profiles as zero-regression (backward-compatible with pre-nan-010 result
directories). If the sidecar is present but malformed, `eval report` exits non-zero
with the message: `profile-meta.json is malformed — re-run eval to regenerate`.

**Memory note:** One `VectorIndex` instance is constructed per profile. For
snapshots with large entry counts, running many profiles simultaneously will increase
memory proportionally. The documented ceiling is 2 profiles × 50k entries ≤ 8 GB RAM.

---

## Step 4 — Generate the report

Aggregate the per-scenario result files into a human-readable Markdown report.

```bash
unimatrix eval report \
  --results   "$SNAP_DIR/results/" \
  --out       "$SNAP_DIR/report.md" \
  --scenarios "$SNAP_DIR/scenarios.jsonl"   # optional: annotates queries with text
```

**Flags:**

| Flag | Required | Description |
|---|---|---|
| `--results <dir>` | Yes | Directory containing per-scenario JSON files from `eval run`. |
| `--out <path>` | Yes | Output Markdown file. |
| `--scenarios <path>` | No | JSONL file; used to annotate queries in ranking tables. |

The report exits 0 regardless of the regression count. It is a human-reviewed
artifact — there is no automated pass/fail gate.

---

## Step 5 — Record the baseline

After every eval run, append a single JSON line to
`product/test/eval-baselines/log.jsonl`. This log is the persistent record of
platform retrieval quality over time — it is the only way to know whether a
future change improved or regressed the platform.

```bash
echo '{"date":"'$(date +%Y-%m-%d)'","scenarios":1528,"p_at_k":0.3256,"mrr":0.4466,"avg_latency_ms":7.2,"cc_at_k":0.2636,"icd":0.5244,"feature_cycle":"my-feature","snapshot_hash":"<12 chars>","scenarios_date":"<ISO date>","note":"short description"}' \
  >> product/test/eval-baselines/log.jsonl
```

Also store the run as a Unimatrix outcome entry so agents have semantic access
to the measurements during future design sessions:

```
context_store(
  topic="eval-baseline",
  category="outcome",
  title="Eval Baseline YYYY-MM-DD — P@5: X.XXXX, MRR: X.XXXX",
  tags=["type:process", "eval", "baseline", "retrieval-quality"],
  feature_cycle="<feature>",
  content="Scenarios: N | P@5: X | MRR: X | Avg latency: Xms | <note>"
)
```

See `product/test/eval-baselines/README.md` for the full field spec.

---

## Writing profile TOMLs

A profile TOML is a named, partial `UnimatrixConfig`. Missing sections fall back
to compiled defaults. The baseline is an empty TOML with only a `[profile]` section.

**Baseline (empty, uses compiled defaults):**

```toml
[profile]
name = "baseline"
description = "Production compiled defaults"
```

**Candidate — confidence weight adjustment:**

```toml
[profile]
name = "higher-freshness"
description = "Increase freshness weight, reduce base weight"

[confidence.weights]
base  = 0.12   # was 0.18
usage = 0.16
fresh = 0.26   # was 0.20
help  = 0.12
corr  = 0.14
trust = 0.12
# Sum must equal 0.92 ± 1e-9. Any other sum is rejected at profile load.
```

Caveat: `eval run` does not currently apply `[confidence.weights]`, so this candidate shows no difference from baseline; see #1200.

**Weight sum invariant:** All six weight fields (`base`, `usage`, `fresh`, `help`,
`corr`, `trust`) must be present and must sum to exactly `0.92 ± 1e-9`. A missing
field or incorrect sum causes `eval run` to fail at profile construction with a
user-readable error naming the expected and actual sums.

**Candidate — distribution change (PPR/re-ranking):**

When a change is expected to shift the result distribution rather than preserve
it (e.g., Personalized PageRank, phase-conditioned re-ranking), declare
`distribution_change = true` and supply explicit thresholds under
`[profile.distribution_targets]`:

```toml
[profile]
name = "ppr-candidate"
description = "PPR re-ranking — intentional distribution shift"
distribution_change = true

[profile.distribution_targets]
cc_at_k_min = 0.60   # mean(cc_at_k) must reach or exceed this
icd_min     = 1.20   # mean(icd) must reach or exceed this
mrr_floor   = 0.35   # mean(mrr) must not fall below this (veto)
```

All three target fields are required when `distribution_change = true`; `eval run`
fails at parse time naming the missing field if any are absent. The baseline profile
(`name = "baseline"`) must NOT declare `distribution_change = true` — that also
causes a parse failure at startup.

When `distribution_change = false` (the default, applies when the key is absent),
the standard zero-regression check applies for that profile. Multiple non-baseline
profiles in a single run can mix zero-regression and distribution-change profiles —
each is dispatched independently.

**Candidate — penalty steepness sweep (`[graph_penalty]`):**

The crt-014 topology-penalty constants are exposed as per-profile levers, so a
profile can sweep penalty steepness. An omitted field (or an omitted section)
resolves to its engine `const` default, reproducing current behavior bit-for-bit.

```toml
[profile]
name = "steeper-clean-replacement"
description = "Sweep clean_replacement harsher"

[graph_penalty]
clean_replacement = 0.25   # was 0.40 (default); the rest omitted -> engine consts
# multiplier = 0.5         # optional one-knob overlay scaling the 5 severities
```

This section is **eval/measurement-only** — it is **not** license to re-tune
deployed defaults (ASS-037 is the formula authority). Out-of-range values abort
config load with `ConfigError::GraphPenaltyFieldOutOfRange`. `clean_replacement`
is an **amplified knob** (it moves both the depth-1 base penalty and the depth-≥2
clamp ceiling together), and the `multiplier` has a documented "deliberate
set-to-default is ambiguous" caveat. See the
[config-knob reference](./eval-config-knobs.md) for every lever's meaning, range,
default, and effect.

**Future: inference overrides** (`[inference]` section) will be used for NLI/GGUF
model path configuration when those features land (W1-4, W2-4). The section is
accepted now but has no effect until the model integration is wired.

---

## Reading the report

The report contains up to seven sections. Section 6 is present only when at least
one scenario result has a non-null phase value:

### 1. Summary

Aggregate P@K, MRR, average latency, and rank change rate per profile, with delta
columns relative to the baseline. A candidate with positive MRR delta and P@K delta
is an improvement.

### 2. Notable Ranking Changes

Queries where result order changed most significantly (sorted by Kendall tau drop).
Each entry shows a side-by-side rank table: baseline result list vs. candidate
result list. This section answers "what specifically changed for each query?"

### 3. Latency Distribution

Percentile table of `latency_ms` per profile. Latency overhead in the candidate
relative to baseline appears here. Acceptable overhead is workload-dependent, but
> 50ms average is worth investigating before shipping.

### 4. Entry-Level Analysis

Which entries gained or lost rank most across all scenarios. The most consistently
promoted entries are the ones the candidate profile believes are more relevant.
The most consistently demoted entries are the ones it believes are less relevant.
Cross-reference against your domain knowledge.

### 5. Zero-Regression Check / Distribution Gate

Section 5 rendering depends on the `profile-meta.json` sidecar written by `eval run`.
Each non-baseline profile is dispatched independently — a single run can mix both
modes when multiple candidate profiles are present.

**Zero-Regression Check** (default, `distribution_change = false` or absent sidecar):

A list of all scenarios where the candidate profile has lower MRR **or** lower P@K
than the baseline. A scenario appears if *either* metric regresses — not both. When
the list is empty, the report prints:

```
No regressions detected.
```

If regressions exist, review each before deciding to ship. A regression in a
low-value scenario (e.g., a one-off query with an unusual phrasing) is different
from a regression in a high-frequency scenario. The harness surfaces the data;
the human decides.

**Distribution Gate** (`distribution_change = true` in the profile):

Replaces the zero-regression check for that profile. Applied when the change is
expected to shift result distribution (e.g., PPR, phase-conditioned re-ranking),
making a regression-based comparison against the old distribution meaningless.

The gate evaluates two independent criteria:

- **Diversity targets**: `mean(cc_at_k) ≥ cc_at_k_min` AND `mean(icd) ≥ icd_min`
  — asserts the new distribution meets the intended diversity floor.
- **MRR floor (veto)**: `mean(mrr) ≥ mrr_floor` — asserts ranking quality did not
  collapse under the distribution shift. Evaluated independently of diversity.

Four distinct outcomes are reported with distinguishable messages:

| Outcome | Meaning |
|---------|---------|
| All passed | Both diversity targets and MRR floor met. |
| Diversity failed only | `cc_at_k` or `icd` below threshold; MRR floor met. |
| MRR floor only | Diversity met but ranking floor breached. |
| Both failed | Neither diversity nor MRR floor passed. |

**Exit code:** `eval report` always exits 0 when the Distribution Gate fails —
gate failure appears in the report body only. `eval report` exits non-zero only
for I/O errors and corrupt sidecars.

**Section heading:** With one non-baseline candidate, the section is titled
`## 5. Distribution Gate` or `## 5. Zero-Regression Check` as appropriate.
With multiple non-baseline candidates, the parent heading is
`## 5. Distribution Gate / Zero-Regression Check` with per-profile sub-sections
`### 5.1 ...`, `### 5.2 ...`.

### 6. Phase-Stratified Metrics

Aggregate metrics broken down by workflow phase. Each row represents all scenarios
that originated from sessions in that phase.

| Phase | Count | P@K | MRR | CC@k | ICD |
|-------|-------|-----|-----|------|-----|
| bugfix | 312 | 0.2813 | 0.3920 | 0.2244 | 0.4831 |
| delivery | 1,847 | 0.3102 | 0.4271 | 0.2688 | 0.5311 |
| design | 741 | 0.2944 | 0.4055 | 0.2501 | 0.4990 |
| (unset) | 407 | 0.3219 | 0.4418 | 0.2744 | 0.5102 |

_(The table above is a sample — your actual values will differ.)_

Phase values are sorted alphabetically. The `(unset)` bucket groups all scenarios
whose source `query_log` row had `phase = NULL` — this includes UDS-sourced queries
and all pre-col-028 sessions.

**This section is omitted entirely when no results have a non-null phase.** If you
run `eval report` against a corpus built entirely from UDS-only sessions or
pre-col-028 snapshots, section 6 will not appear and the numbering skips directly
from section 5 to section 7. This is expected behavior, not a bug.

Metrics in this section are computed from the **baseline profile only**. Phase
stratification answers "how does retrieval quality differ by workflow phase on the
baseline pipeline?" — not "which profile performs better per phase." A per-phase
x profile cross-product view is deferred to a future iteration.

### 7. Distribution Analysis

Per-profile CC@k and ICD range table, plus top-5 improvement/degradation rows
when two profiles are compared. This section is informational only — `eval report`
always exits 0 regardless of the values here. Use it to detect distribution shifts
caused by features such as PPR, Contradicts suppression, or phase-conditioned
retrieval that would not be visible from P@K and MRR alone.

This section is omitted for single-profile runs (no candidate to compare against).

---

## Understanding the metrics

The report summary table contains measurements per profile:

**P@K — Precision at K**

Of the top K results returned for a query, how many were relevant? A score of
`0.33` with `k=5` means roughly 1–2 of the 5 results were on-target. Relevance
is defined by what the production system previously returned for the same query
(soft ground truth) unless you use hand-authored scenarios with hard labels.

**MRR — Mean Reciprocal Rank**

Where does the first correct result appear? If the best result is rank 1 the
score is 1.0; rank 2 → 0.5; rank 3 → 0.33. MRR averages this across all
scenarios. An MRR of `0.45` means the first relevant result lands at roughly
rank 2.2 on average.

**Reading P@K and MRR together:** MRR higher than P@K is the normal, healthy
pattern. It means the system surfaces one strong result near the top but fills
the remaining slots with noise. Agents rely most heavily on the top result, so
MRR is the more important number for day-to-day quality.

**CC@k — Category Coverage at K**

Fraction of configured categories represented by at least one entry in the top-k
results.

```
CC@k = |{cat : ∃ entry ∈ top-k, cat ∈ results ∩ configured_categories}|
       ─────────────────────────────────────────────────────────────────
                          |configured_categories|
```

Range: `[0.0, 1.0]`.

- `1.0` — every configured category appeared at least once in the top-k results.
- `0.2` — only 1 of 5 configured categories appeared in the top-k results.

Target: **CC@5 ≥ 0.7** before promoting PPR or phase-conditioned features to
production. The denominator is always `|configured_categories|` from the profile
TOML — never the number of categories observed in the result set. This caps
CC@k at 1.0 naturally (intersection semantics).

**ICD — Intra-query Category Diversity**

Raw Shannon entropy (natural log) over the category distribution in the top-k
results.

```
ICD = -Σ p(cat) * ln(p(cat))    where p(cat) = count(cat) / total entries
```

Range: `[0.0, ln(n_distinct_categories_in_result)]`.

- High ICD — diverse results spanning many categories.
- ICD = 0 — all results are from a single category.

**Comparability caveat:** ICD is raw entropy (not normalized), so it is not
directly comparable across profiles with different numbers of configured
categories. The report annotates ICD column headers with `ICD (max=ln(n))` to
make this visible. When comparing runs, ensure both profiles used the same
category count.

**Current platform baseline (2026-03-26):**

| Metric | Value |
|--------|-------|
| Scenarios | 3,307 |
| P@5 | 0.3058 |
| MRR | 0.4181 |
| Avg latency | 8.7ms |
| CC@5 | 0.2636 |
| ICD | 0.5244 |

These numbers are only meaningful relative to future changes. A candidate that
moves MRR from 0.42 → 0.52 is a demonstrated improvement. One that drops it
to 0.38 is a regression you should catch before shipping.

---

## Hand-authored scenarios

Query-log scenarios use the actual retrieved results as soft ground truth. For
cases where you know the correct answers, write hand-authored scenarios:

```jsonc
{
  "id": "manual-001",
  "query": "confidence scoring formula",
  "context": {
    "agent_id": "human",
    "feature_cycle": "w1-4",
    "session_id": "manual",
    "retrieval_mode": "flexible"
  },
  "baseline": null,
  "source": "mcp",
  "expected": [42, 17, 103]   // hard labels — these are the correct entry IDs
}
```

With `expected` set, P@K and MRR are computed against the hard labels. When
`expected` is null (query-log-sourced), they are computed against
`baseline.entry_ids`. Mix both types freely in the same JSONL file.

---

## Live-path clients (D5/D6)

For changes that affect live-daemon behavior (hook processing, observation pipeline,
MCP tool responses), use the Python clients in
`product/test/infra-001/harness/`.

### UnimatrixUdsClient — MCP over UDS (D5)

Connects to the daemon's MCP socket (`~/.unimatrix/<hash>/unimatrix-mcp.sock`)
and exposes the same 12 typed `context_*` methods as `UnimatrixClient`.

```python
from harness.uds_client import UnimatrixUdsClient
from pathlib import Path

mcp_sock = Path.home() / ".unimatrix" / "<project-hash>" / "unimatrix-mcp.sock"

with UnimatrixUdsClient(mcp_sock) as client:
    results = client.context_search(
        query="confidence scoring",
        k=5,
        agent_id="eval-harness",
    )
    print(results)
```

**Wire framing:** Newline-delimited JSON (identical to stdio MCP transport). No
length prefix. Do not use this client with the hook socket — they use different
framing.

**Path limit:** Socket paths may not exceed 103 bytes (OS `AF_UNIX` limit). The
client validates this at construction and raises `ValueError` before connecting.

### UnimatrixHookClient — hook IPC (D6)

Connects to the daemon's hook socket (`~/.unimatrix/<hash>/unimatrix.sock`)
and sends synthetic `HookRequest` messages using the 4-byte big-endian length
prefix + JSON wire protocol.

```python
from harness.hook_client import UnimatrixHookClient
from pathlib import Path
import uuid

hook_sock = Path.home() / ".unimatrix" / "<project-hash>" / "unimatrix.sock"

client = UnimatrixHookClient(hook_sock)
client.connect()
try:
    # Verify the hook socket is alive
    pong = client.ping()
    assert pong.type == "Pong"

    # Simulate a session lifecycle
    sid = str(uuid.uuid4())
    client.session_start(sid, feature_cycle="w1-4", agent_role="uni-rust-dev")
    client.pre_tool_use(sid, tool="Edit", input={"file": "src/lib.rs"})
    client.post_tool_use(sid, tool="Edit", response_size=512, response_snippet="ok")
    client.session_stop(sid, outcome="success")
finally:
    client.disconnect()
```

**Wire framing:** 4-byte big-endian length prefix + JSON body. This is different
from the MCP UDS framing. Do not use this client with the MCP socket.

**Payload limit:** Payloads exceeding 1 MiB (1,048,576 bytes) raise `ValueError`
before any bytes are sent to the socket. The client remains usable after the error.

### Finding the socket paths

The project hash is derived from the project directory. To find the correct paths:

```bash
# Shows active socket paths for the current project
unimatrix status
```

Or locate them directly:

```bash
ls ~/.unimatrix/*/unimatrix.sock       # hook sockets
ls ~/.unimatrix/*/unimatrix-mcp.sock  # MCP UDS sockets
```

### Test suites

Two test suites exercise the clients against a live daemon:

```bash
cd product/test/infra-001

# D5: MCP UDS framing, tool parity, context manager protocol
python -m pytest tests/test_eval_uds.py -v -m integration

# D6: hook framing, session lifecycle, payload limits
python -m pytest tests/test_eval_hooks.py -v -m integration
```

These require a running daemon (`daemon_server` pytest fixture). Run them in the
integration test environment, not in offline CI.

---

## Safety constraints

| Constraint | Description |
|---|---|
| Never commit snapshots | Snapshots contain full agent interaction history. Treat them as sensitive data. |
| Never pass the live DB to `eval run` | The live-DB path guard (FR-44) catches this. If it fires, you are pointing at the wrong `--db` path. |
| `eval report` exits 0 on gate failures | Do not use the exit code as a CI gate. Zero-Regression and Distribution Gate failures appear in the report body only. `eval report` exits non-zero only for I/O errors and corrupt `profile-meta.json`. |
| UDS ≠ hook socket | `UnimatrixUdsClient` and `UnimatrixHookClient` use different framing and different sockets. Connecting to the wrong one produces framing errors, not a clean error message. |
| Weight sum = 0.92 | All six `[confidence.weights]` fields must sum to exactly 0.92 ± 1e-9. |
| `cargo install` for production binary | `cargo build --release` writes to `target/release/` and does NOT update the running daemon. Use `cargo install --locked --path crates/unimatrix-server` to replace the installed binary. Run before deploying a new build; kill the running daemon first. |

---

## Full example walkthrough

```bash
# 0. Build (if needed)
#
# To verify the build or run tests:
#   cargo build --release -p unimatrix-server   -- writes to target/release/, does NOT update the running daemon
#
# To update the installed/running MCP server binary:
#   cargo install --locked --path crates/unimatrix-server -- replaces the binary in $CARGO_HOME/bin/
#   Kill the running daemon before installing; it will not auto-restart.
#
cargo build --release --workspace

# 1. Snapshot — take a copy while the daemon is running normally
# A new directory for each snapshot: its index is stored next to it in vector/.
SNAP_DIR=$HOME/unimatrix-eval/$(date +%Y%m%d-%H%M%S)
mkdir -p -m 700 "$HOME/unimatrix-eval" && mkdir -m 700 "$SNAP_DIR" &&
  unimatrix snapshot --out "$SNAP_DIR/snap.db"
  # Delete "$SNAP_DIR" when the evaluation is done: it holds sensitive data.

# 2. Extract scenarios from query_log
unimatrix eval scenarios \
  --db "$SNAP_DIR/snap.db" \
  --out "$SNAP_DIR/scenarios.jsonl"

# Check how many you got
wc -l "$SNAP_DIR/scenarios.jsonl"

# 3. Write your profile TOMLs (see "Writing profile TOMLs" above)
#    $HOME/unimatrix-eval/baseline.toml     -- empty, compiled defaults
#    $HOME/unimatrix-eval/candidate.toml    -- your proposed change

# 4. Run evaluation
unimatrix eval run \
  --db        "$SNAP_DIR/snap.db" \
  --scenarios "$SNAP_DIR/scenarios.jsonl" \
  --configs   $HOME/unimatrix-eval/baseline.toml,$HOME/unimatrix-eval/candidate.toml \
  --out       "$SNAP_DIR/results/" \
  --k         5

# 5. Generate report
unimatrix eval report \
  --results   "$SNAP_DIR/results/" \
  --scenarios "$SNAP_DIR/scenarios.jsonl" \
  --out       "$SNAP_DIR/report.md"

# 6. Review the report — focus on section 5 (Zero-Regression Check or Distribution Gate)
#    Section 5 renders as Distribution Gate when the candidate profile declares distribution_change = true.
#    Section 6 (Phase-Stratified Metrics) is present when your corpus has phase data.
#    Section 7 (Distribution Analysis) shows CC@k and ICD distributions.
cat "$SNAP_DIR/report.md"

# 7. Record the baseline (always — even for baseline-only runs)
echo '{"date":"'$(date +%Y-%m-%d)'","scenarios":<N>,"p_at_k":<value>,"mrr":<value>,"avg_latency_ms":<value>,"cc_at_k":<value>,"icd":<value>,"feature_cycle":"<feature>","snapshot_hash":"<12 chars>","scenarios_date":"<ISO date>","note":"<short description>"}' \
  >> product/test/eval-baselines/log.jsonl
```
