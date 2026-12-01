'use strict';
// Size-ratchet findings (ADR-012 #6020, D-018, D-023, D-028).
// t1Findings: warn-mode T1 checks against the committed baseline.
// featureGate: Gate 3b check of files the feature created or grew.
const { rawLines, classifyAll, isTestNamed } = require('./classify');

const isPosInt = (v) => Number.isInteger(v) && v > 0;
const isNatInt = (v) => Number.isInteger(v) && v >= 0;

// Throws on any schema violation (CLI maps to ERROR exit 2).
function validateBaseline(b) {
  const bad = (m) => { throw new Error(`baseline invalid: ${m}`); };
  if (!b || typeof b !== 'object' || Array.isArray(b)) bad('not an object');
  if (b.version !== 1) bad('version must be 1');
  if (!b.limits || !isPosInt(b.limits.prod) || !isPosInt(b.limits.test)) bad('limits.prod/test must be positive integers');
  if (!b.files || typeof b.files !== 'object' || Array.isArray(b.files)) bad('files must be an object');
  for (const [p, e] of Object.entries(b.files)) {
    if (!e || (e.kind !== 'prod' && e.kind !== 'test') || !isNatInt(e.lines) || !isNatInt(e.inline_test_mods)) bad(`files entry ${p}`);
  }
  if (!Array.isArray(b.approved_raises)) bad('approved_raises must be an array');
  for (const a of b.approved_raises) {
    if (!a || typeof a.path !== 'string' || !isPosInt(a.issue) || !isPosInt(a.lines)) bad('approved_raises entry needs {path, issue: GH issue number, lines}');
  }
  return b;
}

function measure(paths, readFn) {
  const { kinds, inline, cfgTargets } = classifyAll(paths, readFn);
  const cur = {};
  for (const p of paths) cur[p] = { kind: kinds.get(p), lines: rawLines(readFn(p)), inline_test_mods: inline.get(p) };
  return { cur, cfgTargets };
}

const approved = (b, p, lines) => b.approved_raises.some((a) => a.path === p && isPosInt(a.issue) && a.lines >= lines);

function t1Findings(cur, baseline, baseBaseline, renames, cfgTargets = new Set()) {
  const L = baseline.limits;
  const out = [];
  const add = (file, rule, msg) => out.push({ file, rule, msg });
  for (const p of Object.keys(cur).sort()) {
    const c = cur[p];
    const e = baseline.files[p];
    const lim = L[c.kind];
    if (!e) {
      if (c.lines > lim) add(p, 'over-limit', `${p} ${c.kind} ${c.lines} > ${lim} (unlisted)`);
    } else {
      if (e.kind !== c.kind) add(p, 'kind-changed', `${p} kind ${e.kind} -> ${c.kind}`);
      if (c.lines > e.lines) add(p, 'grew', `${p} ${c.kind} ${c.lines} > baseline ${e.lines}`);
      if (c.lines <= lim) add(p, 'stale', `${p} ${c.kind} ${c.lines} <= ${lim}; remove baseline entry`);
      else if (c.lines < e.lines) add(p, 'not-tightened', `${p} ${c.lines} < baseline ${e.lines}; run --tighten`);
      if (c.inline_test_mods > e.inline_test_mods) add(p, 'r1-grew', `${p} inline cfg(test) mods ${c.inline_test_mods} > baseline ${e.inline_test_mods}`);
    }
    if (c.kind === 'test' && cfgTargets.has(p) && !isTestNamed(p)) add(p, 'test-module-name', `${p} cfg(test) module file is not test-named`);
  }
  for (const p of Object.keys(baseline.files).sort()) {
    if (!cur[p]) add(p, 'stale', `${p} baselined but deleted; remove baseline entry`);
  }
  if (baseBaseline) {
    const source = new Map([...renames].map(([o, n]) => [n, o]));
    for (const p of Object.keys(baseline.files).sort()) {
      const e = baseline.files[p];
      const old = baseBaseline.files[p] || (source.has(p) ? baseBaseline.files[source.get(p)] : undefined);
      if ((!old || e.lines > old.lines) && !approved(baseline, p, e.lines)) {
        add(p, 'unapproved-raise', `${p} baseline ${old ? 'raised ' + old.lines + ' -> ' : 'added at '}${e.lines} without approved_raises GH issue`);
      }
    }
  }
  return out;
}

// rows: nameStatusM output; linesAt(rev, path) -> number; returns {fail, info}.
function featureGate(rows, linesAt, base, cur, baseline) {
  const fail = [];
  const info = [];
  for (const r of rows) {
    if (r.status === 'D') continue;
    const c = cur[r.path];
    if (!c) continue;
    const created = r.status === 'A' || r.status === 'C';
    const renamed = r.status === 'R';
    const baseLines = created ? 0 : linesAt(base, renamed ? r.old : r.path);
    const lim = baseline.limits[c.kind];
    const grew = c.lines > baseLines;
    if ((created || grew) && c.lines > lim && !approved(baseline, r.path, c.lines)) {
      const how = created ? 'created' : `grew from ${baseLines}`;
      fail.push(`${r.path} ${c.kind} ${c.lines} > ${lim} (${how}); needs approved_raises with GH issue`);
    } else if (renamed && !grew) {
      info.push(`${r.old} -> ${r.path} rename, not a raise`);
    }
  }
  return { fail, info };
}

// Deterministic serialization: sorted keys, fixed field order, 2-space, trailing newline.
function serializeBaseline(b) {
  const files = {};
  for (const p of Object.keys(b.files).sort()) {
    const e = b.files[p];
    files[p] = { kind: e.kind, lines: e.lines, inline_test_mods: e.inline_test_mods };
  }
  const raises = b.approved_raises.map((a) => ({ path: a.path, issue: a.issue, lines: a.lines }));
  return JSON.stringify({ version: 1, limits: { prod: b.limits.prod, test: b.limits.test }, files, approved_raises: raises }, null, 2) + '\n';
}

function writeBaseline(cur, baseline) {
  const files = {};
  for (const p of Object.keys(cur)) if (cur[p].lines > baseline.limits[cur[p].kind]) files[p] = cur[p];
  return { ...baseline, files };
}

function tightenBaseline(cur, baseline) {
  const files = {};
  for (const [p, e] of Object.entries(baseline.files)) {
    const c = cur[p];
    if (!c || c.lines <= baseline.limits[c.kind]) continue;
    files[p] = c.lines < e.lines
      ? { kind: e.kind, lines: c.lines, inline_test_mods: Math.min(e.inline_test_mods, c.inline_test_mods) }
      : e;
  }
  return { ...baseline, files };
}

module.exports = { validateBaseline, measure, approved, t1Findings, featureGate, serializeBaseline, writeBaseline, tightenBaseline };
