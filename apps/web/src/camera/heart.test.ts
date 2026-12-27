// #11376: the heart of a world and the one view of it that the world opens on (heart.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { heartOf, heartView, heartViews, standsOf, type Stand } from './heart.ts';

const house = (x: number, z: number, half = 5, high = 6): Stand => ({ x, z, a: half, b: half, cos: 1, sin: 0, y0: 0, y1: high, weight: 2 * half });
/** A settlement: houses in rows about a point. */
const village = (x: number, z: number, n: number, step = 16) => Array.from({ length: n * n }, (_, k) => house(x + (k % n - (n - 1) / 2) * step, z + (Math.floor(k / n) - (n - 1) / 2) * step));
const flat = (x: number, z: number) => (Math.abs(x) < 800 && Math.abs(z) < 800 ? 0 : null);
/** How far a spot is from the middle of a view, in degrees. */
const off = (v: { p: readonly number[]; target: readonly number[] }, x: number, z: number) => {
  const a = v.target.map((q, k) => q - v.p[k]), b = [x - v.p[0], 2 - v.p[1], z - v.p[2]], dot = a.reduce((s, q, k) => s + q * b[k], 0);
  return Math.acos(dot / Math.hypot(...a) / Math.hypot(...b)) * 180 / Math.PI;
};

test('of two settlements the heart is the larger, never the ground between them', () => {
  const stands = [...village(-150, 0, 3), ...village(150, 40, 4)], h = heartOf(stands)!;
  assert.ok(Math.hypot(h.x - 150, h.z - 40) < 20, `${h.x}, ${h.z}`);
  for (const aspect of [16 / 9, 390 / 844]) { const v = heartView({ stands, ground: flat, aspect })!; assert.ok(off(v, 150, 40) < 19, `${off(v, 150, 40)}`); }
  // two alike: one of them, and the same one each time
  const twins = [...village(-150, 0, 3), ...village(150, 0, 3)], t = heartOf(twins)!;
  assert.ok(Math.abs(Math.abs(t.x) - 150) < 12, `${t.x}`); assert.deepEqual(heartOf([...twins]), t);
});

test('the heart is in the picture, seen from above, with the horizon in its upper part', () => {
  for (const stands of [village(0, 0, 4), village(60, -20, 2), [house(10, 10, 12)]]) for (const aspect of [16 / 9, 390 / 844]) {
    const [best] = heartViews({ stands, ground: flat, aspect }), v = best.view, down = Math.atan2(v.p[1] - v.target[1], Math.hypot(v.target[0] - v.p[0], v.target[2] - v.p[2])) * 180 / Math.PI;
    assert.ok(down > 5 && down < 22.5, `looks ${down} degrees down: the horizon is in the picture`); assert.ok(v.p[1] > 6);
    if (aspect > 1) assert.ok(best.heart > .6, `${best.heart} of the heart is seen`);
  }
});

test('the same world gives the same view, in whatever order its things come', () => {
  const stands = [...village(0, 0, 4), house(90, 20, 8, 14)], one = heartView({ stands, ground: flat, aspect: 1.6 });
  assert.deepEqual(heartView({ stands: [...stands], ground: flat, aspect: 1.6 }), one);
  assert.deepEqual(heartView({ stands: [...stands].reverse(), ground: flat, aspect: 1.6 }), one);
});

test('water is not most of the picture where another side shows the same houses', () => {
  const stands = village(0, 0, 3), sea = (x: number, _z: number) => x < -28, all = heartViews({ stands, ground: flat, water: sea, aspect: 1.6, all: true });
  assert.ok(all[0].water < .1, `${all[0].water}`); assert.ok(all.some((v) => v.water > .25), 'a side with much water is there to choose');
});

test('the camera is above the ground and the trees it stands over, and no hill is in front', () => {
  const stands = village(0, 0, 3), hill = (x: number, z: number) => (x > 45 ? Math.min(40, (x - 45) * 2) : flat(x, z)), v = heartView({ stands, ground: hill, aspect: 1.6 })!;
  assert.ok(v.p[1] > hill(v.p[0], v.p[2])! + 4);
  const wood = { area: [[-200, 25], [200, 25], [200, 200], [-200, 200]], high: 30, box: [-200, 25, 200, 200] as const }, w = heartView({ stands, woods: [wood], ground: flat, aspect: 1.6 })!;
  assert.ok(w.p[2] < 25 || w.p[1] > 30, `${w.p}`);
});

test('nothing stands: no view of a heart', () => { assert.equal(heartOf([]), null); assert.equal(heartView({ stands: [], ground: flat, aspect: 1 }), null); });

test('what somebody carries, a rug or a wood is no building; a building is, turned as it stands', () => {
  const defs: Record<string, { tags?: string[]; components: Record<string, unknown>; size?: { box: [number, number, number] }; make: { kind: string } }> = { house: { components: {}, make: { kind: 'gen' } }, rug: { components: {}, make: { kind: 'gen' } }, tree: { tags: ['plant'], components: {}, make: { kind: 'gen' } } };
  const at: Record<string, { parent: string; high: number }> = { house: { parent: 'world', high: 6 }, rug: { parent: 'world', high: .1 }, tree: { parent: 'world', high: 7 }, crate: { parent: 'h_soul', high: 2 } }, yaw = Math.PI / 6;
  const model = { entities: new Map(Object.entries(at).map(([id, e]) => [id, { id, def: id === 'crate' ? 'house' : id, in: { parent: e.parent } }])), resolvedDef: (d: string) => defs[d], worldPose: () => ({ x: 3, y: 0, z: 4, yaw, s: 1 }), footprint: (e: { id: string }) => [{ c: [3, 4], half: [8, 2], yaw, y0: 0, y1: at[e.id].high }] };
  const got = standsOf(model as unknown as Parameters<typeof standsOf>[0]);
  assert.deepEqual(got.map((s) => [+(s.x).toFixed(3), +(s.z).toFixed(3), +s.a.toFixed(3), +s.b.toFixed(3), s.weight > 0]), [[3, 4, 8, 2, true], [3, 4, 8, 2, false]]);
});
