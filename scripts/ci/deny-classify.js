'use strict';
// Classifies one `cargo deny --format json check <check>` run (ADR-013, C10).
// Usage: node deny-classify.js <check> <warn|deny> <rc> <stdout-file> <stderr-file>
// Prints annotations and "T1-GATE deny-<check> <PASS|WARN|FAIL|ERROR> ..."; exit 0/1/2.
// cargo-deny 0.21 writes JSON lines (type "diagnostic" | "log" | "summary") to stderr.

const fs = require('fs');
const { ghEscape, line } = require('./gate-lib.js');

const CHECKS = ['advisories', 'bans', 'licenses'];
const MODES = ['warn', 'deny'];
const MAX_ANNOTATIONS = 50;

// Codes that report a problem with the config itself, never a dependency finding.
const CONFIG_CODES = new Set([
  'custom',
  'unexpected-keys',
  'missing-keys',
  'deprecated',
  'unexpected-value',
  'parse',
  'unknown-term',
]);

// Codes observed / documented per check; unknown codes on an error severity are still findings.
const FINDING_CODES = {
  advisories: ['vulnerability', 'unmaintained', 'unsound', 'notice', 'yanked', 'index-failure', 'advisory-not-detected', 'unknown-advisory'],
  bans: ['banned', 'duplicate', 'skipped-by-root', 'wildcard', 'unmatched-skip', 'not-allowed', 'build-script-not-allowed', 'workspace-duplicate', 'path-bypassed', 'unmatched-bypass', 'allowed-by-wrapper', 'unmatched-wrapper', 'skipped', 'unused-wrapper'],
  licenses: ['rejected', 'accepted', 'unlicensed', 'no-license-field', 'parse-error', 'license-not-encountered', 'license-exception-not-encountered', 'missing-clarification-file', 'gather-failure', 'unmatched-license-allowance'],
};

function parseLines(text) {
  const json = [];
  const other = [];
  for (const raw of String(text || '').split('\n')) {
    const l = raw.trim();
    if (!l) continue;
    try {
      const v = JSON.parse(l);
      if (v && typeof v === 'object') json.push(v);
      else other.push(l);
    } catch {
      other.push(l);
    }
  }
  return { json, other };
}

function crateOf(d) {
  const g = d.fields && Array.isArray(d.fields.graphs) && d.fields.graphs[0];
  const k = g && g.Krate;
  return k && k.name ? `${k.name}@${k.version}` : '';
}

// Pure classifier. lines: combined stdout+stderr text. Returns {result, exit, annotations, detail}.
function classify({ check, mode, rc, lines }) {
  if (!CHECKS.includes(check) || !MODES.includes(mode) || !Number.isInteger(rc)) {
    return { result: 'ERROR', exit: 2, annotations: [], detail: `args check=${check} mode=${mode} rc=${rc}` };
  }
  const { json, other } = parseLines(lines);
  const toolErrors = [];
  const findings = [];
  for (const d of json) {
    const f = d.fields || {};
    if (d.type === 'log') {
      const level = String(f.level || '').toUpperCase();
      const msg = String(f.message || '');
      if (level === 'ERROR' || /failed to fetch advisory database/i.test(msg)) toolErrors.push(msg);
      continue;
    }
    if (d.type !== 'diagnostic') continue;
    const code = String(f.code || '');
    const sev = String(f.severity || '');
    if (CONFIG_CODES.has(code)) {
      toolErrors.push(`config ${code}: ${f.message || ''}`);
      continue;
    }
    if (sev !== 'error' && sev !== 'warning') continue;
    const known = FINDING_CODES[check].includes(code);
    if (!known && !f.message) {
      if (rc !== 0) toolErrors.push(`unknown diagnostic code '${code}' without message`);
      continue;
    }
    findings.push({ sev, code, message: String(f.message || ''), crate: crateOf(d) });
  }
  if (rc !== 0 && other.length) toolErrors.push(`non-JSON output: ${other[0]}`);

  if (toolErrors.length) {
    return { result: 'ERROR', exit: 2, annotations: [`::error::${ghEscape(`deny ${check}: ${toolErrors[0]}`)}`], detail: 'tool-error' };
  }
  if (rc !== 0 && findings.length === 0) {
    return { result: 'ERROR', exit: 2, annotations: [], detail: `non-zero exit ${rc} with no diagnostics` };
  }
  if (findings.length === 0) return { result: 'PASS', exit: 0, annotations: [], detail: 'findings=0' };

  const level = mode === 'deny' ? 'error' : 'warning';
  const annotations = findings.slice(0, MAX_ANNOTATIONS).map((f) =>
    `::${level}::${ghEscape(`${check}: ${f.code} ${f.crate ? f.crate + ' ' : ''}${f.message}`)}`);
  if (findings.length > MAX_ANNOTATIONS) {
    annotations.push(`::${level}::${ghEscape(`${check}: ${findings.length - MAX_ANNOTATIONS} more findings not annotated`)}`);
  }
  const detail = `findings=${findings.length}`;
  return mode === 'deny'
    ? { result: 'FAIL', exit: 1, annotations, detail }
    : { result: 'WARN', exit: 0, annotations, detail };
}

function readOpt(p) {
  try {
    return fs.readFileSync(p, 'utf8');
  } catch {
    return '';
  }
}

function main(argv) {
  const [check, mode, rcRaw, outFile, errFile] = argv;
  const rc = /^\d+$/.test(String(rcRaw)) ? Number(rcRaw) : NaN;
  const lines = `${readOpt(outFile)}\n${readOpt(errFile)}`;
  const r = classify({ check, mode, rc, lines });
  for (const a of r.annotations) process.stdout.write(a + '\n');
  process.stdout.write(line(`deny-${check}`, r.result, [r.detail]) + '\n');
  return r.exit;
}

if (require.main === module) process.exitCode = main(process.argv.slice(2));

module.exports = { classify, main };
