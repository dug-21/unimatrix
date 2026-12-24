'use strict';
// t1-macos (nan-031 ADR-001 #6094): outcome of the macOS workflow, which is never part of T1.
//   report        in-run reporter: env T1_NEEDS -> run summary and $T1_OUT/t1-macos-status.json
//   status [sha]  reader, default HEAD: exit 0 passed, 1 failed | missing | pending, 2 tool error,
//                 3 SCOPE-SKIP (non-code change)
// A job that did not run is missing, never passed.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');

const REPO = path.resolve(__dirname, '..', '..');
const WORKFLOW = '.github/workflows/t1-macos.yml';
const ARTIFACT = 't1-macos-status';
const GH_TIMEOUT_MS = 20000;
const NOT_REQUIRED = 'not required: non-code change';
const SCOPES = ['code', 'non-code', 'unknown'];
const OUTCOMES = ['passed', 'failed', 'missing'];
// Job results of row 5. `needs` says 'abandoned' when no runner took the job; the jobs API says 'cancelled'.
const JOB_NOT_RUN = ['cancelled', 'abandoned', 'skipped'];
const NOT_RUN = [undefined, null, '', 'not-run', 'skipped', 'cancelled'];

function legState(raw) {
  if (raw === 'success' || raw === 'failure') return raw;
  return NOT_RUN.includes(raw) ? 'not-run' : 'unknown';
}

// Pure: ARCHITECTURE section 2 table, rows 3 to 9, first match wins. `legs` has one
// {node, suite, raw} per expected registry leg.
function macosOutcome({ scope, job, legs }) {
  const { result, code } = scope || {};
  const { result: jobResult, started } = job || {};
  const seen = (Array.isArray(legs) ? legs : []).map((l) => ({ node: l.node, suite: l.suite, state: legState(l.raw) }));
  const list = (state) => seen.filter((l) => l.state === state).map((l) => `node=${l.node} ${l.suite}`).join(', ');
  const failed = list('failure');
  const notRun = list('not-run');
  const done = (scopeName, outcome, reason, red) => ({
    scope: scopeName, outcome, reason, red,
    // The record knows three leg values; an unknown one is not evidence of a run.
    legs: seen.map((l) => ({ node: l.node, suite: l.suite, outcome: l.state === 'unknown' ? 'not-run' : l.state })),
  });

  if (result !== 'success') return done('unknown', 'missing', `scope ${result || 'missing'}`, true);
  if (code !== 'true' && code !== 'false') return done('unknown', 'missing', 'scope success without a valid code value', true);
  const name = code === 'true' ? 'code' : 'non-code';
  if (name === 'non-code' && jobResult === 'skipped') return done(name, 'missing', NOT_REQUIRED, false);
  if (name === 'code' && JOB_NOT_RUN.includes(jobResult)) {
    // A 'cancelled' job may be unassigned or superseded; `needs` does not say which (R-22, #1068).
    const why = started
      ? 'cancelled after start (superseded, timed out or cancelled)'
      : 'cancelled before provisioning (unassigned or superseded)';
    return done(name, 'missing', failed ? `${why}; failed: ${failed}` : why, true);
  }
  if (name === 'code' && (jobResult === 'success' || jobResult === 'failure')) {
    if (failed) return done(name, 'failed', `failed: ${failed}${notRun ? `; not run: ${notRun}` : ''}`, true);
    if (!seen.some((l) => l.state === 'unknown')) {
      if (notRun) return done(name, 'missing', `not run: ${notRun}`, true);
      if (jobResult === 'success' && seen.length) return done(name, 'passed', '', false);
    }
  }
  return done(name, 'missing', 'unexpected state', true);
}

// [{node, suite}] the registry expects.
function loadLegs(gate) {
  try {
    const registry = JSON.parse(fs.readFileSync(process.env.T1_REGISTRY || path.join(__dirname, 't1-registry.json'), 'utf8'));
    if (registry.version !== 2) throw new Error('version is not 2');
    const legs = registry.macos.cells.flatMap((c) => c.suites.map((suite) => ({ node: c.node, suite })));
    if (!legs.length) throw new Error('no macos legs');
    return legs;
  } catch (e) {
    return lib.error(gate, 'registry', lib.oneLine(`cannot load registry: ${e.message}`));
  }
}

function summaryLines(v) {
  const reason = v.reason === NOT_REQUIRED ? v.reason : lib.codeText(v.reason);
  const nodes = [...new Set(v.legs.map((l) => l.node))];
  const suites = [...new Set(v.legs.map((l) => l.suite))];
  const cell = (node, suite) => (v.legs.find((l) => l.node === node && l.suite === suite) || { outcome: '-' }).outcome;
  return [
    '### macOS arm64 (not part of T1)', '',
    `macOS arm64: ${v.outcome}${v.reason ? ` (${reason})` : ''}`, '',
    `| Node | ${suites.join(' | ')} |`,
    `|---|${suites.map(() => '---|').join('')}`,
    ...nodes.map((n) => `| ${n} | ${suites.map((s) => cell(n, s)).join(' | ')} |`),
  ];
}

function report() {
  const gate = 't1-macos-report';
  let needs;
  try {
    needs = JSON.parse(process.env.T1_NEEDS || '');
  } catch (_) {
    lib.error(gate, 'needs', 'T1_NEEDS missing or invalid JSON');
  }
  if (!needs || typeof needs !== 'object' || Array.isArray(needs)) lib.error(gate, 'needs', 'T1_NEEDS is not an object');
  const expected = loadLegs(gate);
  const scope = needs.scope || {};
  const job = needs['macos-remote'] || {};
  const outputs = job.outputs || {};
  const v = macosOutcome({
    scope: { result: scope.result, code: (scope.outputs || {}).code },
    job: { result: job.result, started: outputs.started },
    legs: expected.map((l) => ({ ...l, raw: outputs[`n${l.node}_${l.suite}`] })),
  });
  const env = process.env;
  const record = {
    version: 1,
    macos_run_id: env.GITHUB_RUN_ID || 'local',
    attempt: Number(env.GITHUB_RUN_ATTEMPT || 1),
    sha: env.T1_HEAD_SHA || env.GITHUB_SHA || 'unknown',
    event: env.GITHUB_EVENT_NAME || 'local',
    ref: env.GITHUB_REF || 'local',
    finished_at: new Date().toISOString(),
    scope: v.scope,
    outcome: v.outcome,
    reason: v.reason,
    legs: v.legs,
  };
  const outDir = env.T1_OUT || path.join(REPO, 'target', 't1-out');
  try {
    fs.mkdirSync(outDir, { recursive: true });
    fs.writeFileSync(path.join(outDir, `${ARTIFACT}.json`), `${JSON.stringify(record, null, 2)}\n`);
  } catch (e) {
    lib.error(gate, 'write', lib.oneLine(`cannot write ${ARTIFACT}.json: ${e.message}`));
  }
  for (const l of v.legs) console.log(`node=${l.node} ${l.suite.padEnd(20)} ${l.outcome}`);
  lib.appendSummary(summaryLines(v));
  if (v.red) lib.fail(gate, v.outcome, lib.oneLine(v.reason));
  lib.pass(gate, `outcome=${v.outcome}`, lib.oneLine(v.reason));
}

// Pure: is `r` a usable record of this run? Anything else reads as missing.
function validRecord(r, { sha, run, expected }) {
  if (!r || typeof r !== 'object' || r.version !== 1) return false;
  if (r.sha !== sha || String(r.macos_run_id) !== String(run.id) || r.attempt !== run.run_attempt) return false;
  if (!SCOPES.includes(r.scope) || !OUTCOMES.includes(r.outcome) || !Array.isArray(r.legs)) return false;
  if (r.outcome !== 'passed') return true;
  return r.scope === 'code' && expected.every((e) => {
    const hits = r.legs.filter((l) => l && l.node === e.node && l.suite === e.suite);
    return hits.length === 1 && hits[0].outcome === 'success';
  });
}

function status(arg) {
  const gate = 't1-macos-status';
  const exec = (cmd, args) => {
    const r = spawnSync(cmd, args, { cwd: REPO, encoding: 'utf8', timeout: GH_TIMEOUT_MS, maxBuffer: 64 * 1024 * 1024 });
    if (r.error || r.status !== 0) {
      const why = (r.stderr || String(r.error || '')).trim().split('\n')[0];
      lib.error(gate, cmd, lib.oneLine(`${cmd} ${args[0]} failed: ${why}`));
    }
    return r.stdout;
  };
  // Paginated list as one JSON object per line.
  const api = (url, jq) => {
    const text = exec('gh', ['api', '--paginate', `repos/{owner}/{repo}/actions/${url}`, '--jq', jq]);
    try {
      return text.split('\n').filter((l) => l.trim()).map((l) => JSON.parse(l));
    } catch (_) {
      return lib.error(gate, 'json', 'unparsable gh api output');
    }
  };

  const sha = arg || exec('git', ['rev-parse', 'HEAD']).trim();
  if (!/^[0-9a-f]{40}$/.test(sha)) lib.error(gate, 'args', 'sha must be 40 lower-case hex digits');
  const expected = loadLegs(gate);

  // By head_sha: `gh run list --workflow` needs the file on the default branch. A same-repo pull
  // request also creates a run, with every job skipped; it is never the one to read.
  const events = process.env.T1_EVIDENCE_FORK === '1' ? ['pull_request'] : ['push', 'workflow_dispatch'];
  const runs = api(`runs?head_sha=${sha}&per_page=100`,
    '.workflow_runs[] | {id, path, event, status, head_sha, created_at, run_attempt}')
    .filter((r) => String(r.path).startsWith(WORKFLOW) && events.includes(r.event) && r.head_sha === sha)
    .sort((a, b) => String(b.created_at).localeCompare(String(a.created_at)) || b.id - a.id);
  if (!runs.length) lib.fail(gate, 'missing', `no t1-macos run sha=${sha}`);
  const run = runs[0];
  const id = String(run.id);
  if (run.status !== 'completed') lib.fail(gate, 'pending', `run=${id} sha=${sha}`);

  const record = readRecord();
  const cite = `run=${id} attempt=${run.run_attempt} sha=${sha}`;
  if (!record) lib.fail(gate, 'missing', `no valid record ${cite}`);
  const reason = lib.oneLine(record.reason || '');
  // Only the exact non-code row is a skip: a non-code run whose job ran is an unexpected state.
  if (record.scope === 'non-code' && record.outcome === 'missing' && record.reason === NOT_REQUIRED) {
    lib.scopeSkip(gate, 'outcome=missing', reason, cite);
  }
  if (record.outcome === 'passed') lib.pass(gate, cite);
  lib.fail(gate, record.outcome, cite, reason);

  function readRecord() {
    const found = api(`runs/${id}/artifacts?per_page=100`, '.artifacts[] | {name, expired}');
    if (!found.some((a) => a.name === ARTIFACT && a.expired === false)) return null;
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 't1-macos-'));
    process.on('exit', () => fs.rmSync(dir, { recursive: true, force: true }));
    exec('gh', ['run', 'download', id, '-n', ARTIFACT, '-D', dir]);
    try {
      const r = JSON.parse(fs.readFileSync(path.join(dir, `${ARTIFACT}.json`), 'utf8'));
      return validRecord(r, { sha, run, expected }) ? r : null;
    } catch (_) {
      return null;
    }
  }
}

if (require.main === module) {
  const [command, arg] = process.argv.slice(2);
  if (command === 'report') report();
  else if (command === 'status') status(arg);
  else lib.error('t1-macos', 'args', 'usage: t1-macos.js report | status [sha]');
}
module.exports = { macosOutcome, validRecord, NOT_REQUIRED };
