'use strict';
const test = require('node:test');
const assert = require('node:assert');
const REGISTRY = require('../t1-registry.json');
const { PLATFORM_MODES } = require('../../../packages/unimatrix/lib/platform-modes.js');

const CLIENT_SUITES = ['node-hook-client', 'node-package', 'node-wiring-e2e'];
const CLIENT_JOBS = [...CLIENT_SUITES, ...CLIENT_SUITES.map((id) => `${id}-arm64`), 'latency'];
const ARM = 'ubuntu-22.04-arm';
const ARM_IDS = ['build', 'rust-test', 'infra-smoke', 'init-temp-home', 'node-wiring-local', 'parity-layer2', 'contract',
  'negative-proof', ...CLIENT_SUITES].map((id) => `${id}-arm64`);
const PLATFORMS = [['ubuntu', 'linux'], ['macos', 'darwin'], ['windows', 'win32']];
const platformOf = (os) => PLATFORMS.find(([prefix]) => os.startsWith(prefix))[1];

// Client jobs the registry lacks, and cells whose `modes` differ from the platform declaration (nan-031 ADR-004 #6071).
function modeProblems(registry, declared) {
  const cells = registry.jobs.filter((j) => CLIENT_JOBS.includes(j.id)).flatMap((j) => j.cells.map((c) => [j.id, c]));
  for (const c of registry.macos.cells) cells.push([registry.macos.job, c]);
  return CLIENT_JOBS.filter((id) => !registry.jobs.some((j) => j.id === id)).map((id) => `${id} not in registry`).concat(cells
    .filter(([, c]) => JSON.stringify(c.modes) !== JSON.stringify(declared[platformOf(c.os)]))
    .map(([id, c]) => `${id} (os=${c.os}, node=${c.node})`));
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
  const suites = ['node-hook-client', 'node-package', 'node-wiring-e2e'];
  assert.deepStrictEqual(cells, [['22', ['latency']], ['24', []]]
    .map(([node, more]) => ({ os: 'macos-latest', node, modes: ['remote'], suites: [...suites, ...more] })));
});

test('WG-03 every client cell has the modes the client declares for its OS', () => {
  assert.deepStrictEqual(modeProblems(REGISTRY, PLATFORM_MODES), []);
});

test('WG-03 control: a changed cell or declaration is named', () => {
  const copy = JSON.parse(JSON.stringify(REGISTRY));
  copy.jobs.find((j) => j.id === 'latency').cells.find((c) => c.os === 'windows-latest').modes = ['local', 'remote'];
  assert.deepStrictEqual(modeProblems(copy, PLATFORM_MODES), ['latency (os=windows-latest, node=22)']);
  const changed = modeProblems(REGISTRY, { ...PLATFORM_MODES, darwin: ['local', 'remote'] });
  assert.deepStrictEqual(changed, ['22', '24'].map((n) => `macos-remote (os=macos-latest, node=${n})`));
});

test('WG-03a control: a client job missing from the registry is named', () => {
  for (const id of CLIENT_JOBS) {
    const less = { ...REGISTRY, jobs: REGISTRY.jobs.filter((j) => j.id !== id) };
    assert.deepStrictEqual(modeProblems(less, PLATFORM_MODES), [`${id} not in registry`]);
  }
});

test('JG-1, JG-2 33 jobs, 45 cells; exactly the 11 arm64 gates and latency run on arm64', () => {
  const cells = REGISTRY.jobs.flatMap((j) => j.cells.map((c) => ({ ...c, id: j.id, mode: j.mode })));
  assert.deepStrictEqual([new Set(REGISTRY.jobs.map((j) => j.id)).size, REGISTRY.jobs.length, cells.length], [33, 33, 45]);
  const arm = cells.filter((c) => c.os === ARM);
  assert.deepStrictEqual(['gating', 'report-only'].map((m) => arm.filter((c) => c.mode === m).length), [14, 1]);
  assert.strictEqual(arm.length, 15);
  assert.deepStrictEqual(REGISTRY.jobs.filter((j) => j.id.endsWith('-arm64')).map((j) => j.id).sort(), [...ARM_IDS].sort());
  for (const c of cells) {
    if (ARM_IDS.includes(c.id)) assert.deepStrictEqual([c.os, c.mode], [ARM, 'gating'], c.id);
    else if (c.id !== 'latency') assert.ok(!c.os.includes('arm'), c.id);
  }
});

test('JG-3 each arm64 job has the Node versions of its x64 job on Linux', () => {
  const nodes = (id, linux) => REGISTRY.jobs.find((j) => j.id === id).cells.filter(linux).map((c) => c.node).sort();
  for (const id of ARM_IDS) {
    assert.deepStrictEqual(nodes(id, () => true), nodes(id.replace(/-arm64$/, ''), (c) => c.os.startsWith('ubuntu')), id);
  }
});

test('JG-4 only Node 22 and 24; single pins are 24, latency stays 22', () => {
  for (const j of REGISTRY.jobs) {
    const nodes = [...new Set(j.cells.map((c) => c.node))];
    if (j.id === 'latency') assert.deepStrictEqual([nodes, j.cells.length], [['22'], 3]);
    else if (CLIENT_JOBS.includes(j.id)) assert.deepStrictEqual(nodes, ['22', '24'], j.id);
    else assert.ok(nodes.length === 1 && [null, '24'].includes(nodes[0]), j.id);
  }
});
