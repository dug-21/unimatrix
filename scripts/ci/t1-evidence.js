'use strict';
// t1-evidence (ADR-014, R-05): Gate 3c citation of the real T1 run on HEAD.
// Selects the newest T1 run for HEAD, maps every job to a registry cell, and blocks on any
// missing/duplicate/unmapped cell or non-success gating|warn cell. Exit 0 pass, 1 blocker,
// 2 tool error (gh missing/unauthenticated, unparsable JSON).
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');
const { select, classifyJobs } = require('./t1-runs.js');

const GATE = 't1-evidence';
const REPO = path.resolve(__dirname, '..', '..');

function run(cmd, args) {
  const r = spawnSync(cmd, args, { cwd: REPO, encoding: 'utf8' });
  if (r.error || r.status !== 0) {
    lib.error(GATE, cmd, lib.ghEscape(`${cmd} ${args[0]} ${args[1] || ''} failed: ${(r.stderr || String(r.error || '')).trim().split('\n')[0]}`));
  }
  return r.stdout;
}

function parse(text, what) {
  try {
    return JSON.parse(text);
  } catch (_) {
    return lib.error(GATE, 'json', `unparsable ${what}`);
  }
}

function main() {
  const auth = spawnSync('gh', ['auth', 'status'], { cwd: REPO, encoding: 'utf8' });
  if (auth.error || auth.status !== 0) lib.error(GATE, 'prereq', 'BLOCKER gh unavailable or unauthenticated');
  let registry;
  try {
    registry = JSON.parse(fs.readFileSync(process.env.T1_REGISTRY || path.join(__dirname, 't1-registry.json'), 'utf8'));
    if (!Array.isArray(registry.jobs)) throw new Error('no jobs array');
  } catch (e) {
    lib.error(GATE, 'registry', lib.ghEscape(`cannot load registry: ${e.message}`));
  }
  const head = run('git', ['rev-parse', 'HEAD']).trim();
  // No `--commit`: older gh lacks it; select() filters by headSha (absent -> blocker, fail-safe).
  const wf = process.env.T1_EVIDENCE_FORK === '1' ? 't1-pr.yml' : 't1.yml';
  const runs = parse(run('gh', ['run', 'list', '--workflow', wf, '--limit', '100',
    '--json', 'databaseId,status,conclusion,headSha,event,headBranch,createdAt,url']), 'gh run list');
  const sel = select(runs, head);
  if (!sel.run) {
    sel.blockers.forEach((b) => console.log(`BLOCKER: ${b}`));
    lib.fail(GATE, 'run', lib.ghEscape(sel.blockers[0]));
  }
  for (const o of sel.others) console.log(`older run ${o.databaseId} (${o.event}) ${o.conclusion}`);
  const id = String(sel.run.databaseId);
  // Paginated jobs API, latest attempt per job: `gh run view --json jobs` truncates at 30 jobs.
  const jobs = parse(`[${run('gh', ['api', '--paginate', `repos/{owner}/{repo}/actions/runs/${id}/jobs?filter=latest&per_page=100`,
    '--jq', '.jobs[] | {id, name, status, conclusion, run_attempt, started_at, completed_at, html_url}'])
    .trim().split('\n').filter(Boolean).join(',')}]`, 'gh api jobs');
  const attempt = run('gh', ['api', `repos/{owner}/{repo}/actions/runs/${id}`, '--jq', '.run_attempt']).trim() || '?';
  console.log(`run ${id} attempt ${attempt} event ${sel.run.event} ${sel.run.url || ''}`);
  const cls = classifyJobs(jobs, registry);
  for (const r of cls.rows) console.log(`${r.name.padEnd(56)} ${r.mode.padEnd(11)} ${r.conclusion || r.status}`);
  const blockers = [...sel.blockers, ...cls.blockers];
  if (blockers.length) {
    blockers.forEach((b) => console.log(`BLOCKER: ${lib.ghEscape(b)}`));
    lib.fail(GATE, 'blockers', `${blockers.length} blocker(s) run=${id} sha=${head}`);
  }
  lib.pass(GATE, `run=${id} attempt=${attempt} sha=${head}`);
}

if (require.main === module) main();
module.exports = { select, classifyJobs };
