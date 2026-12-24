'use strict';
// t1-runs (nan-031 C4): pure run and job readers shared by the T1 scripts. No process calls.

// Name of the main branch. A constant (ADR-010 #6105): never read from the environment.
// change-base.sh holds the bash copy.
const T1_MAIN = 'main';

const RUNNING = new Set(['in_progress', 'queued', 'waiting', 'pending', 'requested']);
const JOB_RE = /^t1 \/ ([a-z0-9-]+)(?: \(os=([^,]+), node=([^)]+)\))?$/;
const BLOCKING_MODES = new Set(['gating', 'warn']);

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

const cellKey = (id, os, node) => `${id}|${os}|${node === null || node === undefined ? 'null' : node}`;

// Pure: map run jobs onto registry cells. Returns {blockers, rows}.
function classifyJobs(jobs, registry) {
  const blockers = [];
  const rows = [];
  const byId = new Map(registry.jobs.map((j) => [j.id, j]));
  const seen = new Map();
  for (const job of jobs || []) {
    const name = String(job.name || '');
    if (!name.startsWith('t1 / ')) continue;
    const m = JOB_RE.exec(name);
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
      if (hits.length === 0) blockers.push(`missing cell ${label}`);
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

module.exports = { T1_MAIN, select, classifyJobs };
