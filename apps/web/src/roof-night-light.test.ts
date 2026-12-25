// Offline: node --test apps/web/src/roof-night-light.test.ts
// The night map is painted from above, so it can't tell a floor from the roof over it: a roof takes no light from the
// lamps under it, and nothing that lay lit before goes dark (ground on a hill, stairs, a floor under a high lamp).
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GodWorldLiving } from './world-env.ts';
import { installNightLighting, poolBase, UNDER_ROOF_GLSL } from './WorldNightLights.ts';

const [, args, body] = /float edenUnderRoof\(([^)]*)\)\s*\{([\s\S]*?)\n\}/.exec(UNDER_ROOF_GLSL)!;
const fn = new Function('smoothstep', ...args.split(',').map((a) => a.trim().split(' ')[1]), body) as (s: (a: number, b: number, x: number) => number, rise: number, up: number) => number;
const kept = (rise: number, up: number) => fn((a, b, x) => THREE.MathUtils.smoothstep(x, a, b), rise, up);

test('a roof over a lamp keeps none of its light; floors, tables, walls and ceilings keep all of it', () => {
  assert.equal(kept(3.7, 1), 0, 'flat roof'); assert.ok(kept(2.4, 1) < 0.11, 'low eave'); assert.equal(kept(3, Math.cos(Math.PI / 6)), 0, 'pitched roof');
  assert.equal(kept(0, 1), 1, 'floor'); assert.equal(kept(0.8, 1), 1, 'table'); assert.equal(kept(3, 0), 1, 'wall'); assert.equal(kept(3, -1), 1, 'ceiling');
  let most = 0; for (let y = 0; y < 4; y += 0.01) most = Math.max(most, kept(y, 1) - kept(y + 0.01, 1));
  assert.ok(most < 0.035, `no line across a stair or a slope: ${most} in a centimetre`);
});
test('the shader asks it with the way the surface faces in the world, and only of a map with no upper storey', () => {
  installNightLighting(); const end = THREE.ShaderChunk.lights_fragment_end;
  assert.equal(end.match(/edenUnderRoof\(/g)?.length, 1);
  assert.match(end, /if\(uEdenLightMap\.layers<1\.5\)edenSum\*=edenUnderRoof\(vEdenNightWorld\.y-edenLight\.a,dot\(geometryNormal,viewMatrix\[1\]\.xyz\)\);/);
  assert.match(THREE.ShaderChunk.lights_pars_begin, /float edenUnderRoof\(/); assert.match(THREE.ShaderChunk.lights_fragment_begin, /vec3 geometryNormal = /);
});
test('ground stays lit on a hill however steep; on ground that climbs little a pool keeps its height', () => {
  assert.equal(poolBase(() => 0, 0, 0, 0, 3.2), 0); assert.equal(poolBase((x) => x * 0.2, 0, 0, 0, 3.2), 0, 'a gentle slope as before');
  for (const steep of [0.5, 1, 2]) for (const turn of [0, 0.2, 0.39]) {
    const hill = (x: number, z: number) => steep * (x * Math.cos(turn) + z * Math.sin(turn)), base = poolBase(hill, 0, 0, 0, 3.2);
    for (let r = 0; r <= 4.4; r += 0.2) assert.equal(kept(hill(r * Math.cos(turn), r * Math.sin(turn)) - base, 1), 1, `slope ${steep}, ${r.toFixed(1)} m up it`);
  }
  assert.equal(kept(3.2 - poolBase(() => 0, 0, 0, 0, 3.2, 5.5), 1), 1, 'a bridge or balcony under a lamp 5.5 m high');
});
type Pool = { base: number; layer?: number };
/** A world's pools as the scan finds them and as the map gets them, and how often the ground was asked. */
const world = (things: { def: object; pose?: object; id?: string; in?: object }[], groundAt: (x: number, z: number) => number, daylight = 0) => {
  let asked = 0; const defs = new Map<string, object>(), poses = new Map<string, object>();
  const entities = new Map(things.map((t, i) => { const def = `${t.id ?? 'lamp'}-${i}`; defs.set(def, t.def); poses.set(`e${i}`, t.pose ?? {}); return [`e${i}`, { id: `e${i}`, def, ...(t.in ? { in: t.in } : {}) }]; }));
  const model = { entities, state: {}, constants: { extent: 100 }, ground: () => ({ extent: [-100, -100, 100, 100] }), resolvedDef: (d: string) => defs.get(d), worldPose: (e: { id: string }) => ({ x: 0, y: 0, z: 0, yaw: 0, s: 1, ...poses.get(e.id) }) };
  const living = new GodWorldLiving({ active: true, seq: 1, group: new THREE.Group(), model, groundAt: (x: number, z: number) => { asked++; return groundAt(x, z); } } as never), l = living as unknown as { sourcePools: Pool[]; roofBases(): number[] | null };
  living.update(1000, daylight); const n = asked;
  return { found: l.sourcePools, bases: () => l.roofBases(), asked: n, night: () => { asked = 0; living.update(1100, 0); return asked; } };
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
