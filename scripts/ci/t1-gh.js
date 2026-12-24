'use strict';
// Shared by t1-evidence.js and t1-main-status.js: process, gh and registry access. A tool failure
// ends the calling gate with exit 2.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');

const REPO = path.resolve(__dirname, '..', '..');
const MAX_BUFFER = 64 * 1024 * 1024;
const RUN_FIELDS = 'databaseId,status,conclusion,headSha,event,headBranch,createdAt,url';

const spawn = (cmd, args, opts = {}) => spawnSync(cmd, args, { cwd: REPO, encoding: 'utf8', maxBuffer: MAX_BUFFER, ...opts });

function reader(gate) {
  function run(cmd, args) {
    const r = spawn(cmd, args);
    if (r.error || r.status !== 0) {
      const why = (r.stderr || String(r.error || '')).trim().split('\n')[0];
      lib.error(gate, cmd, lib.oneLine(`${cmd} ${args[0]} ${args[1] || ''} failed: ${why}`));
    }
    return r.stdout;
  }

  // Rows of a list; anything but objects is malformed output, not evidence.
  function rows(list, what) {
    if (Array.isArray(list) && list.every((x) => x && typeof x === 'object')) return list;
    return lib.error(gate, 'json', `${what} is not a list of objects`);
  }

  function parse(text, what) {
    try {
      return JSON.parse(text);
    } catch (_) {
      return lib.error(gate, 'json', `unparsable ${what}`);
    }
  }

  function auth() {
    const r = spawn('gh', ['auth', 'status']);
    if (r.error || r.status !== 0) lib.error(gate, 'prereq', 'BLOCKER gh unavailable or unauthenticated');
  }

  function registry() {
    try {
      const reg = JSON.parse(fs.readFileSync(process.env.T1_REGISTRY || path.join(__dirname, 't1-registry.json'), 'utf8'));
      if (reg.version !== 2) throw new Error('version is not 2');
      if (!Array.isArray(reg.jobs)) throw new Error('no jobs array');
      return reg;
    } catch (e) {
      return lib.error(gate, 'registry', lib.oneLine(`cannot load registry: ${e.message}`));
    }
  }

  function runs(workflow, extra = []) {
    const text = run('gh', ['run', 'list', '--workflow', workflow, ...extra, '--limit', '100', '--json', RUN_FIELDS]);
    return rows(parse(text, 'gh run list'), 'gh run list');
  }

  // Paginated jobs API, latest attempt per job: `gh run view --json jobs` truncates at 30 jobs.
  function jobs(id) {
    const text = run('gh', ['api', '--paginate', `repos/{owner}/{repo}/actions/runs/${id}/jobs?filter=latest&per_page=100`,
      '--jq', '.jobs[] | {id, name, status, conclusion, run_attempt, started_at, completed_at, html_url}']);
    return rows(parse(`[${text.trim().split('\n').filter(Boolean).join(',')}]`, 'gh api jobs'), 'gh api jobs');
  }

  function runInfo(id) {
    const info = parse(run('gh', ['api', `repos/{owner}/{repo}/actions/runs/${id}`, '--jq', '{run_attempt, run_started_at}']), 'gh api run');
    return info && typeof info === 'object' ? info : lib.error(gate, 'json', 'gh api run is not an object');
  }

  // t1-gates.json of a run: {manifest}, null if it is not JSON; or {error} if it cannot be downloaded.
  function manifest(id) {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 't1-gates-'));
    try {
      const r = spawn('gh', ['run', 'download', String(id), '-n', 't1-gates', '-D', dir]);
      if (r.error || r.status !== 0) {
        return { error: `cannot download t1-gates of run ${id}: ${(r.stderr || String(r.error || '')).trim().split('\n')[0]}` };
      }
      return { manifest: JSON.parse(fs.readFileSync(path.join(dir, 't1-gates.json'), 'utf8')) };
    } catch (_) {
      return { manifest: null };
    } finally {
      fs.rmSync(dir, { recursive: true, force: true });
    }
  }

  return { run, auth, registry, runs, jobs, runInfo, manifest };
}

module.exports = { reader, spawn };
