'use strict';
// t1-main-status (nan-031 ADR-006 #6088): is the main branch green?
// Answers from its newest T1 run that is not a proven scope-skip, and only if no code changed after
// it. Exit 0 PASS, 1 FAIL <state>, 2 tool error. Never falls back to an older run.
const path = require('path');
const lib = require('./gate-lib.js');
const { reader, spawn } = require('./t1-gh.js');
const { T1_MAIN, runKind, manifestAgrees } = require('./t1-runs.js');

const GATE = 't1-main-status';
const MAX_SHOWN = 20;
const REF = `refs/remotes/origin/${T1_MAIN}`;
const DISPATCH = `; dispatch T1 on ${T1_MAIN}`;
const gh = reader(GATE);

const git = (...args) => spawn('git', args);
const newestFirst = (a, b) => String(b.createdAt).localeCompare(String(a.createdAt)) || b.databaseId - a.databaseId;

// State of one run: running | cancelled | failed | incomplete | full | scope-skip.
function runState(run, registry) {
  if (run.status !== 'completed') return 'running';
  if (run.conclusion === 'cancelled') return 'cancelled';
  if (run.conclusion !== 'success') return 'failed';
  const kind = runKind(gh.jobs(run.databaseId), registry);
  if (kind !== 'scope-skip') return kind;
  // A skip is proven only if the job list and t1-gates.json agree.
  const found = gh.manifest(run.databaseId);
  if (found.error) lib.error(GATE, 'manifest', lib.oneLine(found.error));
  return manifestAgrees(found.manifest, run, kind) ? kind : 'incomplete';
}

function isAncestor(sha, tip) {
  if (!/^[0-9a-f]{40}$/.test(sha) || git('cat-file', '-e', `${sha}^{commit}`).status !== 0) return false;
  const r = git('merge-base', '--is-ancestor', sha, tip);
  if (r.error || ![0, 1].includes(r.status)) lib.error(GATE, 'git', 'git merge-base failed');
  return r.status === 0;
}

// Code paths changed between two commits; [] if none.
function codePaths(from, to) {
  const r = spawn('bash', [path.join(__dirname, 't1-range.sh'), from, to]);
  const [code, ...rest] = String(r.stdout || '').split('\0');
  if (r.error || r.status !== 0 || rest.pop() !== '') lib.error(GATE, 'range', 't1-range.sh failed');
  if (code === 'code=false') return [];
  if (code !== 'code=true' || !rest.length) lib.error(GATE, 'range', 'unexpected t1-range.sh output');
  return rest;
}

function show(label, items) {
  for (const i of items.slice(0, MAX_SHOWN)) console.log(`  ${label}: ${lib.escName(i)}`);
  if (items.length > MAX_SHOWN) console.log(`  ... and ${items.length - MAX_SHOWN} more`);
}

// Commits in the range that touch the paths; every commit in the range if that finds none.
function showCommits(from, to, paths) {
  const log = (...args) => {
    const r = git('--literal-pathspecs', 'log', '--format=%h', `${from}..${to}`, ...args);
    return r.status === 0 ? r.stdout.split('\n').filter(Boolean) : [];
  };
  const touching = log('--', ...paths);
  show('commit', touching.length ? touching : log());
}

function main() {
  gh.auth();
  const registry = gh.registry();
  // A stale ref could read green, so a failed fetch is an error.
  gh.run('git', ['fetch', '--quiet', 'origin', `+refs/heads/${T1_MAIN}:${REF}`]);
  const tip = gh.run('git', ['rev-parse', REF]).trim();
  console.log(`${T1_MAIN} tip ${tip}`);

  const runs = gh.runs('t1.yml', ['--branch', T1_MAIN])
    .filter((r) => r.headBranch === T1_MAIN && ['push', 'workflow_dispatch'].includes(r.event))
    .sort(newestFirst);
  let skipped = 0;
  let run = null;
  let state = 'none';
  for (const r of runs) {
    const s = runState(r, registry);
    if (s !== 'scope-skip') {
      run = r;
      state = s;
      break;
    }
    skipped += 1;
    console.log(`newer scope-skipped run ${r.databaseId} sha=${r.headSha}`);
  }
  if (!run) lib.fail(GATE, `none no full run among the newest 100${DISPATCH}`);

  const cite = `run=${run.databaseId} sha=${run.headSha}`;
  console.log(`selected run ${run.databaseId} (${run.event}) sha=${run.headSha} ${run.url || ''}`);
  if (state !== 'full') lib.fail(GATE, state, cite);
  if (!isAncestor(run.headSha, tip)) lib.fail(GATE, 'not-ancestor', cite);
  if (!runs.some((r) => r.headSha === tip)) lib.fail(GATE, 'no-run-on-tip', `${cite} tip=${tip}${DISPATCH}`);
  const paths = codePaths(run.headSha, tip);
  if (paths.length) {
    show('path', paths);
    showCommits(run.headSha, tip, paths);
    lib.fail(GATE, 'untested-code', `${cite} tip=${tip}${DISPATCH}`);
  }
  lib.pass(GATE, cite, `newer_skipped=${skipped}`);
}

main();
