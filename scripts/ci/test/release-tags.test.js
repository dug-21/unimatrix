'use strict';
// Runs the static release.yml tag check, so T1 gates it (#1209).
const test = require('node:test');
const assert = require('node:assert');
const path = require('path');
const { spawnSync } = require('child_process');

const SCRIPT = path.resolve(__dirname, '../../../product/test/infra-001/scripts/release-tag-parity-test.sh');

test('release-tag-parity-test.sh passes', () => {
  const r = spawnSync('bash', [SCRIPT], { encoding: 'utf8' });
  assert.strictEqual(r.status, 0, `status=${r.status} error=${r.error}\n${r.stdout}\n${r.stderr}`);
});
