'use strict';
// t1-main-status (nan-031 ADR-006 #6088): is the main branch green?
// Answers from its newest T1 run that is not a proven scope-skip, and only if no code changed after
// it. Exit 0 PASS, 1 FAIL <state>, 2 tool error. Never falls back to an older run.
// A shortened run ran no gate and names a full run, its source (nan-033, #6310). It is the answer: green
// only if that source still passes every rule (t1-source-io.js), else FAIL unproven-source.
const lib = require('./gate-lib.js');
const { reader, spawn } = require('./t1-gh.js');
const { T1_MAIN, runKind, manifestAgrees } = require('./t1-runs.js');
const { codePaths, checkShortened } = require('./t1-source-io.js');

const GATE = 't1-main-status';
const MAX_SHOWN = 20;
const REF = `refs/remotes/origin/${T1_MAIN}`;
const DISPATCH = `; dispatch T1 on ${T1_MAIN}`;
const gh = reader(GATE);

const git = (...args) => spawn('git', args);
const newestFirst = (a, b) => String(b.createdAt).localeCompare(String(a.createdAt)) || b.databaseId - a.databaseId;

// {state} of one run: running | cancelled | failed | incomplete | full | scope-skip | carried. A carried
// (shortened) run comes with its jobs and manifest.
function runState(run, registry) {
  if (run.status !== 'completed') return { state: 'running' };
  if (run.conclusion === 'cancelled') return { state: 'cancelled' };
  if (run.conclusion !== 'success') return { state: 'failed' };
  const jobs = gh.jobs(run.databaseId);
  const kind = runKind(jobs, registry);
  if (kind !== 'scope-skip') return { state: kind };
  // A scope-skip and a shortened run have the same job list. Each is proven only if t1-gates.json agrees.
  const { error, manifest } = gh.manifest(run.databaseId);
  if (error) lib.error(GATE, 'manifest', lib.oneLine(error) + DISPATCH);
  if (manifestAgrees(manifest, run, 'scope-skip')) return { state: 'scope-skip' };
  if (manifestAgrees(manifest, run, 'carried')) return { state: 'carried', jobs, manifest };
  return { state: 'incomplete' };
}

// The source of a shortened run, if it still proves the run's code. Else the gate ends here.
function provenSource(run, { jobs, manifest }, registry, cite) {
  const src = reader(GATE, { onError: (check, detail) => lib.error(GATE, check, `${detail}; retry, or dispatch T1 on ${T1_MAIN}`) });
  const attempt = gh.runInfo(run.databaseId).run_attempt;
  const res = checkShortened({ gh: src, registry, sha: run.headSha, selfId: run.databaseId }, { ...run, attempt, jobs, manifest });
  const cited = manifest.carry;
  if (!res.ok) lib.fail(GATE, 'unproven-source', lib.oneLine(`${cite} source=${cited.run_id} ${res.reason}`) + DISPATCH);
  const s = res.source;
  console.log(`source run ${s.databaseId} attempt ${s.attempt} (${s.event}) sha=${s.headSha} ${lib.oneLine(s.url || '')}`);
  if (s.attempt !== cited.attempt) console.log(`cited attempt ${cited.attempt}, now attempt ${s.attempt}`);
  return s;
}

function isAncestor(sha, tip) {
  if (!/^[0-9a-f]{40}$/.test(sha) || git('cat-file', '-e', `${sha}^{commit}`).status !== 0) return false;
  const r = git('merge-base', '--is-ancestor', sha, tip);
  if (r.error || ![0, 1].includes(r.status)) lib.error(GATE, 'git', 'git merge-base failed');
  return r.status === 0;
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
  let found = null;
  for (const r of runs) {
    const s = runState(r, registry);
    if (s.state !== 'scope-skip') {
      run = r;
      found = s;
      break;
    }
    skipped += 1;
    console.log(`newer scope-skipped run ${r.databaseId} sha=${r.headSha}`);
  }
  if (!run) lib.fail(GATE, `none no full run among the newest 100${DISPATCH}`);

  const cite = `run=${run.databaseId} sha=${run.headSha}`;
  console.log(`selected run ${run.databaseId} (${run.event}) sha=${run.headSha} ${run.url || ''}`);
  let answer = cite;
  if (found.state === 'carried') {
    const s = provenSource(run, found, registry, cite);
    answer = `run=${s.databaseId} attempt=${s.attempt} sha=${s.headSha} head=${run.headSha} confirmed_by=${run.databaseId}`;
  } else if (found.state !== 'full') lib.fail(GATE, found.state, cite);
  // From here on the shortened run's own SHA counts; its source was compared by content.
  if (!isAncestor(run.headSha, tip)) lib.fail(GATE, 'not-ancestor', cite);
  if (!runs.some((r) => r.headSha === tip)) lib.fail(GATE, 'no-run-on-tip', `${cite} tip=${tip}${DISPATCH}`);
  const paths = codePaths(gh, run.headSha, tip);
  if (paths.length) {
    show('path', paths);
    showCommits(run.headSha, tip, paths);
    lib.fail(GATE, 'untested-code', `${cite} tip=${tip}${DISPATCH}`);
  }
  lib.pass(GATE, answer, `newer_skipped=${skipped}`);
}

main();
