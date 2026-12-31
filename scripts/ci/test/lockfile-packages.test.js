'use strict';
// #1228: rsa and sqlx-mysql must stay out of the root Cargo.lock. sqlx default features lock both
// without compiling them. Dependabot reads the lockfile; cargo-deny reads only the resolved graph.
// Root lockfile only: CI deletes product/research before every gate.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');
const { REPO } = require('../test-support/git-fixture.js');

const BANNED = ['rsa', 'sqlx-mysql'];

const packages = (text) => [...text.matchAll(/^name = "([^"]+)"\r?$/gm)].map((m) => m[1]);
const banned = (text) => packages(text).filter((name) => BANNED.includes(name));

const LOCK = fs.readFileSync(path.join(REPO, 'Cargo.lock'), 'utf8');

test('root Cargo.lock has no banned package', () => {
  assert.ok(packages(LOCK).includes('sqlx-sqlite'), 'sqlx-sqlite not found: Cargo.lock was not parsed');
  assert.deepStrictEqual(banned(LOCK), [],
    'use sqlx only through [workspace.dependencies], with default-features = false (#1228)');
});

for (const name of BANNED) {
  test(`a lockfile with ${name} is caught, and a similar name is not`, () => {
    const entry = (pkg) => `[[package]]\nname = "${pkg}"\nversion = "0.0.0"\n`;
    assert.deepStrictEqual(banned(`${entry('sqlx-sqlite')}\n${entry(name)}`), [name]);
    assert.deepStrictEqual(banned(entry(`${name}-x`)), []);
  });
}
