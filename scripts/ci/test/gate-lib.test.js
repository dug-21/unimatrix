'use strict';
const test = require('node:test');
const assert = require('node:assert');
const path = require('path');
const { spawnSync } = require('child_process');
const lib = require('../gate-lib.js');
const ESC_NAMES = require('../test-support/esc-names.js');

test('SC-32 escName prints the same text as esc_path', () => {
  for (const [name, want] of ESC_NAMES) assert.strictEqual(lib.escName(name), want);
});

test('oneLine cuts; codeText is inert in a table row', () => {
  assert.strictEqual(lib.oneLine('x'.repeat(400)).length, 300);
  assert.strictEqual(lib.oneLine('a\nb', 4), 'a\\x0');
  assert.strictEqual(lib.oneLine(null), 'null');
  assert.strictEqual(lib.codeText('a|`b`\n'), '`a??b?\\x0a`');
});

test('VC-19 scopeSkip prints the marker and exits 3', () => {
  const r = spawnSync(process.execPath, ['-e', `require(${JSON.stringify(path.join(__dirname, '..', 'gate-lib.js'))}).scopeSkip('x', 'a')`], { encoding: 'utf8' });
  assert.deepStrictEqual([r.status, r.stdout], [3, 'T1-GATE x SCOPE-SKIP a\n']);
});
