import assert from 'node:assert/strict';
import { test } from 'node:test';
import { boxesOf, hit, inWorld, inside, within } from './judge.mjs';
import { Watch } from './viewer.mjs';

const U = 2 ** 30, still = [U, 0, 0, 0], quarter = [Math.round(U * Math.SQRT1_2), 0, Math.round(U * Math.SQRT1_2), 0];
const node = (id, more) => [id, { id, kind: 'x:y', parent: 'w', slot: null, pos: [0, 0, 0], rot: still, at: null, ...more }];
const world = (...more) => new Map([node('w', { parent: null }), ...more]);

test('a place in a turned frame, and a wall of a turned house', () => {
  // a quarter turn takes +x to −z and +z to +x (Quat::from_yaw_mdeg)
  const nodes = world(node('house', { pos: [10e6, 0, 5e6], rot: quarter, solids: [[0, 2000, 3000, 100, 0, 0, 2800, 1, 0]] }), node('floor', { parent: 'house', pos: [0, 100_000, 0] }));
  const p = inWorld(nodes, 'floor', [1e6, 0, 2e6]).map((v) => Math.round(v / 1000));
  assert.deepEqual(p, [12_000, 100, 4000]);
  const boxes = boxesOf(nodes), b = boxes.all[0];
  assert.deepEqual([b.x, b.z, b.y0, b.y1].map(Math.round), [12_000, 5000, 0, 2800]);
  // long along z in the world now
  assert.ok(inside(b, 12_000, 7900) > 0 && inside(b, 12_000, 8100) < 0 && inside(b, 12_150, 5000) < 0);
  assert.equal(hit(boxes, [11_800, 0, 5000], [12_200, 0, 5000], 60, 380).box.id, 'house', 'a step right through it is seen');
  assert.equal(hit(boxes, [11_700, 0, 5000], [11_850, 0, 5000], 60, 380), null);
  assert.equal(hit(boxes, [11_800, 2900, 5000], [12_200, 2900, 5000], 60, 380), null, 'over it is not through it');
});

test('a yawed box stands as it is turned', () => {
  const [b] = boxesOf(world(node('t', { solids: [[1000, 0, 500, 50, 90_000, 0, 500, 0, 0]] }))).all;
  assert.ok(inside(b, 1000, 450) > 0 && inside(b, 1450, 0) < 0);
});

test('a ring', () => { assert.ok(within([[0, 0], [10, 0], [10, 10], [0, 10]], 5, 5)); assert.ok(!within([[0, 0], [10, 0], [10, 10], [0, 10]], 15, 5)); });

/** A page on which one thing goes along x at 250 mm/s from `x0` mm, and a Soul stands on its way at `soul` µm. */
function seen({ x0 = 0, soul = 90e6, seconds = 130, solids } = {}) {
  const lines = [], w = new Watch({ name: 'A', minute: (l) => lines.push(l) }), roam = { walk: new Uint8Array([1]) };
  w.said({ t: 'snapshot', s: { removed: [], nodes: [...world(node('m', { roam }), node('b', { kind: 'souls:body', pos: [soul, 0, 0], at: 0 }), ...(solids ? [node('wall', { solids })] : [])).values()] } });
  const row = (step) => [x0 * 1000 + step * 25_000, 0, 0, 1e6, 0, 250_000, step * 25_000, 0, 0, 0];
  for (let s = 1; s <= seconds; s++) {
    const from = s === 1 ? 0 : (s + 2) * 10 + 1, rows = [];
    for (let k = from; k <= (s + 3) * 10; k++) rows.push(...row(k));
    w.said({ t: 'part', p: { nodes: [], removed: [], samples: [], to: s * 1e6, moved: { m: { from: from * 1e5, rows: Float64Array.from(rows) } } } });
  }
  return { lines, w };
}
test('a minute is counted, and two pages that saw the same say the same', () => {
  const a = seen().lines, b = seen().lines;
  assert.deepEqual(a.map((l) => l.m), [-1, 0, 1]);
  assert.equal(a[0].sha, null, 'the minute it came in was not whole');
  assert.match(a[2].sha, /^[0-9a-f]{64}$/);
  assert.equal(a[2].sha, b[2].sha);
  assert.notEqual(a[2].sha, seen({ x0: 1 }).lines[2].sha);
  assert.equal(a[2].walked.m, 15_000);
  assert.deepEqual([a[2].gaps, a[2].jumps, a[2].in_solid, a[2].met], [0, [], [], []]);
});
test('a first word from long ago is not a day to go through', () => {
  const lines = [], w = new Watch({ name: 'A', minute: (l) => lines.push(l) });
  w.said({ t: 'pointer', p: { quietUntil: 0 } }); w.said({ t: 'pointer', p: { quietUntil: 1.798e15 } });
  assert.deepEqual([lines.length, w.done], [0, (1.798e15 - 1_500_000) / 1e5]);
});
test('a wall it goes through and a Soul it goes through are told', () => {
  const { lines } = seen({ solids: [[16_000, 0, 60, 2000, 0, 0, 2800, 1, 0]], soul: 20e6, seconds: 190 });
  const through = lines.flatMap((l) => l.in_solid), met = lines.flatMap((l) => l.met);
  assert.equal(through.length, 1); assert.ok(through[0].deep >= 50, JSON.stringify(through));
  assert.equal(met.length, 1); assert.ok(met[0].least < 20 && met[0].inside > 0 && !met[0].soul_goes, JSON.stringify(met));
});
