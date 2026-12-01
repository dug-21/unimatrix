#!/usr/bin/env node
'use strict';
// W0 size ratchet (ADR-012 #6020, D-018, D-023, D-028): crates/**/*.rs raw lines vs prod 500 / test 1,000,
// committed no-grow baseline as the only exemption.
// Usage:
//   check-rust-file-size.js [--mode warn|enforce] [--baseline <file>]   T1 check (gate size-ratchet)
//   check-rust-file-size.js --write-baseline | --tighten                 rewrite the baseline
//   check-rust-file-size.js --feature-gate <sha|auto> [--mode enforce]   Gate 3b (gate size-ratchet-gate)
// Exit 0 PASS/WARN, 1 FAIL, 2 ERROR (errors are never folded into WARN).
const fs = require('fs');
const path = require('path');
const lib = require('./gate-lib');
const g = require('./size-ratchet/git');
const F = require('./size-ratchet/findings');
const { rawLines } = require('./size-ratchet/classify');

const BASELINE_REL = 'scripts/ci/rust-size-baseline.json';

function parseArgs(argv) {
  const o = { mode: 'warn', write: false, tighten: false, featureGate: null, baseline: null };
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    const val = () => {
      if (i + 1 >= argv.length) throw new Error(`${a} needs a value`);
      return argv[++i];
    };
    if (a === '--mode') o.mode = val();
    else if (a === '--write-baseline') o.write = true;
    else if (a === '--tighten') o.tighten = true;
    else if (a === '--feature-gate') o.featureGate = val();
    else if (a === '--baseline') o.baseline = val();
    else throw new Error(`unknown argument ${a}`);
  }
  if (o.mode !== 'warn' && o.mode !== 'enforce') throw new Error(`--mode must be warn or enforce, got ${o.mode}`);
  return o;
}

function loadBaseline(file, { allowMissing = false } = {}) {
  let text;
  try {
    text = fs.readFileSync(file, 'utf8');
  } catch (e) {
    if (allowMissing && e.code === 'ENOENT') return null;
    throw new Error(`baseline unreadable: ${path.basename(file)}`);
  }
  let json;
  try {
    json = JSON.parse(text);
  } catch (e) {
    throw new Error('baseline invalid: malformed JSON');
  }
  return F.validateBaseline(json);
}

function summarize(findings, gate, verdict) {
  const rows = findings.map((f) => `| ${f.rule} | ${lib.ghEscape(f.file)} | ${lib.ghEscape(f.msg)} |`);
  const md = [`### ${gate}: ${verdict} (${findings.length} finding${findings.length === 1 ? '' : 's'})`, ''];
  if (rows.length) md.push('| rule | file | detail |', '|---|---|---|', ...rows);
  const text = md.join('\n') + '\n';
  process.stdout.write(text);
  if (process.env.GITHUB_STEP_SUMMARY) {
    try { fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, text); } catch (e) { /* summary is best-effort */ }
  }
}

function runFeatureGate(root, o, cur, baseline) {
  const GATE = 'size-ratchet-gate';
  let base;
  if (o.featureGate === 'auto') {
    g.fetchMain(root);
    base = g.mergeBase(root, 'origin/main', 'HEAD');
  } else {
    base = g.verifyCommit(root, o.featureGate);
  }
  console.log(`base: ${base} ${g.commitDate(root, base)}`);
  const rows = g.nameStatusM(root, base, 'HEAD');
  const linesAt = (rev, file) => {
    const t = g.showAt(root, rev, file);
    if (t === null) throw new Error(`cannot read ${file} at ${rev}`);
    return rawLines(t);
  };
  const r = F.featureGate(rows, linesAt, base, cur, baseline);
  for (const m of r.info) console.log(`info: ${lib.ghEscape(m)}`);
  for (const m of r.fail) console.log(`FAIL: ${lib.ghEscape(m)}`);
  if (r.fail.length) lib.fail(GATE, 'created-or-grown', `${r.fail.length} file(s) over limit`);
  lib.pass(GATE);
}

function runT1(root, o, cur, cfgTargets, baseline) {
  const GATE = 'size-ratchet';
  if (g.isShallow(root)) throw new Error('shallow clone; fetch-depth: 0 required');
  const base = g.mergeBase(root, 'origin/main', 'HEAD');
  const baseText = g.showAt(root, base, BASELINE_REL);
  let baseBaseline = null;
  if (baseText !== null) {
    try {
      baseBaseline = F.validateBaseline(JSON.parse(baseText));
    } catch (e) {
      throw new Error(`merge-base baseline invalid: ${e.message}`);
    }
  }
  const renames = new Map();
  for (const r of g.nameStatusM(root, base, 'HEAD')) if (r.status === 'R') renames.set(r.old, r.path);
  const f = F.t1Findings(cur, baseline, baseBaseline, renames, cfgTargets);
  if (o.mode === 'warn') for (const x of f) console.log(`::warning file=${lib.ghEscape(x.file)}::${lib.ghEscape(x.msg)}`);
  else for (const x of f) console.log(`::error file=${lib.ghEscape(x.file)}::${lib.ghEscape(x.msg)}`);
  const verdict = !f.length ? 'PASS' : o.mode === 'warn' ? 'WARN' : 'FAIL';
  summarize(f, GATE, verdict);
  if (!f.length) lib.pass(GATE);
  if (o.mode === 'warn') lib.warn(GATE, 'findings', `${f.length}`);
  lib.fail(GATE, 'findings', `${f.length}`);
}

function main() {
  let gate = 'size-ratchet';
  try {
    const o = parseArgs(process.argv.slice(2));
    if (o.featureGate) gate = 'size-ratchet-gate';
    const root = g.toplevel(process.cwd());
    const baselineFile = o.baseline ? path.resolve(o.baseline) : path.join(root, BASELINE_REL);
    const writing = o.write || o.tighten;
    const baseline = loadBaseline(baselineFile, { allowMissing: o.write })
      || { version: 1, limits: { prod: 500, test: 1000 }, files: {}, approved_raises: [] };
    const paths = g.lsFiles(root);
    const readFn = (() => {
      const cache = new Map();
      return (p) => {
        if (!cache.has(p)) {
          try {
            cache.set(p, fs.readFileSync(path.join(root, p), 'utf8'));
          } catch (e) {
            throw new Error(`unreadable file ${p}`);
          }
        }
        return cache.get(p);
      };
    })();
    const { cur, cfgTargets } = F.measure(paths, readFn);
    if (writing) {
      const next = o.write ? F.writeBaseline(cur, baseline) : F.tightenBaseline(cur, baseline);
      fs.writeFileSync(baselineFile, F.serializeBaseline(next));
      lib.pass(gate, o.write ? 'write-baseline' : 'tighten', `${Object.keys(next.files).length} entries`);
    }
    if (o.featureGate) runFeatureGate(root, o, cur, baseline);
    else runT1(root, o, cur, cfgTargets, baseline);
  } catch (e) {
    lib.error(gate, 'error', lib.ghEscape(e.message));
  }
}

main();
