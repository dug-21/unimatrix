'use strict';
// t1-runs (nan-031 C4): pure run and job readers shared by the T1 scripts. No process calls.

// Name of the main branch. A constant (ADR-010 #6105): never read from the environment.
// change-base.sh holds the bash copy.
const T1_MAIN = 'canary/nan-033-main';

const RUNNING = new Set(['in_progress', 'queued', 'waiting', 'pending', 'requested']);
const JOB_RE = /^t1 \/ ([a-z0-9-]+)(?: \(os=([^,]+), node=([^)]+)\))?$/;
const BLOCKING_MODES = new Set(['scope', 'gating', 'warn']);
const SHA_RE = /^[0-9a-f]{40}$/;
const VERDICT = 't1-verdict';
const CARRY_KEYS = 'attempt,decided_attempt,run_id,sha';
const MAX_CARRY = 1000;

// Pure: choose the run to cite. Returns {blockers, run, others}.
function select(runs, head) {
  const mine = (runs || []).filter((r) => r.headSha === head);
  if (!mine.length) {
    return { blockers: [`no T1 run on HEAD ${head} (push the branch; 'will run on PR' is not evidence)`], others: [] };
  }
  const running = mine.filter((r) => RUNNING.has(r.status));
  if (running.length) {
    return { blockers: [`T1 still running on HEAD (run ${running.map((r) => r.databaseId).join(',')})`], others: [] };
  }
  const sorted = [...mine].sort((a, b) => String(b.createdAt).localeCompare(String(a.createdAt)));
  const [run, ...others] = sorted;
  const blockers = [];
  if (run.conclusion !== 'success') blockers.push(`newest T1 run ${run.databaseId} on HEAD concluded ${run.conclusion || 'none'}`);
  return { blockers, run, others };
}

// Registry id of a job name, also when a skipped job's matrix was never expanded. Else null.
function jobId(name) {
  const m = /^t1 \/ ([a-z0-9-]+)(?: \(.*\))?$/.exec(String(name));
  return m ? m[1] : null;
}

const cellKey = (id, os, node) => `${id}|${os}|${node === null || node === undefined ? 'null' : node}`;

// Pure: map run jobs onto registry cells. Returns {blockers, rows}.
function classifyJobs(jobs, registry) {
  const blockers = [];
  const rows = [];
  const byId = new Map(registry.jobs.map((j) => [j.id, j]));
  const seen = new Map();
  const unexpanded = new Set();
  for (const job of jobs || []) {
    const name = String(job.name || '');
    if (!name.startsWith('t1 / ')) continue;
    const m = JOB_RE.exec(name);
    const matrix = byId.get(jobId(name));
    if (job.conclusion === 'skipped' && matrix && matrix.cells.length > 1
      && !(m && matrix.cells.some((c) => cellKey(matrix.id, c.os, c.node) === cellKey(matrix.id, m[2], m[3])))) {
      if (!unexpanded.has(matrix.id)) {
        unexpanded.add(matrix.id);
        blockers.push(`${matrix.id} skipped (matrix not expanded)`);
        rows.push({ name: `t1 / ${matrix.id}`, mode: matrix.mode, status: job.status, conclusion: job.conclusion });
      }
      continue;
    }
    const reg = m && byId.get(m[1]);
    if (!reg) {
      blockers.push(`unmapped job ${name}`);
      continue;
    }
    let os = m[2];
    let node = m[3];
    if (os === undefined) {
      if (reg.cells.length !== 1) {
        blockers.push(`unmapped job ${name} (registry has ${reg.cells.length} cells)`);
        continue;
      }
      os = reg.cells[0].os;
      node = reg.cells[0].node;
    }
    const key = cellKey(reg.id, os, node);
    if (!seen.has(key)) seen.set(key, []);
    seen.get(key).push(job);
    rows.push({ name, mode: reg.mode, status: job.status, conclusion: job.conclusion || '' });
  }
  for (const reg of registry.jobs) {
    for (const c of reg.cells) {
      const key = cellKey(reg.id, c.os, c.node);
      const hits = seen.get(key) || [];
      const label = `${reg.id} (os=${c.os}, node=${c.node})`;
      if (hits.length === 0) {
        if (!unexpanded.has(reg.id)) blockers.push(`missing cell ${label}`);
      }
      else if (hits.length > 1) blockers.push(`duplicate cell ${label}`);
      else if (BLOCKING_MODES.has(reg.mode) && hits[0].conclusion !== 'success') {
        blockers.push(`${hits[0].name} ${hits[0].conclusion || hits[0].status}`);
      }
    }
  }
  for (const key of seen.keys()) {
    const [id, os, node] = key.split('|');
    const reg = byId.get(id);
    if (!reg.cells.some((c) => cellKey(id, c.os, c.node) === key)) blockers.push(`unmapped job ${id} (os=${os}, node=${node})`);
  }
  return { blockers, rows };
}

// Pure: 'scope-skip' only if the jobs prove that no gate ran on a non-code change; 'full' only if every
// gating and warn cell ran once and succeeded; anything else is 'incomplete'.
function runKind(jobs, registry) {
  const byId = new Map();
  let unknown = false;
  for (const job of (jobs || []).filter((j) => String(j.name).startsWith('t1 / '))) {
    const id = jobId(job.name);
    if (!registry.jobs.some((j) => j.id === id)) unknown = true;
    if (!byId.has(id)) byId.set(id, []);
    byId.get(id).push(job);
  }
  const of = (id) => byId.get(id) || [];
  const all = (list, conclusion) => list.length > 0 && list.every((j) => j.conclusion === conclusion);
  const once = (id) => of(id).length === 1 && all(of(id), 'success');
  const scopeIds = registry.jobs.filter((j) => j.mode === 'scope').map((j) => j.id);
  const others = registry.jobs.filter((j) => j.mode !== 'scope' && j.id !== VERDICT);

  if (!once(VERDICT)) return 'incomplete';
  if (!unknown && scopeIds.length === 1 && once(scopeIds[0]) && others.every((j) => all(of(j.id), 'skipped'))) return 'scope-skip';

  // Runs from before the scope gate have no scope job and may have jobs the registry no longer lists.
  if (!scopeIds.every((id) => of(id).length === 0 || once(id))) return 'incomplete';
  const cellRan = (reg, c) => {
    const hits = of(reg.id).filter((job) => {
      const m = JOB_RE.exec(job.name);
      if (!m) return false;
      return m[2] === undefined ? reg.cells.length === 1 : cellKey(reg.id, m[2], m[3]) === cellKey(reg.id, c.os, c.node);
    });
    return hits.length === 1 && hits[0].conclusion === 'success';
  };
  const required = others.filter((j) => BLOCKING_MODES.has(j.mode));
  return required.every((reg) => reg.cells.every((c) => cellRan(reg, c))) ? 'full' : 'incomplete';
}

// Ids of the gate jobs: gating and warn, without the verdict.
function gateIds(registry) {
  return registry.jobs.filter((j) => (j.mode === 'gating' || j.mode === 'warn') && j.id !== VERDICT).map((j) => j.id);
}

// Pure: the validated source a shortened run names, {run_id, attempt, sha, decided_attempt}, or null.
// Takes JSON text or an object; both are untrusted.
function parseCarry(value) {
  let c = value;
  if (typeof c === 'string') {
    if (c.length > MAX_CARRY) return null;
    try {
      c = JSON.parse(c);
    } catch (_) {
      return null;
    }
  }
  if (c === null || typeof c !== 'object' || Array.isArray(c) || Object.keys(c).sort().join() !== CARRY_KEYS) return null;
  if (![c.run_id, c.attempt, c.decided_attempt].every((n) => Number.isSafeInteger(n) && n >= 1)) return null;
  if (typeof c.sha !== 'string' || !SHA_RE.test(c.sha)) return null;
  return { run_id: c.run_id, attempt: c.attempt, sha: c.sha, decided_attempt: c.decided_attempt };
}

// Pure: does t1-gates.json `g` belong to `run` (a `gh run list` row) and agree with `kind`?
// On a pull_request run its sha is the merge commit, which can never equal the head (D-047). The
// exception follows the event GitHub reports for the run.
function manifestAgrees(g, run, kind) {
  if (!g || typeof g !== 'object' || g.version !== 2) return false;
  if (g.outcome !== kind || String(g.run_id) !== String(run.databaseId)) return false;
  if (typeof g.sha !== 'string' || !SHA_RE.test(g.sha)) return false;
  if (run.event === 'pull_request' ? g.event !== 'pull_request' : g.sha !== run.headSha) return false;
  const scope = g.scope || {};
  if (scope.result !== 'success') return false;
  const base = typeof scope.base === 'string' && SHA_RE.test(scope.base);
  if (kind === 'carried') {
    return run.event === 'push' && g.event === 'push' && scope.code === 'carried' && base
      && Number.isSafeInteger(g.run_attempt) && g.run_attempt >= 1 && parseCarry(g.carry) !== null;
  }
  // Records from before nan-033 have no `carry`.
  if (g.carry !== null && g.carry !== undefined) return false;
  if (kind !== 'scope-skip') return scope.code === 'true';
  return scope.code === 'false' && base;
}

module.exports = { T1_MAIN, SHA_RE, VERDICT, select, classifyJobs, jobId, runKind, gateIds, parseCarry, manifestAgrees };
