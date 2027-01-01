// Nothing new lies where it can't in a world template (#10061, clear.mjs): first each rule on a small world, once wrong
// and once mended; then every template against known.json. The export imports the workspace's packages (`pnpm install`).
// Offline: no world, no network.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { KNOWN, against, factsOf, line, sizesOf, templates, wrong } from './clear.mjs';

const known = JSON.parse(readFileSync(KNOWN, 'utf8'));
const KINDS = { path: ['path', 'surface'], area: ['area', 'surface'], thing: ['point', 'solid'], rail: ['point', 'surface'] };
const box = (hx, hz, y1, x = 0, z = 0) => [x, z, hx, hz, 0, 0, y1, 0, 0];
const rect = (hx, hz) => [[-hx, -hz], [hx, -hz], [hx, hz], [-hx, hz]];
let id = 0;
const at = (x, z, y = 0) => ({ world: [x * 1000, y * 1000, z * 1000, 0] });
const thing = (name, x, z, more = {}) => ({ id: `t${id++}`, ref: 'thing', name, parent: null, ...at(x, z, more.y), solids: [box(200, 200, 1000)], ...more });
/** A straight path along x, 2 m wide. */
const path = (name, x0, x1, z = 0) => ({ id: `t${id++}`, ref: 'path', name, parent: null, ...at(0, 0), worldShape: true, shape: { path: [[x0 * 1000, z * 1000], [x1 * 1000, z * 1000]] },
  floors: [{ level: 0, y: 20, polygon: [[x0, z - 1], [x1, z - 1], [x1, z + 1], [x0, z + 1]].map(([x, y]) => [x * 1000, y * 1000]) }] });
/** 4 by 4 m, with walls, or with a post at each corner. */
const house = (name, x, z, walls = true) => ({ id: `t${id++}`, ref: 'thing', name, parent: null, ...at(x, z), rooms: [{}], floors: [{ level: 0, y: 0, polygon: rect(2000, 2000) }],
  solids: walls ? [box(2000, 100, 2500, 0, -2000), box(2000, 100, 2500, 0, 2000), box(100, 2000, 2500, -2000), box(100, 2000, 2500, 2000)] : rect(1900, 1900).map(([u, v]) => box(100, 100, 2500, u, v)) });
const pond = (name, x, z, r) => ({ id: `t${id++}`, ref: 'area', name, parent: null, ...at(0, 0), worldShape: true, shape: { area: rect(r * 1000, r * 1000).map(([u, v]) => [u + x * 1000, v + z * 1000]) }, water: { level: 0 } });
/** Flat ground at 0, but `height(x, z)` metres where given. */
function world(things, height = () => 0) {
  const tiles = [];
  for (const tx of [-1, 0]) for (const tz of [-1, 0]) { const h = new Int32Array(65 * 65); for (let j = 0; j < 65; j++) for (let i = 0; i < 65; i++) h[j * 65 + i] = height(tx * 64 + i, tz * 64 + j) * 1000; tiles.push({ tx, tz, heights: Buffer.from(h.buffer).toString('base64') }); }
  return { kinds: Object.entries(KINDS).map(([ref, [form, layer]]) => ({ ref, form, layer })), things, ground: { tileM: 64, tiles } };
}
const rules = (things, height, size = {}) => wrong(world(things, height), new Map(things.filter((t) => size[t.name]).map((t) => [t.id, size[t.name]]))).map((f) => `${f.rule}: ${f.thing}${f.by ? ` / ${f.by}` : ''}`);
/** A path whose two ends lead to something, so only what lies on it counts. */
const road = () => [path('road', -20, 20), thing('west', -21, 0), thing('east', 21, 0)];

test('a path in a building, not one beside it nor under a roof on posts', () => {
  assert.deepEqual(rules([...road(), house('house', 0, 2)]), ['path in a building: road / house']);
  assert.deepEqual(rules([...road(), house('house', 0, 4)]), []);
  assert.deepEqual(rules([...road(), house('pavilion', 0, 0, false)]), []);
});
test('a thing in a path, not one at its edge, over it or lying flat', () => {
  assert.deepEqual(rules([...road(), thing('lamp', 5, 0.5)]), ['in a path: lamp / road']);
  assert.deepEqual(rules([...road(), thing('lamp', 5, 1.1)]), []);
  assert.deepEqual(rules([...road(), thing('sign', 5, 0, { y: 2.5 }), thing('mat', 0, 0, { solids: [box(500, 500, 100)] })]), []);
});
const plot = (name, x, z, tag) => ({ id: `t${id++}`, ref: 'area', name, parent: null, ...at(0, 0), worldShape: true, floors: [{ level: 0, y: 20, tag, polygon: rect(3000, 2000).map(([u, v]) => [u + x * 1000, v + z * 1000]) }] });
test('a path over a bed or a playing court, not beside it nor over a lawn', () => {
  assert.deepEqual(rules([...road(), plot('bed', 0, 0, 'garden-bed')]), ['path over a plot: road / bed']);
  assert.deepEqual(rules([...road(), plot('court', 0, 2.5, 'pitch')]), ['path over a plot: road / court']);
  assert.deepEqual(rules([...road(), plot('bed', 0, 3.1, 'garden-bed'), plot('lawn', 0, 0, 'lawn')]), []);
});
test('one thing across the whole of a path, not one that leaves a way past or that a path ends at', () => {
  const stairs = (x, z) => thing('stairs', x, z, { solids: [box(500, 1500, 300)] });
  assert.deepEqual(rules([...road(), stairs(0, 0)]), ['across a path: stairs / road', 'in a path: stairs / road']);
  assert.deepEqual(rules([...road(), stairs(0, 1.4)]), ['in a path: stairs / road']);
  assert.deepEqual(rules([...road(), stairs(19.5, 0)]).filter((r) => r.startsWith('across')), []);
});
test('two gates of a wall or a fence in one another', () => {
  const wall = (...gates) => ({ id: `t${id++}`, ref: 'path', name: 'wall', parent: null, ...at(0, 0), worldShape: true, shape: { path: [[-9000, 0], [9000, 0]] }, openings: gates.map(([x, z, yaw, width]) => ({ at: [x * 1000, z * 1000], yaw: yaw * 1000, width: width * 1000 })) });
  assert.deepEqual(rules([wall([0, 0, 0, 3], [1, 0.2, 14, 3])]), ['gate in a gate: wall / wall']);
  assert.deepEqual(rules([wall([0, 0, 0, 3], [4, 0, 0, 3])]), []);
});
test('a path or a whole thing under water', () => {
  const dip = (x) => (Math.abs(x) < 6 ? -2 : 0);
  // the dip's edge is dry beside this pond and the whole of it is with the pond beside the road: the road hangs there too
  assert.deepEqual(rules([...road(), pond('pond', 0, 0, 5)], dip), ['over the ground: road', 'path under water: road / pond']);
  assert.deepEqual(rules([...road(), pond('pond', 0, 9, 5)], dip), ['over the ground: road']);
  assert.deepEqual(rules([thing('lamp', 0, 0, { y: -2 }), pond('pond', 0, 0, 5)], dip), ['under water: lamp / pond']);
  assert.deepEqual(rules([thing('lamp', 0, 0, { y: -0.5 }), pond('pond', 0, 0, 5)], dip), []);
});
test('what lies on the ground hangs where the dry ground falls away, not over water or a small dip', () => {
  const bank = (down) => (x) => (x > 10 ? -down : 0);
  assert.deepEqual(rules(road(), bank(1)), ['over the ground: road']);
  assert.deepEqual(rules(road(), bank(0.2)), []);
  assert.deepEqual(rules([path('road', -20, 9), thing('west', -21, 0), thing('east', 10, 0)], bank(1)), []);
  const lake = { ...pond('lake', 24, 0, 14), water: { level: 0.1 } };
  assert.deepEqual(rules([...road(), lake], bank(1)), ['path under water: road / lake']);
});
test('one thing in another; a hall counts wall by wall', () => {
  assert.deepEqual(rules([thing('crate', 0, 0), thing('barrel', 0.05, 0)]), ['in a thing: barrel / crate']);
  assert.deepEqual(rules([thing('crate', 0, 0), thing('barrel', 0.4, 0), thing('cup', 0, 0, { y: 1 })]), []);
  const hall = thing('hall', 0, 0, { solids: [box(5000, 200, 3000, 0, -5000), box(5000, 200, 3000, 0, 5000)] });
  assert.deepEqual(rules([hall, thing('sofa', 0, 0)]), []);
  assert.deepEqual(rules([hall, thing('sofa', 0, 5)]), ['in a thing: sofa / hall']);
});
test('a thing stands on the surface under it; its pieces meet end to end', () => {
  const rail = (name, z, y = 0) => ({ ...thing(name, 0, z, { y }), ref: 'rail', solids: [] }), size = { a: [2, 0.4, 8], b: [2, 0.4, 8] };
  assert.deepEqual(rules([rail('a', 0), thing('train', 0, 1)], undefined, size), ['below the surface: train / a']);
  assert.deepEqual(rules([rail('a', 0), thing('train', 0, 1, { y: 0.4 }), rail('b', 8)], undefined, size), []);
  assert.deepEqual(rules([rail('a', 0), rail('b', 8, 0.3)], undefined, size), ['a step between surfaces: b / a']);
  assert.deepEqual(rules([rail('a', 0), rail('b', 7)], undefined, size), ['surfaces in each other: b / a']);
});
test('two posts of a kind at one place', () => {
  const size = { a: [0.4, 4, 0.4], b: [0.4, 4, 0.4] };
  assert.deepEqual(rules([thing('a', 0, 0), thing('b', 2, 0)], undefined, size), ['twice: b / a']);
  assert.deepEqual(rules([thing('a', 0, 0), thing('b', 6, 0)], undefined, size), []);
});
test("ground over a building's floor; a path that ends short", () => {
  assert.deepEqual(rules([house('house', 0, 0)], (x) => (x > 0 ? 0.5 : 0)), ['ground over a floor: house']);
  assert.deepEqual(rules([house('house', 0, 0)], (x) => (x > 3 ? 0.5 : 0)), []);
  assert.deepEqual(rules([path('road', -20, 20), thing('west', -21, 0)]), ['ends in open ground: road']);
  // at the rim of the world's own ground the far land takes it on
  assert.deepEqual(rules([path('road', -64, 64)]), []);
  assert.deepEqual(rules([path('road', -64, 62), thing('east', 40, 20)]), ['ends in open ground: road']);
});
test('known.json is held by place: a new one, one that moved and one that grew are new; a mended one must come out', () => {
  const k = { rule: 'in a path', thing: 'lamp', by: 'road', at: [5, 0], m: 0.5 };
  assert.deepEqual(against([{ ...k, at: [5.5, 0], m: 0.55 }], [k]), { fresh: [], gone: [] });
  assert.equal(against([{ ...k, at: [9, 0] }], [k]).fresh.length, 1);
  assert.equal(against([{ ...k, m: 0.8 }], [k]).fresh.length, 1);
  assert.equal(against([k, { ...k, thing: 'bench' }], [k]).fresh.length, 1);
  assert.deepEqual(against([], [k]).gone, [k]);
});

for (const template of templates()) test(`${template}: nothing new lies where it can't`, async () => {
  const facts = factsOf(template), sizes = await sizesOf(facts), { fresh, gone } = against(wrong(facts, sizes), known[template] ?? []);
  assert.deepEqual(fresh.map(line), [], 'new in this template: move it, or lead the path round it');
  assert.deepEqual(gone.map(line), [], 'mended: take these lines out of tools/check/template-clear/known.json (clear.mjs --write)');
  if (template !== 'eden-2026') return;
  // and it does see a change: a bench put into a path, a house put on one
  const all = new Map(facts.things.map((t) => [t.name, t])), bench = all.get('promenade-bench-4'), cabin = all.get('lake-cabin-4');
  bench.world = [30000, 0, 91000, 0]; cabin.world = [60000, cabin.world[1], 91000, 0];
  const planted = against(wrong(facts, sizes), known[template]).fresh.map(line);
  assert.ok(planted.some((l) => l.startsWith('in a path: promenade-bench-4 /')), planted.join('\n'));
  assert.ok(planted.some((l) => l.startsWith('path in a building:') && l.includes('/ lake-cabin-4')), planted.join('\n'));
});
