// The page's own times and the comparison (page.mjs), and the recording's parts (recording.mjs), on made-up data.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { agree, clockOf, pageShots, seedOf } from './page.mjs';
import { Links, partsOf } from './recording.mjs';

const film = { origin: 1_000_000, start: 5000, frames: [4000, 4400, 4900, 5500], rows: [[20, 100], [120, 102], [170, 103]], parts: [[3900, 5e6], [4600, 5.5e6]],
  rundown: [{ t0: 1004.4, t1: 1004.9, cut: true, key: 'a', souls: ['x'], why: 'soul' }, { t0: 1004.9, t1: 1005.1, cut: false, key: 'a', souls: ['y'], why: 'turn' }, { t0: 1005.1, t1: 1005.17, cut: true, key: 'b', souls: ['z'], why: 'soul' }] };

test('the film\'s clock starts at the first framing, and the frames before the log are counted back', () => {
  const { open, frames, arrived } = clockOf(film);
  assert.equal(open, 4400);
  assert.deepEqual(frames.map((f) => [+f.t.toFixed(2), +f.tick.toFixed(1)]), [[0, 87.6], [.5, 97.6], [.62, 100], [.72, 102], [.77, 103]]);
  assert.deepEqual(arrived.map((a) => [+a.t.toFixed(1), a.to]), [[-.5, 5e6], [.2, 5.5e6]]);
});
test('a rundown becomes shots: a glide stays in its shot', () => {
  const s = pageShots(film, 4400);
  assert.deepEqual(s.map((x) => [x.key, x.from, x.to, x.beats.length]), [['a', 0, .7, 2], ['b', .7, .77, 1]]);
});
test('the same subject: a good and a bad pair, and where they part', () => {
  const l = (...x) => x.map(([from, to, k]) => ({ from, to, key: k, souls: [k], beats: [{ at: from, souls: [k] }] }));
  assert.ok(agree(l([0, 10, 'a'], [10, 20, 'b']), l([0, 10.4, 'a'], [10.4, 20, 'b']), 20).share > .9);
  const bad = agree(l([0, 10, 'a'], [10, 20, 'b']), l([0, 10, 'a'], [10, 20, 'c']), 20);
  assert.equal(agree([{ from: 0, to: 9, key: 'view:overview', souls: [] }], [{ from: 0, to: 9, key: 'landmark:overview', souls: [] }], 9).share, 1, 'a town view has two names');
  assert.equal(bad.share, .5); assert.equal(bad.first.t, 10.25 );
});
test('the seed is the date asked where Broadcast is made', async () => {
  const file = 'const a=Date.now();x();\nclass B{constructor(e={},t){let n=t??Date.now();this.lookMs=e.lookMs??1}}', col = file.split('\n')[1].indexOf('Date.now') + 6;
  const read = async () => file;
  assert.equal(await seedOf([{ v: 1, url: 'u', line: 1, col: 14 }, { v: 7, url: 'u', line: 2, col }], read), 7);
  assert.equal(await seedOf([{ v: 1, url: 'u', line: 1, col: 14 }], read), null);
});

const id = (n) => [new Uint8Array(16).fill(n), 0], M = (o) => new Map(Object.entries(o).map(([k, v]) => [+k, v]));
test('a link made and cut in a bundle is on its node in the part it happened in', () => {
  const l = new Links(), made = M({ 1: 5, 2: id(9), 3: 'souls:reserves@x', 4: [id(1), id(2)], 6: M({ 1: 1 }) });
  const keys = l.change(made); assert.equal(keys.length, 2);
  assert.equal(l.at(keys[0])?.length, 1);
  assert.deepEqual(l.change(M({ 1: 6, 2: id(9) })), keys); assert.equal(l.at(keys[0]), undefined);
  const n = { id: keys[0], kind: 'souls:body', parent: null, slot: null }, entry = (at, c) => M({ 2: at, 7: [c] });
  const seeks = [{ start: 0, nodes: [n], timeline: { from: 0, transitions: [{ at: 900_000, nodes: [{ ...n, slot: 1 }], removed: [], samples: [] }] }, gestures: [], courses: {} }];
  const b = new Map([[5, new Map()], [6, new Map([[8, [entry(200_000, made), entry(1_400_000, M({ 1: 6, 2: id(9) }))]]])]]);
  const { parts } = partsOf(seeks, [{ start: 0, b }], 0, 2_000_000);
  assert.deepEqual(parts.map((p) => [p.to, p.nodes[0].slot, p.nodes[0].links?.length ?? 0]), [[500_000, null, 1], [1_000_000, 1, 1], [1_500_000, 1, 0]]);
});
