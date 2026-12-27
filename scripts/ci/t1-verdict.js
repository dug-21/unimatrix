'use strict';
// t1-verdict (ADR-010 #6285): registry-driven aggregator over the workflow `needs` context.
// needs keys must equal the registry's scope, gating and warn jobs (exit 2). Then a closed table:
//   scope success, code 'true',    no carry,       every gate success -> 0 PASS
//   scope success, code 'false',   no carry,       every gate skipped -> 0 SCOPE-SKIP (this exit code is the required check)
//   scope success, code 'carried', complete carry, every gate skipped -> 0 CARRIED, naming the source run;
//     only on a push, with a base, in the attempt whose scope job chose the source (nan-033 ADR-003 #6277)
//   anything else                                                     -> 1 FAIL, cause named
// `carry` is not checked against GitHub here; the readers check the source run.
// Always writes $T1_OUT/t1-gates.json once needs and registry are valid.
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');
const { T1_MAIN, SHA_RE, parseCarry } = require('./t1-runs.js');

const GATE = 't1-verdict';
const REPO = path.resolve(__dirname, '..', '..');
const MODES = new Set(['scope', 'gating', 'warn', 'report-only']);
const BUILDS = ['build', 'build-arm64'];
const PROOFS = ['negative-proof', 'negative-proof-arm64'];

const orNull = (v) => (v === undefined ? null : v);
const filled = (v) => typeof v === 'string' && v !== '';
const names = (gates) => gates.map((g) => g.name).join(',');

function registryProblem(registry) {
  if (!registry || registry.version !== 2) return 'registry version is not 2';
  if (!Array.isArray(registry.jobs)) return 'registry has no jobs array';
  for (const j of registry.jobs) {
    if (!j || typeof j.id !== 'string' || typeof j.mode !== 'string') return 'registry job missing id/mode';
    if (!MODES.has(j.mode)) return `registry job ${j.id} has unknown mode ${j.mode}`;
  }
  if (registry.jobs.filter((j) => j.mode === 'scope').length !== 1) return 'registry needs exactly one scope job';
  return null;
}

const output = (needs, id, key) => ((needs[id] || {}).outputs || {})[key];

// Pure (nan-031 ADR-008 #6229): the run is warm only if both builds had an exact cache hit.
function cacheStates(needs) {
  const cache_builds = {};
  for (const id of BUILDS) {
    const hit = output(needs, id, 'cache-hit');
    if (hit === undefined || hit === null || hit === '') cache_builds[id] = 'unknown';
    else cache_builds[id] = hit === 'true' ? 'warm' : 'cold';
  }
  const states = Object.values(cache_builds);
  return { cache: ['unknown', 'cold'].find((s) => states.includes(s)) || 'warm', cache_builds };
}

// Pure: did a negative-proof job run the full proof? null unless the jobs recorded it.
function fullProof(needs) {
  const ran = PROOFS.map((id) => output(needs, id, 'full-proof'));
  if (ran.includes('true')) return true;
  return ran.every((v) => v === 'false') ? false : null;
}

// Pure: the row of a shortened run. The attempt is tested last: its message is right only if nothing else is wrong.
function decideCarried(scope, gates, carry, run) {
  const fail = (message, bad = []) => ({ code: 1, outcome: 'fail', bad, message });
  const ran = gates.filter((g) => g.result !== 'skipped');
  if (ran.length) return fail(`ran in a shortened run: ${names(ran)}`, ran);
  const c = parseCarry(carry);
  if (!c) return fail('scope named no complete source');
  if (typeof scope.base !== 'string' || !SHA_RE.test(scope.base)) return fail('scope named a source without a base');
  if (run.event !== 'push') return fail('shortened run on an event other than push');
  if (!Number.isSafeInteger(run.run_attempt) || run.run_attempt < 1) return fail('run attempt unknown');
  if (c.decided_attempt !== run.run_attempt) {
    return fail(`scope result is from attempt ${c.decided_attempt}; use "Re-run all jobs" or dispatch T1`);
  }
  return { code: 0, outcome: 'carried', bad: [], message: `source=${c.run_id} attempt=${c.attempt} source_sha=${c.sha}` };
}

// Pure: the closed table. `carry` is the raw scope output, `run` is {event, run_attempt}.
// Returns {code, outcome, bad, message}.
function decide(scope, gates, carry, run) {
  const not = (want) => gates.filter((g) => g.result !== want);
  if (scope.result === 'success' && scope.code === 'carried') return decideCarried(scope, gates, carry, run);
  if (scope.result === 'success' && carry !== undefined && carry !== null && carry !== '') {
    return { code: 1, outcome: 'fail', bad: [], message: 'scope named a source together with another code value' };
  }
  if (scope.result === 'success' && scope.code === 'true') {
    const bad = not('success');
    if (bad.length) return { code: 1, outcome: 'fail', bad, message: `failing: ${names(bad)}` };
    return { code: 0, outcome: 'full', bad, message: `${gates.length} gates success` };
  }
  if (scope.result === 'success' && scope.code === 'false') {
    const bad = not('skipped');
    if (bad.length) return { code: 1, outcome: 'fail', bad, message: `ran on a non-code change: ${names(bad)}` };
    if (!filled(scope.base) || !filled(scope.reason)) {
      return { code: 1, outcome: 'fail', bad, message: 'scope reported non-code without a base or reason' };
    }
    return { code: 0, outcome: 'scope-skip', bad, message: `base=${scope.base} reason=${scope.reason}` };
  }
  let message = 'scope reported no valid code value';
  if (scope.result !== 'success') {
    message = `scope ${scope.result}${scope.guard ? `; one-method-guard: ${scope.guard}` : ''}`;
  }
  return { code: 1, outcome: 'fail', bad: not('success'), message };
}

// Pure core. Returns {code, outcome, scope, carry, cache, cache_builds, full_proof, gates, bad, missing, extra, message}.
// Without `run` ({event, run_attempt}) a shortened run is never green.
function verdict(needs, registry, run = {}) {
  if (!needs || typeof needs !== 'object' || Array.isArray(needs)) {
    return { code: 2, message: 'T1_NEEDS is not an object' };
  }
  const problem = registryProblem(registry);
  if (problem) return { code: 2, message: problem };
  const expected = registry.jobs.filter((j) => j.mode !== 'report-only' && j.id !== GATE);
  const ids = expected.map((j) => j.id);
  const actual = Object.keys(needs);
  const missing = ids.filter((id) => !actual.includes(id));
  const extra = actual.filter((id) => !ids.includes(id));
  if (missing.length || extra.length) {
    return { code: 2, missing, extra, message: 'needs != registry' };
  }
  const resultOf = (id) => String(needs[id] ? needs[id].result : undefined);
  const scopeId = expected.find((j) => j.mode === 'scope').id;
  const out = (needs[scopeId] && needs[scopeId].outputs) || {};
  const scope = {
    result: resultOf(scopeId), code: orNull(out.code), base: orNull(out.base), reason: orNull(out.reason), guard: orNull(out.guard),
  };
  const gates = expected.filter((j) => j.mode !== 'scope').map((j) => ({ name: j.id, result: resultOf(j.id), mode: j.mode }));
  return { ...decide(scope, gates, out.carry, run), scope, carry: parseCarry(out.carry), ...cacheStates(needs), full_proof: fullProof(needs), gates, missing, extra };
}

function attemptOf(text) {
  const n = /^[1-9][0-9]*$/.test(text || '') ? Number(text) : NaN;
  return Number.isSafeInteger(n) ? n : null;
}

function runMeta() {
  let sha = process.env.GITHUB_SHA;
  if (!sha) {
    const r = spawnSync('git', ['rev-parse', 'HEAD'], { cwd: REPO, encoding: 'utf8' });
    sha = r.status === 0 ? r.stdout.trim() : 'unknown';
  }
  return {
    sha,
    run_id: process.env.GITHUB_RUN_ID || 'local',
    event: process.env.GITHUB_EVENT_NAME || 'local',
    run_attempt: attemptOf(process.env.GITHUB_RUN_ATTEMPT),
  };
}

function report(v, sha) {
  const s = v.scope;
  console.log(`scope ${lib.oneLine(s.result)} code=${lib.oneLine(s.code)} base=${lib.oneLine(s.base)} reason=${lib.oneLine(s.reason)}`);
  for (const g of v.gates) console.log(`${g.name.padEnd(24)} ${g.mode.padEnd(8)} ${lib.oneLine(g.result)}`);
  console.log(`cache ${v.cache} (${BUILDS.map((id) => `${id} ${v.cache_builds[id]}`).join(', ')})`);
  console.log(`full negative-proof ${v.full_proof === null ? 'unknown' : v.full_proof}`);
  if (s.guard) console.log(`one-method-guard: ${lib.oneLine(s.guard)}`);
  for (const id of BUILDS) {
    const build = v.gates.find((g) => g.name === id);
    if (!build || ['success', 'skipped'].includes(build.result)) continue;
    const skipped = v.gates.filter((g) => g.result === 'skipped' && g.name.endsWith('-arm64') === id.endsWith('-arm64'));
    console.log(`${id} failed: consumers skipped: ${skipped.map((g) => g.name).join(', ') || 'none'}`);
  }

  const summary = [`### T1: ${v.outcome}`, ''];
  if (v.outcome === 'scope-skip') {
    summary.push(`No gate ran: non-code change. Base ${lib.codeText(s.base)}, reason ${lib.codeText(s.reason)}.`);
  } else if (v.outcome === 'carried') {
    const c = v.carry;
    console.log(`no gate ran here: run ${c.run_id} attempt ${c.attempt} (sha ${c.sha}) is the evidence for ${lib.oneLine(sha)}`);
    summary.push(`No gate ran here. The evidence is full run ${lib.codeText(c.run_id)}, attempt ${lib.codeText(c.attempt)}, on `
      + `${lib.codeText(c.sha)}. This run confirms it for ${lib.codeText(sha)}.`);
  } else {
    summary.push(lib.codeText(v.message));
  }
  if (s.guard) summary.push('', `one-method-guard: ${lib.codeText(s.guard)}`);
  if (v.outcome === 'scope-skip' && process.env.GITHUB_EVENT_NAME === 'push' && process.env.GITHUB_REF === `refs/heads/${T1_MAIN}`) {
    const note = `This is not the state of ${T1_MAIN}. Run: just t1-main-status`;
    console.log(note);
    summary.push('', note);
  }
  lib.appendSummary(summary);
}

function main() {
  let needs;
  try {
    needs = JSON.parse(process.env.T1_NEEDS || '');
  } catch (_) {
    lib.error(GATE, 'needs', 'T1_NEEDS missing or invalid JSON');
  }
  const regPath = process.env.T1_REGISTRY || path.join(__dirname, 't1-registry.json');
  let registry;
  try {
    registry = JSON.parse(fs.readFileSync(regPath, 'utf8'));
  } catch (e) {
    lib.error(GATE, 'registry', lib.oneLine(`cannot load registry: ${e.message}`));
  }
  const meta = runMeta();
  const v = verdict(needs, registry, meta);
  if (v.code === 2) {
    if (v.missing && v.missing.length) console.log(`missing from needs: ${v.missing.join(' ')}`);
    if (v.extra && v.extra.length) console.log(`not in registry (scope|gating|warn): ${lib.oneLine(v.extra.join(' '))}`);
    lib.error(GATE, 'registry', lib.oneLine(v.message));
  }
  const outDir = process.env.T1_OUT || path.join(REPO, 'target', 't1-out');
  const manifest = {
    version: 2, outcome: v.outcome, ...meta, scope: v.scope, carry: v.carry,
    cache: v.cache, cache_builds: v.cache_builds, full_proof: v.full_proof, gates: v.gates,
  };
  try {
    fs.mkdirSync(outDir, { recursive: true });
    fs.writeFileSync(path.join(outDir, 't1-gates.json'), JSON.stringify(manifest, null, 2) + '\n');
  } catch (e) {
    lib.error(GATE, 'write', lib.oneLine(`cannot write t1-gates.json: ${e.message}`));
  }
  report(v, meta.sha);
  const message = lib.oneLine(v.message);
  if (v.code === 1) lib.fail(GATE, 'results', message);
  if (v.outcome === 'scope-skip') {
    console.log(lib.line(GATE, 'SCOPE-SKIP', [message]));
    process.exit(0);
  }
  if (v.outcome === 'carried') {
    console.log(lib.line(GATE, 'CARRIED', [`${message} sha=${lib.oneLine(meta.sha)}`]));
    process.exit(0);
  }
  lib.pass(GATE, message);
}

if (require.main === module) main();
module.exports = { verdict, cacheStates, fullProof };
