'use strict';
// t1-verdict (ADR-010): registry-driven aggregator over the workflow `needs` context.
// needs keys must equal the registry's gating ∪ warn jobs (exit 2); any non-success result
// fails (exit 1). Always writes $T1_OUT/t1-gates.json once needs and registry are valid.
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('./gate-lib.js');

const GATE = 't1-verdict';
const REPO = path.resolve(__dirname, '..', '..');
const COUNTED_MODES = new Set(['gating', 'warn']);
const RESULTS = new Set(['success', 'failure', 'cancelled', 'skipped']);

// Pure core. Returns {code, gates, missing, extra, bad, message}.
function verdict(needs, registry) {
  if (!needs || typeof needs !== 'object' || Array.isArray(needs)) {
    return { code: 2, message: 'T1_NEEDS is not an object' };
  }
  if (!registry || !Array.isArray(registry.jobs)) {
    return { code: 2, message: 'registry has no jobs array' };
  }
  const modes = new Map();
  for (const j of registry.jobs) {
    if (!j || typeof j.id !== 'string' || typeof j.mode !== 'string') {
      return { code: 2, message: 'registry job missing id/mode' };
    }
    modes.set(j.id, j.mode);
  }
  const expected = registry.jobs
    .filter((j) => COUNTED_MODES.has(j.mode) && j.id !== GATE)
    .map((j) => j.id);
  const actual = Object.keys(needs);
  const missing = expected.filter((id) => !actual.includes(id));
  const extra = actual.filter((id) => !expected.includes(id));
  if (missing.length || extra.length) {
    return { code: 2, missing, extra, message: 'needs != registry' };
  }
  const gates = expected.map((id) => {
    const r = needs[id] && needs[id].result;
    return { name: id, result: RESULTS.has(r) ? r : String(r), mode: modes.get(id) };
  });
  const bad = gates.filter((g) => g.result !== 'success');
  return {
    code: bad.length ? 1 : 0,
    gates,
    bad,
    missing,
    extra,
    message: bad.length ? `failing: ${bad.map((g) => g.name).join(',')}` : `${gates.length} gates success`,
  };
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
  };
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
    lib.error(GATE, 'registry', lib.ghEscape(`cannot load registry: ${e.message}`));
  }
  const v = verdict(needs, registry);
  if (v.code === 2) {
    if (v.missing && v.missing.length) console.log(`missing from needs: ${v.missing.join(' ')}`);
    if (v.extra && v.extra.length) console.log(`not in registry (gating|warn): ${v.extra.join(' ')}`);
    lib.error(GATE, 'registry', v.message);
  }
  const outDir = process.env.T1_OUT || path.join(REPO, 'target', 't1-out');
  const manifest = { version: 1, ...runMeta(), gates: v.gates };
  try {
    fs.mkdirSync(outDir, { recursive: true });
    fs.writeFileSync(path.join(outDir, 't1-gates.json'), JSON.stringify(manifest, null, 2) + '\n');
  } catch (e) {
    lib.error(GATE, 'write', lib.ghEscape(`cannot write t1-gates.json: ${e.message}`));
  }
  for (const g of v.gates) console.log(`${g.name.padEnd(20)} ${g.mode.padEnd(8)} ${g.result}`);
  const build = v.gates.find((g) => g.name === 'build');
  if (build && build.result !== 'success') {
    const skipped = v.gates.filter((g) => g.result === 'skipped').map((g) => g.name);
    console.log(`build failed: consumers skipped: ${skipped.join(', ') || 'none'}`);
  }
  if (v.code === 1) lib.fail(GATE, 'results', v.message);
  lib.pass(GATE, v.message);
}

if (require.main === module) main();
module.exports = { verdict };
