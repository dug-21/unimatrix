'use strict';
// t1-evidence (nan-025 ADR-014 #6103): Gate 3c citation of the real T1 run on HEAD.
// Selects the newest T1 run for HEAD and maps every job to a registry cell. Exit 0 pass, 1 blocker,
// 2 tool error, 3 SCOPE-SKIP: no gate ran, proven by the job list, by t1-gates.json and by a local
// classification of HEAD with the same base. Never a pass for a code change.
// A shortened run ran no gate either and is no evidence by itself: exit 0 only if the earlier full run it
// names still qualifies as its source (nan-033 ADR-002 #6308). The marker then cites that run.
const path = require('path');
const lib = require('./gate-lib.js');
const { reader, spawn } = require('./t1-gh.js');
const { T1_MAIN, select, classifyJobs, runKind, manifestAgrees } = require('./t1-runs.js');
const { checkShortened } = require('./t1-source-io.js');

const GATE = 't1-evidence';
const MAX_FILES = 20;
// Minutes for a warm run (nan-031 ADR-008 #6229).
const LIMIT_MIN = 15;
const LIMIT_FULL_PROOF_MIN = 20;
const BUILDS = ['build', 'build-arm64'];
const MACOS_TIMEOUT_MS = 60000;
const gh = reader(GATE);

// Pure: the one CI machinery line. The files are untrusted names.
function machineryLine({ state, reason, files }) {
  if (state === 'unchanged') return 'CI machinery unchanged';
  if (state !== 'changed') return `CI machinery unknown, treat as changed: ${lib.oneLine(reason)}`;
  const shown = files.slice(0, MAX_FILES).map(lib.escName).join(', ');
  return `CI machinery changed (${files.length} files): ${shown}${files.length > MAX_FILES ? ', ...' : ''}`;
}

// Never fails: anything unexpected is "unknown".
function readMachinery() {
  const r = spawn('bash', [path.join(__dirname, 'ci-machinery.sh')]);
  const [state, , reason, ...files] = String(r.stdout || '').split('\0');
  const ended = files.pop() === '';
  const shape = state === 'changed' ? files.length > 0 : ['unchanged', 'unknown'].includes(state) && files.length === 0;
  if (r.error || r.status !== 0 || !ended || !shape) return { state: 'unknown', reason: 'ci-machinery.sh failed', files: [] };
  return { state, reason, files };
}

// Information only: macOS is not part of T1.
function macosLine(head) {
  const r = spawn(process.execPath, [path.join(__dirname, 't1-macos.js'), 'status', head], { timeout: MACOS_TIMEOUT_MS });
  const marker = /^T1-GATE t1-macos-status (.+)$/.exec(String(r.stdout || '').trim().split('\n').pop());
  return `macOS (not part of T1): ${!r.error && [0, 1, 3].includes(r.status) && marker ? marker[1] : 'UNKNOWN'}`;
}

// Pure. Information only. No manifest text is printed: a value that is not expected reads unknown.
function durationLine({ info, jobs, manifest }) {
  const m = manifest || {};
  const builds = m.cache_builds || {};
  const states = BUILDS.map((id) => (['warm', 'cold'].includes(builds[id]) ? builds[id] : 'unknown'));
  const combined = ['unknown', 'cold'].find((s) => states.includes(s)) || 'warm';
  // A manifest that contradicts itself is not warm.
  const cache = m.cache === combined ? combined : 'unknown';

  const limit = m.full_proof === true ? LIMIT_FULL_PROOF_MIN : LIMIT_MIN;
  let why = ', negative-proof unknown';
  if (m.full_proof === true) why = ', full negative-proof';
  else if (m.full_proof === false) why = '';

  // Negative when the verdict was carried over into a partial re-run.
  const verdict = jobs.find((j) => j.name === 't1 / t1-verdict') || {};
  const minutes = (Date.parse(verdict.completed_at) - Date.parse(info.run_started_at)) / 60000;
  const time = minutes >= 0 ? minutes.toFixed(1) : '?';
  return `T1 ${time} min (limit ${limit}${why}), cache ${cache} (${BUILDS.map((id, i) => `${id} ${states[i]}`).join(', ')}), `
    + `attempt ${info.run_attempt || '?'}${minutes > limit ? ' OVER' : ''}`;
}

// The proof of the run: exit 2 if t1-gates.json cannot be fetched, 1 if it contradicts the job list.
function requireManifest(found, run, kind) {
  if (found.error) lib.error(GATE, 'manifest', lib.oneLine(found.error));
  if (!manifestAgrees(found.manifest, run, kind)) lib.fail(GATE, 'manifest', `job list and t1-gates.json disagree run=${run.databaseId}`);
}

// What `just t1-scope` prints for HEAD, without anything CI or the caller set.
function localScope() {
  const env = { ...process.env };
  for (const k of Object.keys(env)) if (k.startsWith('T1_') || k === 'GITHUB_OUTPUT') delete env[k];
  const r = spawn('bash', [path.join(__dirname, 't1-scope.sh')], { env });
  const out = String(r.stdout || '');
  const get = (key) => (new RegExp(`^${key}=(.*)$`, 'm').exec(out) || [])[1];
  const code = get('code');
  if (r.error || r.status !== 0 || !['true', 'false'].includes(code)) lib.error(GATE, 'scope', 'local t1-scope failed');
  return { code, base: get('base'), reason: get('reason'), paths: out.split('\n').filter((l) => l.startsWith('  ')) };
}

// Always exits.
function scopeSkipPath(run, attempt, head, found) {
  if (run.event === 'push' && run.headBranch === T1_MAIN) {
    lib.fail(GATE, 'main-skip', `a skipped push to ${T1_MAIN} is not evidence; run: just t1-main-status`);
  }
  requireManifest(found, run, 'scope-skip');
  const { base } = found.manifest.scope;
  const local = localScope();
  if (local.code !== 'false') {
    local.paths.forEach((l) => console.log(l));
    lib.fail(GATE, 'code-change', `local classification is code: ${lib.oneLine(local.reason)}`);
  }
  if (local.base !== base) lib.fail(GATE, 'base', `CI base=${base} local base=${local.base}; run: git fetch origin ${T1_MAIN}`);
  lib.scopeSkip(GATE, `run=${run.databaseId} attempt=${attempt} sha=${head} base=${base} reason=${lib.oneLine(local.reason)}`);
}

const printRows = (rows) => rows.forEach((r) => {
  console.log(`${lib.escName(r.name).padEnd(62)} ${r.mode.padEnd(11)} ${r.conclusion || r.status}`);
});

// A shortened run on HEAD: checks and cites its source. Always exits.
function carriedPath({ run, info, jobs, found, head, registry, machinery }) {
  if (process.env.T1_EVIDENCE_FORK === '1') lib.fail(GATE, 'fork', 'a fork PR run is never shortened');
  requireManifest(found, run, 'carried');
  const onError = (check, detail) => lib.error(GATE, check, `${lib.oneLine(detail)}; retry, or dispatch T1`);
  const res = checkShortened({ gh: reader(GATE, { onError }), registry, sha: head, selfId: run.databaseId },
    { ...run, attempt: info.run_attempt, jobs, manifest: found.manifest });
  const cited = found.manifest.carry;
  if (!res.ok) {
    lib.fail(GATE, 'source', lib.oneLine(`${res.reason}; source=${cited.run_id} confirmed_by=${run.databaseId} sha=${head}; dispatch T1`));
  }
  const s = res.source;
  console.log(`run ${run.databaseId} on HEAD ran no gate; the evidence is run ${s.databaseId} attempt ${s.attempt} sha=${s.headSha}`);
  if (s.attempt !== cited.attempt) console.log(`cited attempt ${cited.attempt}, now attempt ${s.attempt}`);
  printRows(classifyJobs(res.jobs, registry).rows);
  console.log(durationLine({ info: { run_attempt: s.attempt, run_started_at: s.startedAt }, jobs: res.jobs, manifest: res.manifest }));
  lib.pass(GATE, `run=${s.databaseId} attempt=${s.attempt} sha=${s.headSha} head=${head} confirmed_by=${run.databaseId} ci_machinery=${machinery.state}`);
}

// No gate ran: a scope-skip or a shortened run. Only t1-gates.json tells them apart. Always exits.
function noGatePath(c) {
  const { run, info, head } = c;
  const found = gh.manifest(run.databaseId);
  if (found.error) {
    // Exit 1 here is the scope-skip's result, kept as it was (D-039).
    if (run.event === 'push' && run.headBranch === T1_MAIN) {
      lib.fail(GATE, 'main-skip', `a skipped push to ${T1_MAIN} is not evidence; run: just t1-main-status; record not downloadable; dispatch T1`);
    }
    lib.error(GATE, 'manifest', `${lib.oneLine(found.error)}; dispatch T1`);
  }
  if (found.manifest && found.manifest.outcome === 'carried') carriedPath({ ...c, found });
  scopeSkipPath(run, info.run_attempt || '?', head, found);
}

function main() {
  const head = gh.run('git', ['rev-parse', 'HEAD']).trim();
  // Before any lookup, so that every later exit shows it. It never changes the exit code.
  const machinery = readMachinery();
  console.log(machineryLine(machinery));
  gh.auth();
  const registry = gh.registry();
  // No `--commit`: older gh lacks it; select() filters by headSha (absent -> blocker, fail-safe).
  const sel = select(gh.runs(process.env.T1_EVIDENCE_FORK === '1' ? 't1-pr.yml' : 't1.yml'), head);
  if (!sel.run) {
    sel.blockers.forEach((b) => console.log(`BLOCKER: ${b}`));
    lib.fail(GATE, 'run', lib.ghEscape(sel.blockers[0]));
  }
  const { run } = sel;
  const id = String(run.databaseId);
  const jobs = gh.jobs(id);
  const info = gh.runInfo(id);
  const attempt = info.run_attempt || '?';
  console.log(`run ${id} attempt ${attempt} event ${lib.escName(run.event)} ${lib.escName(run.url || '')}`);
  for (const o of sel.others) console.log(`older run ${o.databaseId} (${lib.escName(o.event)}) ${o.conclusion}`);
  const kind = runKind(jobs, registry);
  console.log(macosLine(head));
  if (kind === 'scope-skip' && !sel.blockers.length) noGatePath({ run, info, jobs, head, registry, machinery });

  const cls = classifyJobs(jobs, registry);
  printRows(cls.rows);
  const found = gh.manifest(id);
  console.log(durationLine({ info, jobs, manifest: found.manifest }));
  const blockers = [...sel.blockers, ...cls.blockers];
  if (blockers.length) {
    blockers.forEach((b) => console.log(`BLOCKER: ${lib.escName(b)}`));
    lib.fail(GATE, 'blockers', `${blockers.length} blocker(s) run=${id} sha=${head}`);
  }
  requireManifest(found, run, 'full');
  lib.pass(GATE, `run=${id} attempt=${attempt} sha=${head} ci_machinery=${machinery.state}`);
}

if (require.main === module) main();
module.exports = { select, classifyJobs, machineryLine, durationLine };
