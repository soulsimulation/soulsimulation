import test from 'node:test';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { read, split, wall } from './facts-split.mjs';

const SCRIPT = fileURLToPath(new URL('./facts-split.mjs', import.meta.url));
const TIMES = fileURLToPath(new URL('./facts-times.json', import.meta.url));
const times = JSON.parse(readFileSync(TIMES, 'utf8'));
const part = (k, n, list, ...extra) => execFileSync(process.execPath, [SCRIPT, k, n, TIMES, ...extra].map(String), { input: list, encoding: 'utf8' }).split('\n').filter(Boolean);

test('the parts together hold each test once, in the order given, those with no time of their own too', () => {
  const paths = [...Object.keys(times.seconds), ...Array.from({ length: 40 }, (_, i) => `new::test_${i}`)].sort();
  const list = paths.map((p, i) => `tests/${i % 3 ? 'eden' : 'mars'}.rs\t${p}\n`).join('');
  for (const [n, ...extra] of [[1], [4, 300, 245], [9]]) {
    const parts = Array.from({ length: n }, (_, k) => part(k, n, list, ...extra));
    assert.deepEqual(parts.flat().sort(), paths);
    for (const p of parts) assert.deepEqual(p, [...p].sort());
    assert.ok(parts.every(p => p.length), 'no leg is empty');
  }
});

test('the longest tests go to different legs, and a leg with other steps gets less', () => {
  const t = (path, s, binary = 'tests/eden.rs') => ({ path, binary, seconds: s });
  const parts = split([t('a', 600), t('b', 30), t('c', 500), t('d', 30), t('e', 400)], 3);
  assert.deepEqual(parts.map(p => p.filter(x => x.seconds > 100).length), [1, 1, 1]);
  const [busy, idle] = split([t('a', 60, 'tests/a.rs'), t('b', 60, 'tests/b.rs'), t('c', 60, 'tests/c.rs')], 2, [120]);
  assert.deepEqual([busy, idle].map(p => wall(p)), [60, 120]);
});

test('a binary runs four tests side by side, and one binary after another', () => {
  const t = (s, binary) => ({ path: 'x', binary, seconds: s });
  assert.equal(wall([t(60, 'a'), t(60, 'a'), t(60, 'a'), t(60, 'a')]), 60);
  assert.equal(wall([t(60, 'a'), t(60, 'a'), t(60, 'a'), t(60, 'a'), t(30, 'a')]), 90);
  assert.equal(wall([t(60, 'a'), t(60, 'b')]), 120);
  assert.equal(wall([t(60, 'a'), { ...t(60, 'a'), everyCore: true }]), 120, 'one that uses every core has them alone');
  for (const p of times.every_core) assert.ok(times.seconds[p], p);
});

test('a line that is not a binary and a test is an error, never a test left out', () => {
  assert.throws(() => read('tests/eden.rs a_test', times), /not "<binary>/);
});
