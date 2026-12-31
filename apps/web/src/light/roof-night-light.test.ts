// Offline: node --test apps/web/src/light/roof-night-light.test.ts
// The night map is painted from above, so it can't tell a floor from the roof over it: a roof takes no light from the
// lamps under it, and nothing that lay lit before goes dark (ground on a hill, stairs, a floor under a high lamp).
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GodWorldLiving } from './world-env.ts';
import { installNightLighting, poolBase, storeyLayers, UNDER_ROOF_GLSL, underRoofs, type NightSource } from './WorldNightLights.ts';

const [, args, body] = /float edenUnderRoof\(([^)]*)\)\s*\{([\s\S]*?)\n\}/.exec(UNDER_ROOF_GLSL)!;
const fn = new Function('smoothstep', ...args.split(',').map((a) => a.trim().split(' ')[1]), body) as (s: (a: number, b: number, x: number) => number, rise: number, up: number) => number;
const kept = (rise: number, up: number) => fn((a, b, x) => THREE.MathUtils.smoothstep(x, a, b), rise, up);

test('a roof over a lamp keeps none of its light; floors, tables, walls and ceilings keep all of it', () => {
  assert.equal(kept(3.7, 1), 0, 'flat roof'); assert.ok(kept(2.4, 1) < 0.11, 'low eave'); assert.equal(kept(3, Math.cos(Math.PI / 6)), 0, 'pitched roof');
  assert.equal(kept(0, 1), 1, 'floor'); assert.equal(kept(0.8, 1), 1, 'table'); assert.equal(kept(3, 0), 1, 'wall'); assert.equal(kept(3, -1), 1, 'ceiling');
  let most = 0; for (let y = 0; y < 4; y += 0.01) most = Math.max(most, kept(y, 1) - kept(y + 0.01, 1));
  assert.ok(most < 0.035, `no line across a stair or a slope: ${most} in a centimetre`);
});
test('the shader asks it with the way the surface faces in the world, and only where the rule is on', () => {
  installNightLighting(); const end = THREE.ShaderChunk.lights_fragment_end;
  assert.equal(end.match(/edenUnderRoof\(/g)?.length, 2, 'the ground\'s lamps, and the upper share of small ones (#12091)'); assert.match(end, /if\(uEdenLightMap\.roofs>0\.5\)edenFrom\*=edenUnderRoof\(edenRise,/);
  assert.match(end, /if\(uEdenLightMap\.roofs>0\.5\)edenSum\*=edenUnderRoof\(vEdenNightWorld\.y-edenLight\.a,dot\(geometryNormal,viewMatrix\[1\]\.xyz\)\);/);
  assert.match(THREE.ShaderChunk.lights_pars_begin, /float edenUnderRoof\(/); assert.match(THREE.ShaderChunk.lights_fragment_begin, /vec3 geometryNormal = /);
});
test("#12091: a small lamp's upper share has a layer of its own, told by a uniform and never by a height; a floor's light still ends at the floor", () => {
  const end = THREE.ShaderChunk.lights_fragment_end, clamp = THREE.MathUtils.clamp;
  const floor = new Function("clamp", "edenRise", `return ${/edenFrom=(clamp\(\(edenRise[^;]+);/.exec(end)![1]}`) as (c: typeof clamp, rise: number) => number, small = new Function("clamp", "edenRise", `return ${/edenFrom=(clamp\(1\.0\+edenRise[^;]+);/.exec(end)![1]}`) as typeof floor;
  assert.match(end, /if\(float\(edenI\)>=uEdenLightMap\.over\)\{\s*edenFrom=clamp\(1\.0\+edenRise/); assert.ok(!/edenFoot|edenUpper\.a-edenLight\.a/.test(end), "the ground's layer, which a street lamp on higher ground also fills, has no say in it");
  assert.deepEqual([0, 2.8, 3, 4].map((y) => floor(clamp, y - 3)), [0, 0, 1, 1], "a floor 3 m up");
  assert.deepEqual([0, 0.5, 0.8, 1.4].map((y) => +small(clamp, y - 0.8).toFixed(2)), [0, 0.5, 1, 1], "a lamp on a table: the grass, half way up, the table, a face");
  const at = (base: number, over = false): NightSource => ({ x: 0, z: 0, radius: 3, intensity: 1, color: "#ffffff", base, ...(over ? { over } : {}) });
  for (const [floors, own] of [[[], 1], [[3], 2], [[3, 6], 3]] as const) { const up = floors.map((b) => at(b)), low = at(0.8, true); storeyLayers(up, undefined, [low]); assert.deepEqual([up.map((s) => s.layer), low.layer, low.intensity], [floors.map((_, i) => i + 1), own, 1]); }
  assert.ok(end.includes("edenI<=3;"), "two storeys and the small lamps");
});
test('ground stays lit on a hill however steep; on ground that climbs little a pool keeps its height', () => {
  assert.equal(poolBase(() => 0, 0, 0, 0, 3.2), 0); assert.equal(poolBase((x) => x * 0.2, 0, 0, 0, 3.2), 0, 'a gentle slope as before');
  for (const steep of [0.5, 1, 2]) for (const turn of [0, 0.2, 0.39]) {
    const hill = (x: number, z: number) => steep * (x * Math.cos(turn) + z * Math.sin(turn)), base = poolBase(hill, 0, 0, 0, 3.2);
    for (let r = 0; r <= 4.4; r += 0.2) assert.equal(kept(hill(r * Math.cos(turn), r * Math.sin(turn)) - base, 1), 1, `slope ${steep}, ${r.toFixed(1)} m up it`);
  }
  assert.equal(kept(3.2 - poolBase(() => 0, 0, 0, 0, 3.2, 5.5), 1), 1, 'a bridge or balcony under a lamp 5.5 m high');
});
type Pool = { base: number; layer?: number; over?: boolean };
/** A world's pools as the scan finds them and as the map gets them, and how often the ground was asked. */
const world = (things: { def: object; pose?: object; id?: string; in?: object }[], groundAt: (x: number, z: number) => number, daylight = 0) => {
  let asked = 0; const defs = new Map<string, object>(), poses = new Map<string, object>();
  const entities = new Map(things.map((t, i) => { const def = `${t.id ?? 'lamp'}-${i}`; defs.set(def, t.def); poses.set(`e${i}`, t.pose ?? {}); return [`e${i}`, { id: `e${i}`, def, ...(t.in ? { in: t.in } : {}) }]; }));
  const model = { entities, state: {}, constants: { extent: 100 }, ground: () => ({ extent: [-100, -100, 100, 100] }), resolvedDef: (d: string) => defs.get(d), worldPose: (e: { id: string }) => ({ x: 0, y: 0, z: 0, yaw: 0, s: 1, ...poses.get(e.id) }) };
  const living = new GodWorldLiving({ active: true, seq: 1, group: new THREE.Group(), model, groundAt: (x: number, z: number) => { asked++; return groundAt(x, z); } } as never), l = living as unknown as { sourcePools: Pool[]; sourceHalos: unknown[]; roofBases(): number[] | null };
  const clock = performance.now; performance.now = () => 0; try { living.update(1000, daylight); } finally { performance.now = clock; } const n = asked; // the scan's 3 ms for floors never run out on a busy machine
  return { found: l.sourcePools, marks: () => l.sourceHalos.length, bases: () => l.roofBases(), asked: n, night: () => { asked = 0; living.update(1100, 0); return asked; } };
};
const lamp = { components: { light: { range: 8 } } }, strand = { size: { box: [7, 0.4, 0.2] } };
test('the world\'s lamps and strings of bulbs are painted from those heights', () => {
  assert.deepEqual(world([{ def: lamp }], () => 0).bases(), [0]);
  assert.ok(world([{ def: lamp }], (x) => x).bases()![0] > 2, 'a lamp at the foot of a slope');
  assert.ok(Math.abs(world([{ def: { ...lamp, size: { box: [0.4, 4.3, 0.4] } } }], () => 0).bases()![0] - 0.87) < 1e-9, 'a 4.3 m street lamp that names no height lights a deck 2.8 m up');
  const flat = world([{ def: strand, pose: { y: 2.3 }, id: 'festoon' }], () => 0).bases()!; assert.equal(flat.length, 8); assert.ok(flat.every((b) => b === 0));
  assert.ok(world([{ def: strand, pose: { y: 5.4 }, id: 'festoon' }], () => 0).bases()!.every((b) => 3 - b < 2), 'bulbs over a balcony 3 m up light its floor');
});
test('a world with a light on an upper storey is left as it was, and by day nothing more is asked of the ground', () => {
  const desk = { def: {}, pose: { y: 3 } }, up = { def: lamp, pose: { y: 3.75 }, in: { parent: 'e1' } }, w = world([{ def: lamp }, desk, up], (x) => x);
  assert.deepEqual(w.found.map((s) => [s.layer ?? 0, s.base]), [[0, 0], [1, 3]]); assert.equal(w.bases(), null, 'no base is lifted'); assert.ok(w.asked < 8, `${w.asked} ground questions`);
  const day = world([{ def: lamp }], (x) => x, 1); assert.ok(day.asked < 8, `${day.asked} by day`); assert.ok(day.night() >= 16, 'asked when night falls'); assert.equal(day.night(), 0, 'and once');
});
test('#12091: a small lamp whose def names no light is no reason to leave the roofs lit: upstairs it glows, and lights once a large one does', () => {
  const small = (lit = true) => ({ make: { args: { shapes: [{ kind: 'cone', at: [0, 0.1, 0], r: 0.02, h: 0.06, role: 'flame' }], looks_table: [{ part: 'flame', field: 'lit', do: 'flame', at: { true: 1000, false: 0 } }] } }, state: { lit: { default: lit } } });
  const desk = { def: {}, pose: { y: 3 } }, below = { def: small(), pose: { y: 0.8 } }, up = (def: object) => ({ def, pose: { y: 3.75 }, in: { parent: 'e1' } });
  for (const lit of [true, false]) {
    const w = world([{ def: lamp }, desk, up(small(lit)), below], () => 0);
    assert.deepEqual(w.found.map((p) => [p.layer ?? 0, p.base, !!p.over]), [[0, 0, false], [1, 0.8, true], [0, 0, false]], 'the street lamp and the one below, which has two shares'); assert.deepEqual(w.bases(), [0, 0.8, 0], 'the rule stands'); assert.equal(w.marks(), lit ? 3 : 2, 'each lit one glows');
  }
  assert.deepEqual(world([{ def: lamp }, desk, up(small()), up(lamp)], () => 0).found.map((p) => [p.layer ?? 0, p.base]), [[0, 0], [1, 3], [1, 3]], 'with a large one upstairs both light its floor');
  assert.deepEqual(world([{ def: small(), pose: { y: 2.6 } }], () => 0).found.map((p) => [p.layer ?? 0, p.base]), [[1, 1.2], [0, 0]], 'hung over open ground it lights the ground');
});
test('a carried lantern set down on a deck 3 m up lights that deck, found there or brought there; the roof over it stays dark', () => {
  const lantern = { tags: ['recorded-item'], components: { light: { at: [0, 0.17, 0], range: 4 } } }, obj = new THREE.Group(), moving = new Set(['l']);
  const model = { entities: new Map([['l', { id: 'l', def: 'lantern' }]]), state: {}, constants: { extent: 100 }, ground: () => ({ extent: [-100, -100, 100, 100] }), resolvedDef: () => lantern, worldPose: () => ({ x: 0, y: 0, z: 0, yaw: 0, s: 1 }) };
  const living = () => new GodWorldLiving({ active: true, seq: 1, group: new THREE.Group(), model, groundAt: () => 0, movingLights: () => moving, lightObject: () => obj } as never);
  const base = (w: GodWorldLiving) => (w as unknown as { roofBases(): number[] }).roofBases()[0], lit = (b: number) => { assert.ok(kept(3 - b, 1) > 0.999, `the deck, from ${b}`); assert.equal(kept(6.5 - b, 1), 0, 'a roof over it'); };
  const carried = living(); carried.update(1000, 0); assert.equal(base(carried), 0, 'on the ground as before');
  obj.position.set(4, 3, 0); carried.update(1016, 0); lit(base(carried)); carried.dispose();
  const found = living(); found.update(1000, 0); lit(base(found)); found.dispose();
});
/** A page that asks one floor a frame: ground lamps, and lamps standing on a slab 3 m up. */
const streamed = (t: { mock: { method(o: object, k: string, f: () => number): unknown } }, all: [string, number, number][], slab: boolean, drawn = (_: string) => true) => {
  let clock = 0, now = 1000; t.mock.method(performance, 'now', () => clock += 4);
  const group = new THREE.Group(); if (slab) { const m = new THREE.Mesh(new THREE.BoxGeometry(60, 0.2, 6), new THREE.MeshBasicMaterial()); m.position.y = 2.9; group.add(m); group.updateMatrixWorld(true); }
  const entities = new Map(all.map(([id, x, y]) => [id, { id, def: 'lamp', p: [x, y, 0] }])), model = { entities, state: {}, constants: { extent: 100 }, ground: () => ({ extent: [-100, -100, 100, 100] }), resolvedDef: () => lamp, worldPose: (e: { p: number[] }) => ({ x: e.p[0], y: e.p[1], z: 0, yaw: 0, s: 1 }) };
  const layer = { active: true, seq: 1, group, model, groundAt: () => 0, lightCandidates: () => [...entities.values()].filter((e) => drawn(e.id)) }, living = new GodWorldLiving(layer as never);
  return { layer, living, frame: () => { now += 600; living.update(now, 0); return underRoofs(); }, pools: () => (living as unknown as { sourcePools: Pool[] }).sourcePools };
};
test('ground lamps first, an upstairs one known later: the rule is never on, and once seen it stays off', (t) => {
  const up: [string, number, number][] = [0, 1, 2, 3].map((i) => [`up${i}`, i * 5, 3]), seen = new Set(['a', 'b']);
  const w = streamed(t, [['a', 0, 0], ['b', 5, 0], ...up], true, (id) => seen.has(id));
  for (let i = 0; i < 5; i++) assert.equal(w.frame(), false, 'only ground lamps drawn, the others in the record');
  for (const [id] of up) seen.add(id); w.layer.seq++;
  for (let i = 0; i < 8; i++) assert.equal(w.frame(), false, `floors being asked, frame ${i}`);
  assert.equal(w.pools().filter((s) => s.layer).length, 4); assert.ok(w.pools().every((s) => Math.abs((s.base ?? 0) - (s.layer ? 3 : 0)) < 1e-6));
  for (const [id] of up) { seen.delete(id); w.layer.model.entities.delete(id); } w.layer.seq++;
  for (let i = 0; i < 5; i++) assert.equal(w.frame(), false, 'gone again: still off for this visit');
  w.living.dispose();
});
test('a world of one storey: the rule comes on once, when the last floor is known, and stays', (t) => {
  const w = streamed(t, [['a', 0, 0], ['tall', 5, 6], ['tall2', 9, 6]], false), on = Array.from({ length: 10 }, () => w.frame());
  assert.equal(on[0], false, 'two floors still to ask'); assert.equal(on.at(-1), true); assert.equal(on.filter((v, i) => i && v !== on[i - 1]).length, 1, on.join());
  w.layer.model.entities.set('new', { id: 'new', def: 'lamp', p: [12, 6, 0] }); w.layer.seq++;
  for (let i = 0; i < 5; i++) assert.equal(w.frame(), true, 'a new lamp being asked does not switch it');
  w.living.dispose(); assert.equal(underRoofs(), false);
});
test('the whole record is looked through once, however long a high lamp stays undrawn', (t) => {
  const all: [string, number, number][] = [['a', 0, 0], ['far', 40, 6], ...Array.from({ length: 200 }, (_, i): [string, number, number] => [`g${i}`, 60, 0])];
  const w = streamed(t, all, false, (id) => id === 'a'); let reads = 0; const def = w.layer.model.resolvedDef; w.layer.model.resolvedDef = () => { reads++; return def(); };
  w.frame(); assert.equal(reads, all.length, 'the first scan: each light once');
  for (let i = 0; i < 20; i++) { w.layer.seq++; assert.equal(w.frame(), false, 'one floor still unknown'); }
  assert.equal(reads, all.length + 20, 'later scans: the drawn lamp alone'); w.living.dispose();
});
