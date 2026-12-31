// #11376: the heart of a world and the one view of it that the world opens on (heart.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { heartOf, heartView, heartViews, homeViews, litViews, standsOf, type HeartIn, type Stand } from './heart.ts';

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
  assert.ok(all[0].water < .2, `${all[0].water}`); assert.ok(all.some((v) => v.water > .25), 'a side with much water is there to choose');
});

test('the camera is above the ground and the trees it stands over, and no hill is in front', () => {
  const stands = village(0, 0, 3), hill = (x: number, z: number) => (x > 45 ? Math.min(40, (x - 45) * 2) : flat(x, z)), v = heartView({ stands, ground: hill, aspect: 1.6 })!;
  assert.ok(v.p[1] > hill(v.p[0], v.p[2])! + 4);
  const wood = { area: [[-200, 25], [200, 25], [200, 200], [-200, 200]], high: 30, box: [-200, 25, 200, 200] as const }, w = heartView({ stands, woods: [wood], ground: flat, aspect: 1.6 })!;
  assert.ok(w.p[2] < 25 || w.p[1] > 30, `${w.p}`);
});

/** Whether a whole box is in the picture, with this much of its half width and height as air at the edge. */
const whole = (v: { p: readonly number[]; target: readonly number[] }, s: Stand, aspect: number, air = 0) => {
  const f = v.target.map((q, k) => q - v.p[k]), l = Math.hypot(...f), n = f.map((q) => q / l), g = Math.hypot(n[0], n[2]), right = [-n[2] / g, 0, n[0] / g], up = [-n[0] * n[1] / g, g, -n[2] * n[1] / g], half = Math.tan(Math.PI / 8);
  return [0, 1, 2, 3, 4, 5, 6, 7].every((c) => { const d = [s.x + (c & 1 ? s.a : -s.a) - v.p[0], (c & 4 ? s.y1 : s.y0) - v.p[1], s.z + (c & 2 ? s.b : -s.b) - v.p[2]], on = (w: number[]) => w.reduce((q, r, k) => q + r * d[k], 0), z = on(n);
    return z > 0 && Math.abs(on(right) / z / half / aspect) < 1 - air && Math.abs(on(up) / z / half) < 1 - air; });
};
test('a small place is in the picture whole, with some air round it; of a town that goes on, the edge may cut a house', () => {
  const four = [house(-20, 0), house(14, 6), house(2, -22), house(38, -8)], v = heartView({ stands: four, ground: flat, aspect: 16 / 9 })!;
  for (const s of four) assert.ok(whole(v, s, 16 / 9, .05), `${s.x},${s.z} from ${v.p}`);
  const town = village(0, 0, 14), t = heartView({ stands: town, ground: flat, aspect: 16 / 9 })!, cut = town.filter((s) => !whole(t, s, 16 / 9)).length;
  assert.ok(cut > 20, `${cut} of ${town.length}: it doesn't step back until all of a town is in`);
});
test('one large building alone is in the picture whole', () => { for (const s of [house(10, 10, 12), house(0, 0, 25, 9), house(5, 5, 4, 30)]) { const v = heartView({ stands: [s], ground: flat, aspect: 16 / 9 })!; assert.ok(whole(v, s, 16 / 9), `${s.a} m, ${s.y1} m high, from ${v.p}`); } });
test('of sides that show the heart alike, the one with hills, mountains or water behind it', () => {
  const stands = village(0, 0, 3), to = (v: { p: readonly number[]; target: readonly number[] }) => { const x = v.target[0] - v.p[0], z = v.target[2] - v.p[2], l = Math.hypot(x, z); return [x / l, z / l]; };
  const hills = heartView({ stands, ground: (x, z) => (z > 250 ? Math.min(90, (z - 250) * .8) : flat(x, z)), aspect: 1.6 })!; assert.ok(to(hills)[1] > .8, `looks to the hills in the south: ${to(hills)}`);
  // (compass: 90 is east, x)
  const range = heartView({ stands, ground: flat, ranges: [{ from: 60, to: 120, h: 1000, d: 12000, profile: [.8, 1, .8] }], aspect: 1.6 })!; assert.ok(to(range)[0] > .75, `looks to the mountains in the east: ${to(range)}`);
  const round = heartView({ stands, ground: flat, ranges: [{ from: 330, to: 30, h: 1000, d: 12000, profile: [] }], aspect: 1.6 })!; assert.ok(to(round)[1] < -.75, `a range across north: ${to(round)}`);
});

test('a thing a hair off the zero line counts once, as one on it does', () => {
  const near = [house(30, 5, 4, 4), house(-30, 5, 4, 4), house(8, 40, 3, 3)], at = (x: number) => heartOf([house(x, 5, 3, 3), ...near])!, on = at(0);
  for (const x of [-1e-16, 1e-16]) { const h = at(x); for (const k of ['x', 'z', 'r'] as const) assert.ok(Math.abs(h[k] - on[k]) < 1e-6, `${x}: ${k} ${h[k]} and ${on[k]}`); }
});

test('nothing stands, or next to nothing (a lamp, two posts): no view of a heart; one hut is one', () => {
  const post = (x: number, z: number, weight: number): Stand => ({ x, z, a: .1, b: .1, cos: 1, sin: 0, y0: 0, y1: 3.4, weight });
  assert.equal(heartOf([post(40, 40, 1.7)]), null); assert.equal(heartView({ stands: [post(40, 40, 1.7), post(-30, 2, .2), post(5, 90, .2)], ground: flat, aspect: 1 }), null); assert.ok(heartOf([house(40, 40, 2, 3)]));
  assert.equal(heartOf([-200, -100, 0, 100, 200].map(x => post(x, x / 2, 1.7))), null, 'many lamps far from each other are no heart either');
  assert.equal(heartOf([]), null); assert.equal(heartView({ stands: [], ground: flat, aspect: 1 }), null); });

test('what somebody carries, a rug or a wood is no building; a building is, turned as it stands', () => {
  const defs: Record<string, { tags?: string[]; components: Record<string, unknown>; size?: { box: [number, number, number] }; make: { kind: string } }> = { house: { components: {}, make: { kind: 'gen' } }, rug: { components: {}, make: { kind: 'gen' } }, tree: { tags: ['plant'], components: {}, make: { kind: 'gen' } } };
  const at: Record<string, { parent: string; high: number }> = { house: { parent: 'world', high: 6 }, rug: { parent: 'world', high: .1 }, tree: { parent: 'world', high: 7 }, crate: { parent: 'h_soul', high: 2 } }, yaw = Math.PI / 6;
  const model = { entities: new Map(Object.entries(at).map(([id, e]) => [id, { id, def: id === 'crate' ? 'house' : id, in: { parent: e.parent } }])), resolvedDef: (d: string) => defs[d], worldPose: () => ({ x: 3, y: 0, z: 4, yaw, s: 1 }), footprint: (e: { id: string }) => [{ c: [3, 4], half: [8, 2], yaw, y0: 0, y1: at[e.id].high }] };
  const got = standsOf(model as unknown as Parameters<typeof standsOf>[0]);
  assert.deepEqual(got.map((s) => [+(s.x).toFixed(3), +(s.z).toFixed(3), +s.a.toFixed(3), +s.b.toFixed(3), s.weight > 0]), [[3, 4, 8, 2, true], [3, 4, 8, 2, false]]);
});

// (a wide, loose settlement of so many houses, and a small dense one)
const loose = (x: number, z: number, side: number): Stand[] => Array.from({ length: side * side }, (_, k) => house(x + (k % side) * 38, z + Math.floor(k / side) * 38, 5, 4));
const dense = (x: number, z: number, n: number): Stand[] => Array.from({ length: n }, (_, k) => house(x + (k % 3) * 13, z + Math.floor(k / 3) * 13, 5, 5));
const at = (h: { x: number; z: number } | null, x: number, z: number, within: number) => h !== null && Math.hypot(h.x - x, h.z - z) < within;

test('the heart is in the settlement with the most built, not at the densest spot; its lamps count', () => {
  const village = loose(-1700, 900, 6), camp = dense(0, 0, 9);
  assert.ok(at(heartOf(camp), 13, 13, 8)); const h = heartOf([...camp, ...village]); assert.ok(at(h, -1605, 995, 140), JSON.stringify(h));
  const lamp = (x: number, z: number): Stand => ({ x, z, a: .1, b: .1, cos: 1, sin: 0, y0: 0, y1: 4, weight: 1.6, lit: true });
  const two = [...dense(0, 0, 9), ...dense(600, 0, 9)], lamps = Array.from({ length: 6 }, (_, k) => lamp(600 + k * 5, -12));
  assert.ok(at(heartOf([...two, ...lamps]), 613, 13, 20)); assert.ok(at(heartOf([...two, ...lamps.map(l => ({ ...l, x: l.x - 600 }))]), 13, 13, 20));
});

test('#11868: of two settlements the heart is in the one where Souls are, also the smaller; in the larger if one is there too, or none anywhere', () => {
  const big = village(1500, 1300, 9), small = village(0, 0, 4), all = [...big, ...small], at = (souls: [number, number][], arrival: [number, number] | null = null) => { const h = heartOf(all, arrival, souls)!; return Math.hypot(h.x, h.z) < 100 ? 'small' : Math.hypot(h.x - 1500, h.z - 1300) < 200 ? 'big' : 'neither'; };
  assert.deepEqual([at([]), at([[20, 10], [-50, 40]]), at([[20, 10], [1500, 1310]]), at([[700, 600]]), at([[1500, 1300]], [0, 0])], ['big', 'small', 'big', 'big', 'small']);
  const v = heartView({ stands: all, souls: [[20, 10]], ground: flat, aspect: 16 / 9 })!; assert.ok(Math.hypot(v.target[0], v.target[2]) < 100);
});
test('where the world itself has people arrive, there is its heart: the smaller settlement, a few houses; not a bare spot', () => {
  const all = [...loose(-1700, 900, 6), ...dense(0, 0, 9), house(500, 500, 4, 4), house(515, 500, 4, 4)];
  assert.ok(at(heartOf(all), -1605, 995, 140)); assert.ok(at(heartOf(all, [-20, 10]), 13, 13, 8), 'beside the camp'); assert.ok(at(heartOf(all, [505, 520]), 507, 500, 8), 'two houses');
  assert.deepEqual(heartOf(all, [3000, 3000]), heartOf(all), 'nothing stands there: as if it said nothing');
  const v = heartView({ stands: all, ground: flat, arrival: [-20, 10], aspect: 16 / 9 })!; assert.ok(Math.hypot(v.p[0] - 13, v.p[2] - 13) < 200);
});

test('of two views as good, the one with lit windows in it, by day as by night', () => {
  const far = (turn: number) => Array.from({ length: 5 }, (_, k) => { const a = turn + (k - 2) * .25; return house(Math.cos(a) * 75, Math.sin(a) * 75, 4, 4); }), heart = dense(-13, -13, 9);
  const seen = (lit: number) => { const s = [...heart, ...far(0).map(q => ({ ...q, lit: lit === 0 })), ...far(Math.PI).map(q => ({ ...q, lit: lit === 1 }))]; const v = heartView({ stands: s, ground: flat, aspect: 16 / 9 })!; return Math.sign(v.target[0] - v.p[0]); };
  assert.equal(seen(0), 1, 'the lit ones are behind the heart'); assert.equal(seen(1), -1);
});

test('a small village is one settlement, also where its houses stand apart', () => {
  const s = [house(44, 10, 3, 4), house(44, 18, 1, 3), house(50, 10, 1, 3), house(-16, -22, 5, 4), house(8, 38, 5, 4), house(-24, 26, 5, 4)], h = heartOf(s)!;
  for (const q of s) assert.ok(Math.hypot(q.x - h.x, q.z - h.z) < h.r + 6, `${q.x},${q.z} is in ${JSON.stringify(h)}`);
});

test('a large building off by itself is a place of its own: three lamps elsewhere are not the heart', () => {
  const lamps = [0, 10, 20].map((x): Stand => ({ x, z: 0, a: .1, b: .1, cos: 1, sin: 0, y0: 0, y1: 4, weight: 1.7, lit: true }));
  assert.ok(at(heartOf([...lamps, house(300, 0, 7, 8)]), 300, 0, 1)); assert.ok(at(heartOf([...dense(0, 0, 9), house(300, 0, 7, 8)]), 13, 13, 8), 'nine houses are more than one hall');
});

test('upright the camera stands back until most of the heart is in it, but not much farther than a computer\'s', () => {
  const d = (v: { p: readonly number[]; target: readonly number[] }) => Math.hypot(...v.p.map((q, k) => q - v.target[k])), phone = 390 / 844;
  const see = (stands: Stand[], aspect: number) => heartViews({ stands, ground: flat, aspect })[0];
  const town = village(0, 0, 14), a = see(town, phone), across = d(see(town, 16 / 9).view);
  assert.ok(d(a.view) > 112 && d(a.view) <= 1.3 * across + .1, `a large town: ${d(a.view)} m, ${across} on a computer`);
  // (a small place is in it already, and nothing takes the camera nearer than it stood)
  const one = [house(10, 10, 12)], b = see(one, phone); assert.ok(b.heart > .8 && d(b.view) > d(see(one, 16 / 9).view), `one house: ${b.heart}, ${d(b.view)} m`);
});

/** All steps of the search at once. */
const atHome = (i: Partial<HeartIn>) => { const all = homeViews({ stands: [], ground: flat, aspect: 16 / 9, ...i }); for (;;) { const s = all.next(); if (s.done) return s.value; } };
test('#12120: where Souls live in the smaller of two settlements, every view is of that one: spots apart from each other, and its heart from another side than the page opens on', () => {
  const town = village(-400, 0, 6), camp = village(300, 40, 4), souls = [[260, 0], [420, 60]] as const, i = { stands: [...town, ...camp], souls }, views = atHome(i)!;
  assert.ok(views.length >= 4, `${views.length} views`);
  for (const v of views) { assert.ok(Math.hypot(v.target[0] - 300, v.target[2] - 40) < 80 && v.p[0] > 200, `${v.id} looks at ${v.target}`); assert.ok(camp.every(s => Math.hypot(s.x - v.p[0], s.z - v.p[2]) > 5 || v.p[1] > s.y1), v.id); }
  for (const v of views) assert.ok(v.id === 'home:heart' ? v.reach === undefined : Math.abs(v.reach! - Math.hypot(5, 5)) < 1e-9, `${v.id} says how far its house reaches: ${v.reach}`);
  assert.equal(new Set(views.map(v => v.id)).size, views.length); assert.deepEqual(atHome({ ...i, stands: [...i.stands].reverse() }), views, 'in whatever order its things come');
  const side = (v: { p: readonly number[]; target: readonly number[] }) => Math.atan2(v.p[2] - v.target[2], v.p[0] - v.target[0]) * 180 / Math.PI, open = heartView({ ...i, ground: flat, aspect: 16 / 9 })!, other = views.find(v => v.id === 'home:heart')!;
  assert.ok(Math.abs((side(other) - side(open) + 540) % 360 - 180) >= 70, 'another side');
});
test('#12120: with one settlement (and a lone hut far from it), Souls in both, none anywhere, or nothing built, Broadcast finds its views itself, as before', () => {
  const town = village(-400, 0, 6), camp = village(300, 40, 4), both = [...town, ...camp];
  for (const [name, i] of Object.entries({ one: { stands: camp, souls: [[300, 40]] }, both: { stands: both, souls: [[300, 40], [-400, 0]] }, nobody: { stands: both }, far: { stands: both, souls: [[0, 600]] }, hut: { stands: [...camp, house(0, 300)], souls: [[300, 40]] }, bare: { souls: [[0, 0]] } } as Record<string, Partial<HeartIn>>)) assert.equal(atHome(i), null, name);
});

test('#12119: a night\'s sights are where the lights are, most light first, apart from each other, and where Souls live; a lamp in a hand is no place', () => {
  const camp = village(0, 0, 5, 30), town = village(500, 0, 6), stands = [...camp, ...town], lamp = (x: number, z: number, kind = 'lamp') => [x, 0, z, kind, 1] as const;
  const all = (souls: HeartIn['souls'], lights: readonly (readonly unknown[])[]) => { const s = litViews({ stands, ground: flat, aspect: 16 / 9, souls }, lights); for (;;) { const n = s.next(); if (n.done) return n.value; } };
  const lights = [lamp(8, 0), lamp(-52, 45), lamp(-50, 47), lamp(-48, 44, 'fire'), lamp(52, -45), lamp(54, -47), lamp(30, 60, 'portable'), lamp(500, 10), lamp(502, 10), lamp(504, 10), lamp(506, 12)];
  const at = (v: { target: readonly number[] }) => (['fire', 'pair', 'one'] as const)[[[-50, 45], [53, -46], [8, 0]].findIndex(([x, z]) => Math.hypot(v.target[0] - x, v.target[2] - z) < 16)];
  assert.deepEqual(all([[0, 0]], lights).map(at), ['fire', 'pair', 'one']); assert.deepEqual(all([[0, 0]], [...lights].reverse()), all([[0, 0]], lights));
  assert.ok(all([], lights)[0].target[0] > 450, 'nobody lives anywhere: the most light of all'); assert.deepEqual(all([[0, 0]], []), []);
});
