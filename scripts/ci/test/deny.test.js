'use strict';
// Selftest for deny-classify.js + deny.sh (C10). Cases D-1..D-10 from test-plan/cargo-deny.md.
// Inputs mirror real cargo-deny 0.21.0 `--format json` stderr lines (captured 2026-12-01).
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { classify } = require('../deny-classify.js');

const diag = (code, message, severity = 'error', name = 'h2') =>
  JSON.stringify({
    type: 'diagnostic',
    fields: { code, message, severity, labels: [], graphs: [{ Krate: { name, version: '0.4.1' } }] },
  });
const summary = (check, errors) =>
  JSON.stringify({ type: 'summary', fields: { [check]: { errors, helps: 0, notes: 0, warnings: 0 } } });
const log = (message) => JSON.stringify({ type: 'log', fields: { level: 'ERROR', message, timestamp: 't' } });

const ADV = [diag('vulnerability', 'h2 unbounded empty DATA frames'), summary('advisories', 1)].join('\n');
const BANS = [diag('banned', 'crate is explicitly banned', 'error', 'paste'), summary('bans', 1)].join('\n');
const LIC = [diag('unlicensed', 'unimatrix-server = 0.12.1 is unlicensed'), summary('licenses', 1)].join('\n');
const DB_FAIL = log('failed to fetch advisory database https://github.com/rustsec/advisory-db with cli: failed to clone');
const CFG_PARSE = log("failed to parse config from 'scripts/ci/deny.toml': expected a right bracket");
const CFG_KEYS = [
  JSON.stringify({ type: 'diagnostic', fields: { code: 'unexpected-keys', message: 'found 1 unexpected keys', severity: 'error', labels: [] } }),
  log("failed to deserialize config from 'scripts/ci/deny.toml'"),
].join('\n');

test('D-1 advisory finding, warn -> WARN 0 with warning annotation', () => {
  const r = classify({ check: 'advisories', mode: 'warn', rc: 1, lines: ADV });
  assert.strictEqual(r.result, 'WARN');
  assert.strictEqual(r.exit, 0);
  assert.strictEqual(r.annotations.length, 1);
  assert.match(r.annotations[0], /^::warning::advisories: vulnerability h2@0\.4\.1 /);
});

test('D-2 advisory finding, deny -> FAIL 1 with error annotation', () => {
  const r = classify({ check: 'advisories', mode: 'deny', rc: 1, lines: ADV });
  assert.strictEqual(r.result, 'FAIL');
  assert.strictEqual(r.exit, 1);
  assert.match(r.annotations[0], /^::error::advisories: vulnerability/);
});

test('D-3 bans finding, warn -> WARN', () => {
  const r = classify({ check: 'bans', mode: 'warn', rc: 1, lines: BANS });
  assert.strictEqual(r.result, 'WARN');
  assert.strictEqual(r.exit, 0);
});

test('D-4 licenses finding, warn -> WARN (bitmask rc 4)', () => {
  const r = classify({ check: 'licenses', mode: 'warn', rc: 4, lines: LIC });
  assert.strictEqual(r.result, 'WARN');
  assert.strictEqual(r.exit, 0);
});

test('D-5 non-zero exit with no diagnostics -> ERROR 2 (both modes)', () => {
  for (const mode of ['warn', 'deny']) {
    const r = classify({ check: 'bans', mode, rc: 1, lines: summary('bans', 0) });
    assert.strictEqual(r.result, 'ERROR');
    assert.strictEqual(r.exit, 2);
  }
  const clap = classify({ check: 'bans', mode: 'warn', rc: 2, lines: "error: unexpected argument '--config' found" });
  assert.strictEqual(clap.exit, 2);
});

test('D-6 advisory DB fetch failure -> ERROR 2 even in warn mode', () => {
  const r = classify({ check: 'advisories', mode: 'warn', rc: 1, lines: DB_FAIL });
  assert.strictEqual(r.result, 'ERROR');
  assert.strictEqual(r.exit, 2);
  assert.match(r.annotations[0], /failed to fetch advisory database/);
});

test('D-7 config parse / unknown-key error -> ERROR 2, not a finding', () => {
  for (const lines of [CFG_PARSE, CFG_KEYS]) {
    const r = classify({ check: 'licenses', mode: 'warn', rc: 1, lines });
    assert.strictEqual(r.result, 'ERROR');
    assert.strictEqual(r.exit, 2);
  }
});

test('D-8 rc 0 and no diagnostics -> PASS', () => {
  const r = classify({ check: 'bans', mode: 'deny', rc: 0, lines: summary('bans', 0) });
  assert.strictEqual(r.result, 'PASS');
  assert.strictEqual(r.exit, 0);
});

test('classifier: :: in message is escaped (R-24) and annotations capped', () => {
  const many = Array.from({ length: 60 }, (_, i) => diag('rejected', `x::y ${i}`, 'error', `c${i}`)).join('\n');
  const r = classify({ check: 'licenses', mode: 'warn', rc: 4, lines: many });
  assert.strictEqual(r.annotations.length, 51);
  assert.ok(r.annotations.every((a) => !/x::y/.test(a)));
  assert.match(r.detail, /findings=60/);
});

// ---- deny.sh end-to-end with a fake `cargo` on PATH ----
const DENY_SH = path.join(__dirname, '..', 'deny.sh');

function runDeny(args, perCheck) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'deny-test-'));
  for (const [check, { rc, err }] of Object.entries(perCheck)) {
    fs.writeFileSync(path.join(dir, `${check}.err`), err);
    fs.writeFileSync(path.join(dir, `${check}.rc`), String(rc));
  }
  const fake = [
    '#!/usr/bin/env bash',
    'if [ "$1 $2" = "deny --version" ]; then echo "cargo-deny 0.21.0"; exit 0; fi',
    'check="${@: -1}"',
    `cat "${dir}/$check.err" >&2`,
    `exit "$(cat "${dir}/$check.rc")"`,
  ].join('\n');
  fs.writeFileSync(path.join(dir, 'cargo'), fake, { mode: 0o755 });
  const r = spawnSync('bash', [DENY_SH, ...args], {
    encoding: 'utf8',
    env: { ...process.env, PATH: `${dir}:${process.env.PATH}`, T1_OUT: path.join(dir, 'out') },
  });
  fs.rmSync(dir, { recursive: true, force: true });
  return r;
}

test('D-9 mixed: advisories WARN + bans ERROR + licenses PASS -> three markers, exit 2', () => {
  const r = runDeny(['warn', 'warn', 'warn'], {
    advisories: { rc: 1, err: ADV },
    bans: { rc: 1, err: summary('bans', 0) },
    licenses: { rc: 0, err: summary('licenses', 0) },
  });
  assert.strictEqual(r.status, 2, r.stdout + r.stderr);
  const markers = r.stdout.split('\n').filter((l) => l.startsWith('T1-GATE '));
  assert.deepStrictEqual(markers.map((m) => m.split(' ').slice(1, 3).join(' ')), [
    'deny-advisories WARN',
    'deny-bans ERROR',
    'deny-licenses PASS',
    'deny ERROR',
  ]);
  assert.match(markers[3], /advisories=WARN bans=ERROR licenses=PASS/);
});

test('deny.sh all warn findings -> final WARN, exit 0', () => {
  const r = runDeny(['warn', 'warn', 'warn'], {
    advisories: { rc: 1, err: ADV },
    bans: { rc: 1, err: BANS },
    licenses: { rc: 4, err: LIC },
  });
  assert.strictEqual(r.status, 0, r.stdout + r.stderr);
  assert.match(r.stdout.trim().split('\n').pop(), /^T1-GATE deny WARN /);
});

test('deny.sh one check promoted to deny -> FAIL exit 1', () => {
  const r = runDeny(['warn', 'deny', 'warn'], {
    advisories: { rc: 0, err: summary('advisories', 0) },
    bans: { rc: 1, err: BANS },
    licenses: { rc: 0, err: summary('licenses', 0) },
  });
  assert.strictEqual(r.status, 1, r.stdout + r.stderr);
  assert.match(r.stdout.trim().split('\n').pop(), /^T1-GATE deny FAIL /);
});

test('D-10 invalid mode -> ERROR exit 2', () => {
  const r = runDeny(['warn', 'block', 'warn'], {});
  assert.strictEqual(r.status, 2);
  assert.match(r.stdout.trim().split('\n').pop(), /^T1-GATE deny ERROR args mode 'block'/);
  const n = runDeny(['warn'], {});
  assert.strictEqual(n.status, 2);
});
