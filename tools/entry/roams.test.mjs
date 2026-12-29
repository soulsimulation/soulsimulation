// #10179: a thing the world itself moves says how far, how fast and how long its rests are in section 12, `roams`.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as F from './format.mjs';

const BUG = {
  format: F.FORMAT, kind: 'yard:bug', owner: 'thing',
  geometry: {bounds_mm: [400, 250, 400]}, motion: {how: 'fixed'}, loose: {ever: true},
  roams: {within_mm: 4000, speed_mm_s: 250, hurry_mm_s: 600, rest_us: [3_000_000, 9_000_000]},
};
const errorsOf = (change) => [...new Set(F.validateEntry({...BUG, ...change}).map((e) => e.path))];
const roams = (change) => errorsOf({roams: {...BUG.roams, ...change}});

test('roams is section 12, part of what the kind means', () => {
  assert.equal(F.SECTIONS.roams, 12);
  assert.ok(F.SECTIONS.roams < F.BESIDE_FROM);
  const slower = {...BUG, roams: {...BUG.roams, speed_mm_s: 200}};
  assert.notEqual(F.hashKinds([BUG]).get('yard:bug').ref, F.hashKinds([slower]).get('yard:bug').ref);
});

test('how far, how fast and its rests are bounded; how fast it makes way and its body may be left out', () => {
  assert.deepEqual(errorsOf({}), []);
  assert.deepEqual(roams({hurry_mm_s: undefined}), []);
  assert.deepEqual(roams({body: 'dog'}), []);
  assert.deepEqual(roams({body: 'A Dog'}), ['roams.body']);
  assert.deepEqual(roams({within_mm: 0}), ['roams.within_mm']);
  assert.deepEqual(roams({within_mm: 40_000}), ['roams.within_mm', 'roams.speed_mm_s']);
  assert.deepEqual(roams({speed_mm_s: 5000}), ['roams.speed_mm_s', 'roams.hurry_mm_s']);
  assert.deepEqual(roams({hurry_mm_s: 100}), ['roams.hurry_mm_s']);
  assert.deepEqual(roams({rest_us: [9_000_000, 3_000_000]}), ['roams.rest_us']);
  assert.deepEqual(roams({rest_us: 5_000_000}), ['roams.rest_us']);
  assert.deepEqual(roams({within_mm: 20_000, speed_mm_s: 50, hurry_mm_s: 100}), ['roams.speed_mm_s'], 'its walk is laid out ten minutes at a time');
  assert.deepEqual(roams({mood: 'shy'}), ['roams.mood']);
  assert.deepEqual(errorsOf({roams: true}), ['roams']);
});

test('it is a small thing nobody carries, sits on or fills, and a body never says it', () => {
  assert.deepEqual(errorsOf({geometry: {bounds_mm: [400, 250, 3000]}}), ['geometry.bounds_mm']);
  assert.deepEqual(errorsOf({geometry: undefined}), ['geometry.bounds_mm']);
  assert.ok(errorsOf({geometry: {...BUG.geometry, solids_mm: [[0, 0, 200, 200, 0, 0, 250]]}}).includes('geometry.solids_mm'));
  assert.ok(errorsOf({motion: {how: 'one_hand'}}).includes('motion.how'));
  assert.ok(errorsOf({owner: 'family'}).includes('roams'));
});

test('the bugbot roams as its look walks: its size, its pace and the most it hurries', () => {
  const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
  const bugbot = JSON.parse(read('content/kinds/creatures/bugbot.json'));
  assert.deepEqual(F.validateEntry(bugbot), []);
  assert.ok(read('apps/web/src/creatures/looks.ts').includes(`'${bugbot.looks.model}'`), 'the page has the look it names');
  // Its feet were tried at these (apps/web/src/creatures/bugbot/bugbot.test.ts); a faster one needs them tried again.
  assert.ok(bugbot.roams.speed_mm_s <= 250 && bugbot.roams.hurry_mm_s <= 600);
  assert.ok(bugbot.geometry.bounds_mm.every((mm) => mm > 300 && mm < 450));
});
