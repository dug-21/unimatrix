'use strict';
// nan-031 ADR-010 (#6105): scope, run readers and run grouping name the main branch in four places.
// NAME is the only literal in the tests; every other fixture takes T1_MAIN from t1-runs.js.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { REPO } = require('../test-support/git-fixture.js');

const NAME = 'canary/nan-031-main';

const PLACES = {
  'scripts/ci/change-base.sh': { find: /^.*\bT1_MAIN=.*$/gm, want: [`T1_MAIN=${NAME}`] },
  'scripts/ci/t1-runs.js': { find: /^.*\bT1_MAIN = .*$/gm, want: [`const T1_MAIN = '${NAME}';`] },
};
for (const [file, prefix] of [['t1.yml', 't1-'], ['t1-macos.yml', 't1-macos-']]) {
  PLACES[`.github/workflows/${file}`] = {
    find: /^ *(?:concurrency|group|cancel-in-progress):.*$/gm,
    want: [
      'concurrency:',
      `  group: ${prefix}\${{ github.ref == 'refs/heads/${NAME}' && github.sha || github.ref }}`,
      `  cancel-in-progress: \${{ github.ref != 'refs/heads/${NAME}' }}`,
    ],
  };
}

const read = (file) => fs.readFileSync(path.join(REPO, file), 'utf8');
const pinned = (file, text) => JSON.stringify(text.match(PLACES[file].find)) === JSON.stringify(PLACES[file].want);

for (const file of Object.keys(PLACES)) {
  test(`WG-05 ${file} names ${NAME}`, () => {
    assert.deepStrictEqual(read(file).match(PLACES[file].find), PLACES[file].want);
  });

  test(`WG-06 ${file}: changing, removing or repeating any one use fails`, () => {
    const text = read(file);
    for (const line of PLACES[file].want.filter((l) => l.includes(NAME))) {
      const at = line.lastIndexOf(NAME);
      const other = `${line.slice(0, at)}other${line.slice(at + NAME.length)}`;
      assert.strictEqual(text.split(line).length, 2, line);
      for (const copy of [other, '', `${line}\n${line}`]) {
        assert.ok(!pinned(file, text.replace(line, () => copy)), copy);
      }
    }
  });
}
