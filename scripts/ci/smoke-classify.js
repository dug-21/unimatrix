#!/usr/bin/env node
'use strict';
// smoke-classify: map pytest exit code + pytest-json-report to a T1-GATE verdict
// (ADR-010) and write smoke-timing.json. Fault signal is failed + error >= 1 (ADR-011).
// Usage: node smoke-classify.js <report.json> <pytest-rc> <gate> <wall_s> <timing-out.json>
const fs = require('fs');
const { execFileSync } = require('child_process');

function readReport(file) {
  try {
    return JSON.parse(fs.readFileSync(file, 'utf8'));
  } catch (_) {
    return null;
  }
}

function counts(report) {
  const s = (report && report.summary) || {};
  return {
    // pytest-json-report counts deselected items in `collected`; report the selected set.
    collected: Math.max(0, (s.collected || 0) - (s.deselected || 0)),
    passed: s.passed || 0,
    failed: s.failed || 0,
    error: s.error || 0,
    xfailed: s.xfailed || 0,
  };
}

// Pure classification: returns {verdict, code, check, detail}.
function classify({ rc, report }) {
  if (!report || typeof report !== 'object' || !report.summary) {
    return { verdict: 'ERROR', code: 2, check: 'report', detail: `no json report (rc=${rc})` };
  }
  const c = counts(report);
  if (rc === 0 && c.collected > 0) {
    return { verdict: 'PASS', code: 0, check: '', detail: `collected=${c.collected} passed=${c.passed} xfailed=${c.xfailed}` };
  }
  if (rc === 0) return { verdict: 'ERROR', code: 2, check: 'collect', detail: '0 collected' };
  if (rc === 1 && c.collected > 0 && c.failed + c.error >= 1) {
    return { verdict: 'FAIL', code: 1, check: 'tests', detail: `failed=${c.failed} error=${c.error}` };
  }
  if (rc === 1) return { verdict: 'ERROR', code: 2, check: 'session', detail: 'session abort (no failed/errored test)' };
  return { verdict: 'ERROR', code: 2, check: 'pytest', detail: `pytest exit ${rc}` };
}

function durations(report) {
  const tests = (report && Array.isArray(report.tests)) ? report.tests : [];
  return tests
    .map((t) => ({
      nodeid: t.nodeid,
      s: Number((['setup', 'call', 'teardown']
        .reduce((acc, k) => acc + ((t[k] && t[k].duration) || 0), 0)).toFixed(3)),
    }))
    .sort((a, b) => b.s - a.s);
}

function timing({ report, wall, sha, mark }) {
  const c = counts(report);
  return {
    sha, mark, collected: c.collected, passed: c.passed, failed: c.failed,
    xfailed: c.xfailed, wall_s: wall, durations: durations(report),
  };
}

function summaryMarkdown(t, gate) {
  const rows = t.durations.slice(0, 10).map((d) => `| \`${d.nodeid}\` | ${d.s} |`);
  return [
    `### ${gate}`, '',
    '| collected | passed | failed | xfailed | wall_s |', '|---|---|---|---|---|',
    `| ${t.collected} | ${t.passed} | ${t.failed} | ${t.xfailed} | ${t.wall_s} |`, '',
    '| slowest test | s |', '|---|---|', ...rows, '',
  ].join('\n');
}

function headSha() {
  try {
    return execFileSync('git', ['rev-parse', 'HEAD'], { encoding: 'utf8' }).trim();
  } catch (_) {
    return 'unknown';
  }
}

function main(argv) {
  const [file, rcArg, gate, wallArg, timingOut] = argv;
  const lib = require('./gate-lib.js');
  if (!file || rcArg === undefined || !gate || !timingOut) {
    lib.error(gate || 'infra-smoke', 'usage', 'smoke-classify.js <report> <rc> <gate> <wall_s> <timing-out>');
    return;
  }
  const rc = Number(rcArg);
  const report = readReport(file);
  if (report) {
    const t = timing({ report, wall: Number(wallArg) || 0, sha: headSha(), mark: process.env.INFRA_SMOKE_MARK || '' });
    fs.writeFileSync(timingOut, JSON.stringify(t, null, 2) + '\n');
    if (process.env.GITHUB_STEP_SUMMARY) {
      fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, summaryMarkdown(t, gate));
    }
  }
  const r = classify({ rc, report });
  const fn = { PASS: lib.pass, FAIL: lib.fail, ERROR: lib.error }[r.verdict];
  if (r.verdict === 'PASS') fn(gate, r.detail);
  else fn(gate, r.check, r.detail);
}

module.exports = { classify, timing, durations, counts };

if (require.main === module) main(process.argv.slice(2));
