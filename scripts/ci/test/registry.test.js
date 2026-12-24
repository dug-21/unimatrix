'use strict';
const test = require('node:test');
const assert = require('node:assert');
const REGISTRY = require('../t1-registry.json');
const { PLATFORM_MODES } = require('../../../packages/unimatrix/lib/platform-modes.js');

const CLIENT_JOBS = ['node-hook-client', 'node-package', 'node-wiring-e2e', 'latency'];
const PLATFORMS = [['ubuntu', 'linux'], ['macos', 'darwin'], ['windows', 'win32']];
const platformOf = (os) => PLATFORMS.find(([prefix]) => os.startsWith(prefix))[1];

// Cells whose `modes` differ from the platform declaration (nan-031 ADR-004 #6071).
function modeProblems(registry, declared) {
  const cells = registry.jobs.filter((j) => CLIENT_JOBS.includes(j.id)).flatMap((j) => j.cells.map((c) => [j.id, c]));
  for (const c of registry.macos.cells) cells.push([registry.macos.job, c]);
  return cells
    .filter(([, c]) => JSON.stringify(c.modes) !== JSON.stringify(declared[platformOf(c.os)]))
    .map(([id, c]) => `${id} (os=${c.os}, node=${c.node})`);
}

test('WG-02 registry v2: one scope job, known modes, macOS only under its own key', () => {
  assert.strictEqual(REGISTRY.version, 2);
  assert.deepStrictEqual(REGISTRY.jobs.filter((j) => j.mode === 'scope').map((j) => j.id), ['scope']);
  for (const j of REGISTRY.jobs) {
    assert.ok(['scope', 'gating', 'warn', 'report-only'].includes(j.mode), j.id);
    assert.ok(j.cells.length && !j.cells.some((c) => c.os.startsWith('macos')), j.id);
  }
  const { workflow, job, cells } = REGISTRY.macos;
  assert.deepStrictEqual([workflow, job], ['t1-macos.yml', 'macos-remote']);
  const both = ['node-hook-client', 'node-package'];
  assert.deepStrictEqual(cells, [['18', []], ['20', ['node-wiring-e2e']], ['22', ['latency']], ['24', ['node-wiring-e2e']]]
    .map(([node, more]) => ({ os: 'macos-latest', node, modes: ['remote'], suites: [...both, ...more] })));
});

test('WG-03 every client cell has the modes the client declares for its OS', () => {
  assert.deepStrictEqual(modeProblems(REGISTRY, PLATFORM_MODES), []);
});

test('WG-03 control: a changed cell or declaration is named', () => {
  const copy = JSON.parse(JSON.stringify(REGISTRY));
  copy.jobs.find((j) => j.id === 'latency').cells.find((c) => c.os === 'windows-latest').modes = ['local', 'remote'];
  assert.deepStrictEqual(modeProblems(copy, PLATFORM_MODES), ['latency (os=windows-latest, node=22)']);
  const changed = modeProblems(REGISTRY, { ...PLATFORM_MODES, darwin: ['local', 'remote'] });
  assert.deepStrictEqual(changed, ['18', '20', '22', '24'].map((n) => `macos-remote (os=macos-latest, node=${n})`));
});
