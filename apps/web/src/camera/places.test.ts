// #10979: the settlements of a world, and the one place a picture of the world shows (places.ts, broadcast-views.ts).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { readFileSync } from 'node:fs';
import { coreLibrary } from '@souls/world-compiler';
import { placeBox, placesOf, bareAt, PLACE_LEAST, type Box, type Spot } from './places.ts';
import { viewsFor, worldOrbit, builtPlaces, clusters, aerial, most, astray, fills, AREA_MIN, EMPTY_BESIDE, type ViewsIn } from './broadcast-views.ts';

type Op = { op: string; def: string & { name: string }; p?: number[]; in?: unknown };
/** What stands in a template (placed on the ground, 1.5 m or higher, as `standing` reads the page's world), and the box round all of it. */
function world(name: string): { spots: Spot[]; all: Box } {
  const { batches } = JSON.parse(readFileSync(new URL(`../../../../worlds/templates/${name}.json`, import.meta.url), 'utf8')) as { batches: { ops: Op[] }[] };
  type Def = { name: string; size?: { box?: number[] } }; const lib = coreLibrary(), own = new Map<string, Def>(), spots: Spot[] = [], all: Box = [Infinity, Infinity, -Infinity, -Infinity];
  for (const { ops } of batches) for (const o of ops) {
    if (o.op === 'define') own.set((o.def as unknown as Def).name, o.def as unknown as Def);
    if (o.op !== 'place' || !o.p || o.in) continue;
    const [x, z] = [o.p[0], o.p.at(-1)!], def = (lib.get(o.def) ?? own.get(o.def.split('/').pop()!.split('@')[0])) as Def | undefined;
    all[0] = Math.min(all[0], x - 10); all[1] = Math.min(all[1], z - 10); all[2] = Math.max(all[2], x + 10); all[3] = Math.max(all[3], z + 10);
    if ((def?.size?.box?.[1] ?? 0) >= 1.5) spots.push({ x, z });
  }
  return { spots, all };
}
const middle = (b: readonly number[]) => [(b[0] + b[2]) / 2, (b[1] + b[3]) / 2] as const;
const things = (spots: readonly Spot[]) => spots.map(s => ({ p: [s.x, 0, s.z], top: 4 }));
const at = (x: number, z: number) => ({ p: [x, 0, z] });
const look = (w: { spots: Spot[]; all: Box }, more: Partial<ViewsIn> = {}): ViewsIn => ({ named: [], bodies: [], bounds: w.all, built: w.spots.length, things: things(w.spots), daylight: .1, sun: null, ...more });

test('a camp and a town some hundred metres apart are two places, and the picture is of one of them', () => {
  const w = world('mars-bombay-beach');
  assert.ok(bareAt(w.spots, ...middle(w.all), 100), 'the middle of everything is bare ground (what was framed before)');
  const places = placesOf(w.spots); assert.equal(places.length, 2);
  const box = placeBox(w.all, w.spots); assert.ok(!bareAt(w.spots, ...middle(box), 25)); assert.ok(Math.max(box[2] - box[0], box[3] - box[1]) < 120);
});

test('a world with one settlement keeps the box it was framed by', () => {
  for (const name of ['eden-2026', 'littlemartians-two', 'littlemartians-garden', 'hello-hamlet', 'mars-two']) { const w = world(name); assert.ok(w.spots.length >= PLACE_LEAST, name); assert.deepEqual(placeBox(w.all, w.spots), w.all, name); }
});

test('two settlements: an overview of each, never of the ground between; the one with more Souls, then more light, first', () => {
  const w = world('mars-bombay-beach'), [a, b] = placesOf(w.spots).map(p => middle(p.box));
  const overviews = (more: Partial<ViewsIn>) => viewsFor(look(w, more)).filter(v => v.label === 'Overview');
  for (const v of viewsFor(look(w))) assert.ok(!bareAt(w.spots, v.target[0], v.target[2], 25), v.id);
  assert.equal(overviews({}).length, 2); assert.equal(new Set(overviews({}).map(v => v.id)).size, 2);
  const first = (more: Partial<ViewsIn>) => { const t = overviews(more)[0].target; return Math.hypot(t[0] - a[0], t[2] - a[1]) < Math.hypot(t[0] - b[0], t[2] - b[1]) ? 'a' : 'b'; };
  assert.equal(first({ bodies: [at(...a), at(...a), at(...b)] }), 'a'); assert.equal(first({ bodies: [at(...a), at(...b), at(...b)] }), 'b');
  for (const [lit, name] of [[a, 'a'], [b, 'b']] as const) { const near = w.spots.filter(s => Math.hypot(s.x - lit[0], s.z - lit[1]) < 20).map(s => [s.x, 2, s.z]);
    assert.equal(first({ lights: near }), name); assert.equal(first({ lights: near, bodies: [at(...(name === 'a' ? b : a))] }), name === 'a' ? 'b' : 'a', 'Souls before light'); assert.equal(overviews({ lights: near })[0].rank, 0, 'lit: among the first by night'); }
});

test('one settlement: the views are those of before, to the last digit', () => {
  const sun = [.5, .7, .5];
  for (const name of ['eden-2026', 'littlemartians-two']) for (const light of [null, sun]) {
    const w = world(name), c = w.spots[40], d = w.spots[90], bodies = [0, 4, 9].flatMap(k => [at(c.x + k, c.z + 3), at(d.x - k, d.z + 6)]);
    const before = [worldOrbit(w.all, w.spots.length, () => null, light), ...builtPlaces(things(w.spots), light), ...clusters(bodies).flatMap(cl => aerial(most(cl, bodies), .1, light) ?? [])];
    assert.ok(before.length >= 5); assert.deepEqual(viewsFor(look(w, { bodies, sun: light })), before, name);
  }
});

test('#12243: where only things far off are named, the place where most is built is shown too; where one of them stands in it, or many are named, as before', () => {
  const w = world('littlemartians-two'), alone = viewsFor(look(w)), named = (id: string, x: number, z: number) => ({ id, label: id, p: [x + 12, 6, z + 12] as const, target: [x, 1, z] as const }), out = w.all[2] + 200;
  const far = [named('mast', out, 0), named('hut', out + 40, 0)], ids = (n: typeof far) => viewsFor(look(w, { named: n })).map(v => v.id);
  assert.ok(alone.length >= 2); assert.deepEqual(ids(far), ['mast', 'hut', ...alone.map(v => v.id)]);
  assert.deepEqual(viewsFor(look(w, { named: far })).slice(2), alone, 'the same views as where nothing is named');
  const s = w.spots[40]; assert.deepEqual(ids([...far, named('tower', s.x, s.z)]), ['mast', 'hut', 'tower']);
  assert.deepEqual(ids([0, 1, 2, 3].map(k => named(`far${k}`, out + 40 * k, 0))), ['far0', 'far1', 'far2', 'far3']);
});

test('Souls who stand apart on open ground are no view; those of them who are together are', () => {
  const apart = [at(0, 0), at(45, 20), at(0, 55)], sand = { bounds: null, built: 0, things: [] };
  assert.equal(clusters(apart).length, 1, 'one cluster of the grid'); assert.ok(astray(apart));
  const areas = (bodies: { p: number[] }[], more: Partial<ViewsIn> = {}) => viewsFor({ ...look({ spots: [], all: [0, 0, 1, 1] }), ...sand, bodies, ...more }).filter(v => v.kind === 'area');
  assert.deepEqual(areas(apart), []);
  const together = [at(100, 0), at(104, 3), at(98, 6)], chain = [...together, at(62, 0), at(35, 0), at(5, 0), at(-25, 0)];
  assert.equal(clusters(chain).length, 1); const [v, ...rest] = areas(chain); assert.equal(rest.length, 0); assert.equal(v.label, `Where ${AREA_MIN} Souls are`);
  assert.ok(Math.hypot(v.target[0] - 100.7, v.target[2] - 3) < 1, 'the three who are together');
  // (with something built in their middle the view is that of before)
  const c = clusters(apart)[0]; assert.deepEqual(areas(apart, { things: [{ p: [c.c[0] + 5, 0, c.c[2]], top: 4 }] }), [aerial(c, .1, null)]);
  assert.ok(!astray(together));
});

const village = (x: number, z: number, n: number, r: number): Spot[] => Array.from({ length: n }, (_, k) => ({ x: x + Math.cos(k * 2 * Math.PI / n) * r, z: z + Math.sin(k * 2 * Math.PI / n) * r }));
const around = (spots: readonly Spot[]): Box => [Math.min(...spots.map(s => s.x)) - 10, Math.min(...spots.map(s => s.z)) - 10, Math.max(...spots.map(s => s.x)) + 10, Math.max(...spots.map(s => s.z)) + 10];
const row = (from: number, to: number, step: number): Spot[] => Array.from({ length: Math.floor((to - from) / step) + 1 }, (_, k) => ({ x: from + k * step, z: 3 }));

test('one village round a wide green is shown whole, alone or as one of two', () => {
  for (const r of [50, 65, 80]) { const v = village(0, 0, 20, r); assert.deepEqual(placeBox(around(v), v), around(v), `${r}`);
    const two = [...v, ...village(900, 0, 24, 20)]; assert.equal(placesOf(two).length, 2); assert.ok(placesOf(two).some(p => Math.abs(p.box[2] - p.box[0] - 2 * r) < 3), 'whole'); }
  const far = [...village(0, 0, 20, 50), { x: 1500, z: 0 }], box = placeBox(around(far), far); assert.ok(Math.abs(middle(box)[0]) < 5 && box[2] - box[0] > 90, 'a lone thing far off: the village, whole');
});

test('poles every 50 m between two towns join nothing; two hamlets are two places', () => {
  const towns = [...village(0, 0, 12, 25), ...village(1000, 0, 14, 25)];
  assert.equal(placesOf([...towns, ...row(50, 950, 50)]).length, 2); assert.equal(placesOf(row(0, 1000, 50)).length, 0);
  const hamlets = [...village(0, 0, 6, 18), ...village(600, 40, 6, 18)]; assert.equal(placesOf(hamlets).length, 2);
  assert.ok(!bareAt(hamlets, ...middle(placeBox(around(hamlets), hamlets)), 20));
});

test('what is built is looked at once for each state of it, however often the views are looked for', () => {
  const w = world('mars-bombay-beach'); let read = 0;
  const seen = things(w.spots).map(t => { const x = t.p[0]; return { ...t, p: Object.defineProperty([...t.p], 0, { get: () => { read++; return x; } }) as number[] }; });
  const reads = (more: Partial<ViewsIn> = {}) => { read = 0; const v = viewsFor(look(w, { things: seen, ...more })); return [read, v] as const; };
  const [first, a] = reads(), [again, b] = reads({ bodies: [at(0, 0)] });
  assert.ok(first > 4 * seen.length); assert.equal(again, seen.length, 'read once, to see that nothing changed'); assert.equal(a.length, b.length);
  // one house more: the new state
  const [, c] = reads({ things: [...seen, ...things(village(3000, 0, 8, 15))] }); assert.equal(c.filter(v => v.label === 'Overview').length, 3);
});

test('#11980: a lone house beside a town is one view, a dull one; with a Soul in it, tall, a village or a hamlet it keeps its views, and so does the town', () => {
  type T = { p: number[]; top: number }; const row = (x: number, z: number, n: number, high: number): T[] => Array.from({ length: n }, (_, k) => ({ p: [x + k * 8, 0, z], top: high }));
  // (the town is all one cluster too: its lanes are narrow)
  const town = Array.from({ length: 8 }, (_, k) => row(0, k * 8, 8, 8)).flat(), house = row(600, 0, 7, 3), camp = [...row(600, 0, 4, 3), ...row(600, 40, 4, 3)];
  const views = (things: T[], bodies: { p: number[] }[] = []) => viewsFor({ named: [], bodies, bounds: [-50, -50, 1300, 100], built: things.length, things, daylight: .8, sun: null }), far = (list: ReturnType<typeof views>) => list.filter(v => v.target[0] > 500);
  const all = views([...town, ...house]), lone = far(all); assert.deepEqual(lone.map(v => v.dull), [true]);
  assert.equal(fills(lone[0], [...town, ...house]), Math.max(...far(views([...town, ...house], [at(620, 5)])).map(v => fills(v, [...town, ...house]))), 'its fullest');
  assert.deepEqual(all.filter(v => v.target[0] < 500).map(v => [v.label, v.dull]), [['Overview', undefined], ['Built place', undefined]], 'the town keeps both');
  const village = Array.from({ length: 5 }, (_, k) => row(600, k * 8, 5, 8)).flat(), high = town.map(t => ({ ...t, top: 30 }));
  for (const [why, list] of [['a village beside a much fuller town', views([...high, ...village])], ['a Soul in it', views([...town, ...house], [at(620, 5)])], ['tall', views([...town, ...row(600, 0, 7, 40)])], ['a hamlet', views([...town, ...camp])]] as const) assert.ok(far(list).length > 1 && far(list).every(v => !v.dull), why);
});

test('#10945: a view with next to nothing standing in it is none while the world has fuller ones, whatever lies there', () => {
  type T = { p: number[]; top: number }; const block = (x: number, z: number, high: number): T => ({ p: [x, 0, z], top: high });
  const field = (x: number, z: number, n: number, high: number) => Array.from({ length: n * n }, (_, k) => block(x + (k % n) * 8, z + Math.floor(k / n) * 8, high));
  const houses = [...field(0, 0, 3, 5), ...field(60, 10, 2, 6)], yard = [...field(-90, 60, 5, .3)], far = (v: { target: readonly number[] }) => v.target[0] < -50;
  const views = (things: T[]) => viewsFor({ named: [], bodies: [], bounds: [-100, -10, 80, 110], built: things.length, things, daylight: .8, sun: null });
  // (the yard is the place with the most things: by their number it came first)
  assert.equal(clusters([...yard, ...houses], 2, 12).sort((a, b) => b.n - a.n)[0].n, 25);
  const v = views([...houses, ...yard]); assert.ok(v.length >= 3); assert.ok(!v.some(x => far(x) && x.id.startsWith('built:')), v.map(x => x.id).join());
  const all = [...houses, ...yard], most = Math.max(...v.map(x => fills(x, all))); for (const x of v.slice(1)) assert.ok(fills(x, all) >= most * EMPTY_BESIDE, x.id);
  // (a yard is a view where there is nothing fuller, and the same yard with sheds on it is one beside the houses)
  assert.ok(views(yard).some(x => x.id.startsWith('built:'))); assert.ok(views([...houses, ...field(-90, 60, 5, 4)]).some(x => far(x) && x.id.startsWith('built:')));
  // (a hamlet far from a large town is measured by itself: it keeps its overview and its houses)
  const town = field(0, 0, 8, 8), hamlet = Array.from({ length: 10 }, (_, k) => block(600 + Math.cos(k * Math.PI / 5) * 22, Math.sin(k * Math.PI / 5) * 22, 3)), there = views([...town, ...hamlet]).filter(x => x.target[0] > 500);
  assert.ok(there.some(x => x.label === 'Overview') && there.some(x => x.id.startsWith('built:')), there.map(x => x.id).join());
});
