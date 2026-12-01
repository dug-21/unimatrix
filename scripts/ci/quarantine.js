#!/usr/bin/env node
// Unit-test quarantine + serial-override validation for `just rust-test`
// (ADR-007 #6023, D-032).
//
// quarantine.json schema:
//   {"version": 1, "entries": [
//     {"binary_id": "<nextest binary-id>", "test": "<exact test name>",
//      "issue": <GitHub issue number, integer > 0>, "reason": "<non-empty>",
//      "added": "YYYY-MM-DD"}]}
// - (binary_id, test) must match exactly one test in `cargo nextest list`
//   (exact match, no prefixes). Integration tests use the `crate::file` id.
// - Doctests cannot be quarantined (they run under `cargo test --doc`).
// - A renamed test needs its entry updated, or validation exits 2.
// - nan-029 (flake detector) consumes this file plus target/nextest/ci/junit.xml.
//
// CLI (exit 0 ok, 2 config error):
//   node quarantine.js validate <quarantine.json> <nextest-list.json>
//        -> last stdout line "FILTERSET <expr>"
//   node quarantine.js overrides <nextest.toml>  -> JSON array of serial filters
//   node quarantine.js count < nextest-list.json -> number of test cases
'use strict';

const fs = require('fs');

class ConfigError extends Error {}

const DATE_RE = /^\d{4}-\d{2}-\d{2}$/;
const UNSAFE_RE = /[)&|\s]/;

function loadQuarantine(path) {
  let doc;
  try {
    doc = JSON.parse(fs.readFileSync(path, 'utf8'));
  } catch (e) {
    throw new ConfigError(`cannot read ${path}: ${e.message}`);
  }
  if (!doc || typeof doc !== 'object' || doc.version !== 1) {
    throw new ConfigError(`${path}: "version": 1 required`);
  }
  if (!Array.isArray(doc.entries)) {
    throw new ConfigError(`${path}: "entries" must be an array`);
  }
  return { entries: doc.entries };
}

function countMatches(listJson, binaryId, test) {
  const suites = (listJson && listJson['rust-suites']) || {};
  let n = 0;
  for (const suite of Object.values(suites)) {
    if (suite['binary-id'] !== binaryId) continue;
    const cases = suite.testcases || {};
    if (Object.prototype.hasOwnProperty.call(cases, test)) n += 1;
  }
  return n;
}

function countTests(listJson) {
  const suites = (listJson && listJson['rust-suites']) || {};
  let n = 0;
  for (const suite of Object.values(suites)) n += Object.keys(suite.testcases || {}).length;
  return n;
}

function buildFilterset(entries) {
  if (!entries.length) return 'all()';
  return entries
    .map((e) => {
      if (UNSAFE_RE.test(e.binary_id) || UNSAFE_RE.test(e.test)) {
        throw new ConfigError(`unsafe characters in ${e.binary_id} / ${e.test}`);
      }
      return `not (binary_id(=${e.binary_id}) & test(=${e.test}))`;
    })
    .join(' & ');
}

function validateEntries(entries, listJson) {
  const errors = [];
  const seen = new Set();
  entries.forEach((e, i) => {
    const tag = `entry ${i}`;
    if (!e || typeof e !== 'object') {
      errors.push(`${tag}: not an object`);
      return;
    }
    const label = `${tag} (${e.binary_id} ${e.test})`;
    if (typeof e.issue !== 'number' || !Number.isInteger(e.issue) || e.issue <= 0) {
      errors.push(`${label}: issue must be integer > 0`);
    }
    if (typeof e.reason !== 'string' || !e.reason.trim()) errors.push(`${label}: reason empty`);
    if (typeof e.binary_id !== 'string' || !e.binary_id || typeof e.test !== 'string' || !e.test) {
      errors.push(`${label}: binary_id and test required`);
      return;
    }
    if (UNSAFE_RE.test(e.binary_id) || UNSAFE_RE.test(e.test)) {
      errors.push(`${label}: binary_id/test may not contain ')', '&', '|' or whitespace`);
    }
    if (typeof e.added !== 'string' || !DATE_RE.test(e.added)) {
      errors.push(`${label}: added must be YYYY-MM-DD`);
    }
    const key = `${e.binary_id}\u0000${e.test}`;
    if (seen.has(key)) errors.push(`${label}: duplicate entry`);
    seen.add(key);
    const n = countMatches(listJson, e.binary_id, e.test);
    if (n !== 1) errors.push(`${label}: (binary_id,test) matches ${n} tests (need exactly 1)`);
  });
  const filterset = errors.length ? null : buildFilterset(entries);
  return { errors, filterset };
}

function unquote(v) {
  const t = v.trim();
  const m = t.match(/^'([^']*)'$/) || t.match(/^"((?:[^"\\]|\\.)*)"$/);
  if (!m) throw new ConfigError(`unsupported value: ${t}`);
  return m[1];
}

// Minimal scan of [[profile.ci.overrides]] blocks: filter + test-group.
function parseOverrides(tomlText) {
  const out = [];
  let cur = null;
  tomlText.split(/\r?\n/).forEach((raw, idx) => {
    const line = raw.trim();
    if (!line || line.startsWith('#')) return;
    if (line.startsWith('[')) {
      cur = null;
      if (line === '[[profile.ci.overrides]]') {
        cur = { filter: null, group: null, line: idx + 1 };
        out.push(cur);
      }
      return;
    }
    if (!cur) return;
    const m = line.match(/^(filter|test-group)\s*=\s*(.+)$/);
    if (!m) return;
    if (m[1] === 'filter') cur.filter = unquote(m[2]);
    else cur.group = unquote(m[2]);
  });
  return out;
}

function validateOverrides(overrides, countFn) {
  const errors = [];
  for (const o of overrides) {
    if (o.group !== 'serial') continue;
    if (!o.filter) {
      errors.push(`override at line ${o.line}: missing filter`);
      continue;
    }
    const n = countFn(o.filter);
    if (n < 0) errors.push(`override ${o.filter}: nextest list failed`);
    else if (n === 0) errors.push(`override filter ${o.filter} matches 0 tests`);
  }
  return errors;
}

// Mirrors classify_rc in rust-test.sh (FR-57).
function classifyNextestExit(rc) {
  if (rc === 0) return 'ok';
  if (rc === 100 || rc === 101) return 'FAIL';
  return 'ERROR';
}

function main(argv) {
  const [cmd, a, b] = argv;
  try {
    if (cmd === 'validate' && a && b) {
      const { entries } = loadQuarantine(a);
      let listJson;
      try {
        listJson = JSON.parse(fs.readFileSync(b, 'utf8'));
      } catch (e) {
        throw new ConfigError(`cannot read nextest list ${b}: ${e.message}`);
      }
      const { errors, filterset } = validateEntries(entries, listJson);
      if (errors.length) {
        errors.forEach((e) => console.log(`quarantine: ${e}`));
        return 2;
      }
      console.log(`quarantined=${entries.length}`);
      console.log(`FILTERSET ${filterset}`);
      return 0;
    }
    if (cmd === 'overrides' && a) {
      const ovs = parseOverrides(fs.readFileSync(a, 'utf8'));
      console.log(JSON.stringify(ovs.filter((o) => o.group === 'serial')));
      return 0;
    }
    if (cmd === 'count') {
      console.log(countTests(JSON.parse(fs.readFileSync(0, 'utf8'))));
      return 0;
    }
    console.log('usage: quarantine.js validate <q.json> <list.json> | overrides <toml> | count');
    return 2;
  } catch (e) {
    console.log(`quarantine: ${e.message}`);
    return 2;
  }
}

module.exports = {
  ConfigError,
  loadQuarantine,
  validateEntries,
  parseOverrides,
  validateOverrides,
  buildFilterset,
  countMatches,
  countTests,
  classifyNextestExit,
  main,
};

if (require.main === module) process.exitCode = main(process.argv.slice(2));
