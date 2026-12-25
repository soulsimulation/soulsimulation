// A shore that goes on past the world's edge (#10681, scenery.mesh.ts): the ground, the wet strip and the sea meet what lies inside without a step or a gap.
// Run: node --test apps/web/src/gen-mesh/scenery-shore.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Terrain, type Ground } from '@souls/ground';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
Object.assign(globalThis, { location: new URL('http://offline.invalid/w/fixture') });
await import('./scenery.mesh.ts');
const { meshFor } = await import('./registry.ts'), { MaterialLib } = await import('./materials.ts');
type V2 = [number, number];
// a coast that runs from west to east, aslant, with land in the north; the lake ends 160 m past the world's own ground (x -640 to 640)
const coast = (x: number) => 300 + x * 0.12 + 6 * Math.sin(x / 90), line = (from: number, to: number): V2[] => Array.from({ length: Math.round((to - from) / 20) + 1 }, (_, i) => { const x = from + i * 20; return [x, coast(x)]; });
const LEVEL = -0.28, lake: V2[] = [...line(-800, 800), [800, 800], [-800, 800]], sea: V2[] = [...line(-3000, 3000), [3000, 30000], [-3000, 30000]];
function farLand(calm: number, waters = true): Record<string, THREE.Mesh> {
  const ground = { schema: 'ground/1', base: 0, extent: [-600, -600, 600, 600], landforms: [{ id: 'bed', kind: 'carve', area: lake, bed: -1.28, edge: 12 }], waters: waters ? [{ id: 'lake', area: lake, level: LEVEL }] : [] } as unknown as Ground, terrain = new Terrain(ground);
  const w = new WorldModel({ constants: { extent: 1200, ground: 'land' }, seed: 'far', state: { ground: { palette: 'desert' } } as never }); for (const d of CORE_KIT as DefInput[]) w.defineDef(d, 'core', 0);
  const r = applyBatch(w, { ops: [{ op: 'place', def: 'core/far-land@1', p: [0, 0], params: { radius: 2400, sea: { level: LEVEL, c: '#17527a', murk: 0.98, calm, beach: 16, wet: { c: '#7d776b', up: 4.3, under: 8 }, pts: sea } } }] } as never, 'god', 1); assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  Object.defineProperty(w, 'ground', { value: () => ground }); Object.defineProperty(w, 'terrain', { value: terrain });
  const e = [...w.entities.values()].find((x) => (w.resolvedDef(x.def)?.make as { gen?: string }).gen === 'far-land/1')!, def = w.resolvedDef(e.def)!, params: Record<string, unknown> = {};
  for (const [k, f] of Object.entries(def.params)) if ((f as { default?: unknown }).default !== undefined) params[k] = (f as { default?: unknown }).default;
  Object.assign(params, e.params ?? {});
  const obj = meshFor(def)!.build({ def, entity: e, params, args: {}, baked: w.bake(def, e.params ?? {}, 0, e.shape), model: w, materials: new MaterialLib(), tint: (_: string, f: string) => f } as never) as THREE.Object3D, all: Record<string, THREE.Mesh> = {};
  obj.updateMatrixWorld(true); obj.traverse((o) => { if ((o as THREE.Mesh).isMesh) all[o.name] = o as THREE.Mesh; }); return Object.assign(all, { terrain } as never);
}
const ray = new THREE.Raycaster(), height = (m: THREE.Mesh, x: number, z: number) => { ray.set(new THREE.Vector3(x, 50, z), new THREE.Vector3(0, -1, 0)); return ray.intersectObject(m, false)[0]?.point.y ?? NaN; };
const far = farLand(1), terrain = (far as unknown as { terrain: Terrain }).terrain;

test('by the shore the ground does not step at the world\'s edge down to the water, and little below it, where the ring may stand out', () => {
  for (const [edge, out] of [[-640, -1], [640, 1]]) for (let d = -25; d <= 12; d++) {
    const z = coast(edge) + d, inside = terrain.sample(edge - out * 0.05, z), past = Math.max(height(far['far land: ground'], edge + out * 0.05, z), height(far['far land: ground by the shore'], edge + out * 0.05, z));
    if (inside > LEVEL - 0.5) assert.ok(Math.abs(inside - past) < (inside > LEVEL ? 0.03 : 0.3), `x ${edge}, ${d} m past the coast: ${inside.toFixed(3)} inside, ${past.toFixed(3)} past it`);
  }
});
test('the ground keeps its height as far as the lake goes, for the world\'s paint lies on it to there, and is gone 60 m on', () => {
  const by = far['far land: ground by the shore'];
  for (const s of [-1, 1]) { for (let x = 645; x < 798; x += 9) for (const d of [-20, -5, 0, 3]) { const want = terrain.sample(s * 639.95, coast(s * 639.95) + d), is = height(by, s * x, coast(s * x) + d); assert.ok(Math.abs(want - is) < 0.05, `x ${s * x}, ${d} m: ${is.toFixed(3)}, at the edge ${want.toFixed(3)}`); } assert.ok(Number.isNaN(height(by, s * 860, coast(s * 860)))); }
});
test('the far sea begins under the lake\'s end, not beside it: no row of dots over the water', () => {
  const shader = { uniforms: {} as Record<string, THREE.IUniform>, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader };
  (far['far land: sea water'].material as THREE.Material).onBeforeCompile(shader as never, undefined as never);
  const [x0, , x1, z1] = (shader.uniforms.uWithout.value as THREE.Vector4).toArray(); for (const [at, end] of [[-x0, 800], [x1, 800], [z1, 800]]) assert.ok(at < end - 0.2 && at > end - 2, `left out to ${at}, the lake ends at ${end}`);
});
test('along the shore past the lake the wet strip lies over the ground all the way to the water', () => {
  for (const s of [-1, 1]) for (let x = 810; x < 1100; x += 7) for (const d of [-2, -1, -0.4]) { const strip = height(far['far land: wet strip'], s * x, coast(s * x) + d), under = height(far['far land: ground'], s * x, coast(s * x) + d); if (!Number.isNaN(strip)) assert.ok(strip > under, `x ${s * x}, ${d} m: strip ${strip.toFixed(3)}, ground ${under.toFixed(3)}`); }
});
test('a sea that is not calm (a phone\'s too), or a world without a lake of its own, has no such ground', () => { assert.equal(farLand(0)['far land: ground by the shore'], undefined); assert.equal(farLand(1, false)['far land: ground by the shore'], undefined); });
