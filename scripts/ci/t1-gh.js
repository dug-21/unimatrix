'use strict';
// Process, gh and registry access for the T1 scripts. By default a tool failure ends the calling gate
// with exit 2; a caller can pass its own policy and a time limit per call (ADR-002 #6308).
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');
const { SHA_RE } = require('./t1-runs.js');

const REPO = path.resolve(__dirname, '..', '..');
const MAX_BUFFER = 64 * 1024 * 1024;
const RUN_FIELDS = 'databaseId,status,conclusion,headSha,event,headBranch,createdAt,url';
const ACTIONS = 'repos/{owner}/{repo}/actions';
const JOB_FIELDS = '.jobs[] | {id, name, status, conclusion, run_attempt, started_at, completed_at, html_url}';
const PAGE = 100;
// GitHub serves at most this many rows of a filtered run list.
const LIST_LIMIT = 1000;
const MAX_MANIFEST_BYTES = 1024 * 1024;

const spawn = (cmd, args, opts = {}) => spawnSync(cmd, args, { cwd: REPO, encoding: 'utf8', maxBuffer: MAX_BUFFER, ...opts });

const isObject = (x) => x !== null && typeof x === 'object' && !Array.isArray(x);
const isId = (x) => Number.isSafeInteger(x) && x >= 1;
const iso = (s) => new Date(s * 1000).toISOString().replace(/\.\d+Z$/, 'Z');

// First line of what went wrong with a finished call.
const reason = (r) => (r.error && r.error.code === 'ETIMEDOUT' ? 'timed out'
  : (r.stderr || String(r.error || '')).trim().split('\n')[0]);

// onError(check, detail) must not return. timeoutMs limits every call.
function reader(gate, { onError, timeoutMs } = {}) {
  const fail = onError || ((check, detail) => lib.error(gate, check, detail));
  // SIGKILL: spawnSync waits for the child, so one that ignores TERM would outlive the limit.
  const limit = timeoutMs ? { timeout: timeoutMs, killSignal: 'SIGKILL' } : {};
  const exec = (cmd, args, opts = {}) => spawn(cmd, args, { ...limit, ...opts });

  function run(cmd, args) {
    const r = exec(cmd, args);
    if (r.error || r.status !== 0) {
      return fail(cmd, lib.oneLine(`${cmd} ${args[0]} ${args[1] || ''} failed: ${reason(r)}`));
    }
    return r.stdout;
  }

  // Rows of a list; anything but objects is malformed output, not evidence.
  function rows(list, what) {
    if (Array.isArray(list) && list.every((x) => x && typeof x === 'object')) return list;
    return fail('json', `${what} is not a list of objects`);
  }

  function parse(text, what) {
    try {
      return JSON.parse(text);
    } catch (_) {
      return fail('json', `unparsable ${what}`);
    }
  }

  function auth() {
    const r = exec('gh', ['auth', 'status']);
    if (r.error || r.status !== 0) fail('prereq', 'BLOCKER gh unavailable or unauthenticated');
  }

  function registry() {
    try {
      const reg = JSON.parse(fs.readFileSync(process.env.T1_REGISTRY || path.join(__dirname, 't1-registry.json'), 'utf8'));
      if (reg.version !== 2) throw new Error('version is not 2');
      if (!Array.isArray(reg.jobs)) throw new Error('no jobs array');
      return reg;
    } catch (e) {
      return fail('registry', lib.oneLine(`cannot load registry: ${e.message}`));
    }
  }

  function runs(workflow, extra = []) {
    const text = run('gh', ['run', 'list', '--workflow', workflow, ...extra, '--limit', '100', '--json', RUN_FIELDS]);
    return rows(parse(text, 'gh run list'), 'gh run list');
  }

  // Paginated jobs API: `gh run view --json jobs` truncates at 30 jobs.
  function jobList(url) {
    const text = run('gh', ['api', '--paginate', url, '--jq', JOB_FIELDS]);
    return rows(parse(`[${text.trim().split('\n').filter(Boolean).join(',')}]`, 'gh api jobs'), 'gh api jobs');
  }

  // Latest attempt per job, or the jobs of every attempt.
  const jobs = (id) => jobList(`${ACTIONS}/runs/${id}/jobs?filter=latest&per_page=100`);
  const allJobs = (id) => jobList(`${ACTIONS}/runs/${id}/jobs?filter=all&per_page=100`);

  // One JSON object as the API sends it.
  function raw(url, what) {
    const o = parse(run('gh', ['api', url]), what);
    return isObject(o) ? o : fail('json', `${what} is not an object`);
  }

  // API run -> RunRow. A malformed row is an error: dropping it could hide a failed run.
  function toRow(r) {
    if (!isId(r.id) || !isId(r.run_attempt) || typeof r.head_sha !== 'string' || !SHA_RE.test(r.head_sha)) {
      return fail('json', 'malformed run row');
    }
    const tree = r.head_commit?.tree_id;
    return {
      databaseId: r.id, attempt: r.run_attempt, status: r.status, conclusion: r.conclusion, event: r.event,
      headSha: r.head_sha, headBranch: r.head_branch, treeId: typeof tree === 'string' && SHA_RE.test(tree) ? tree : null,
      path: r.path, repo: r.repository?.full_name ?? null, headRepo: r.head_repository?.full_name ?? null,
      createdAt: r.created_at, startedAt: r.run_started_at, updatedAt: r.updated_at, url: r.html_url,
    };
  }

  function runPage(from, to, n) {
    const o = raw(`${ACTIONS}/workflows/t1.yml/runs?created=${iso(from)}..${iso(to)}&per_page=${PAGE}&page=${n}`, 'gh api runs');
    if (!Number.isSafeInteger(o.total_count) || o.total_count < 0) return fail('json', 'gh api runs has no usable total_count');
    return { total: o.total_count, rows: rows(o.workflow_runs, 'gh api runs').map(toRow) };
  }

  // Every run created from second `from` to second `to`, both included. Too many are read in halves.
  function runRange(from, to) {
    const first = runPage(from, to, 1);
    if (first.total >= LIST_LIMIT) {
      if (from === to) return fail('list', `${LIST_LIMIT} or more runs in one second`);
      const mid = from + Math.floor((to - from) / 2);
      return [...runRange(from, mid), ...runRange(mid + 1, to)];
    }
    const all = [...first.rows];
    for (let n = 2; n <= Math.ceil(first.total / PAGE); n++) {
      const next = runPage(from, to, n);
      if (next.total !== first.total) return fail('list', 'run list changed while it was read');
      all.push(...next.rows);
    }
    const unique = new Set(all.map((r) => r.databaseId)).size;
    if (unique !== first.total || all.length !== first.total) return fail('list', `run list incomplete: ${unique} of ${first.total}`);
    return all;
  }

  // Runs of t1.yml created between two times in ms, both included. Complete, or an error.
  function runRows({ from, to }) {
    if (!Number.isFinite(from) || !Number.isFinite(to) || from > to) return fail('list', 'invalid time range');
    const all = runRange(Math.floor(from / 1000), Math.ceil(to / 1000));
    if (new Set(all.map((r) => r.databaseId)).size !== all.length) return fail('list', 'a run is listed twice');
    return all;
  }

  // Attempts 1 to count of a run, each with its own result and jobs. Complete, or an error.
  function attempts(id, count) {
    if (!isId(count)) return fail('json', 'malformed attempt count');
    const all = [];
    for (let n = 1; n <= count; n++) {
      const a = raw(`${ACTIONS}/runs/${id}/attempts/${n}`, 'gh api attempt');
      if (a.run_attempt !== n) return fail('json', 'attempt does not match');
      all.push({ attempt: n, status: a.status, conclusion: a.conclusion, updatedAt: a.updated_at,
        jobs: jobList(`${ACTIONS}/runs/${id}/attempts/${n}/jobs?per_page=100`) });
    }
    return all;
  }

  function runInfo(id) {
    const info = parse(run('gh', ['api', `${ACTIONS}/runs/${id}`, '--jq', '{run_attempt, run_started_at}']), 'gh api run');
    return info && typeof info === 'object' ? info : fail('json', 'gh api run is not an object');
  }

  // t1-gates.json of a run: {manifest}, null if it is not usable JSON; or {error} if it cannot be
  // downloaded. The file is untrusted: a link is not followed and the size is limited.
  function manifest(id) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 't1-gates-'));
    try {
      const r = exec('gh', ['run', 'download', String(id), '-n', 't1-gates', '-D', dir]);
      if (r.error || r.status !== 0) {
        return { error: `cannot download t1-gates of run ${id}: ${reason(r)}` };
      }
      const file = path.join(dir, 't1-gates.json');
      const st = fs.lstatSync(file);
      if (!st.isFile() || st.size > MAX_MANIFEST_BYTES) return { manifest: null };
      return { manifest: JSON.parse(fs.readFileSync(file, 'utf8')) };
    } catch (_) {
      return { manifest: null };
    } finally {
      fs.rmSync(dir, { recursive: true, force: true });
    }
  }

  return { run, exec, fail, auth, registry, runs, jobs, runInfo, manifest, runRows, allJobs, attempts };
}

module.exports = { reader, spawn };
