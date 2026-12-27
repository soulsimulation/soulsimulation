// #10677: land past the view's end is for computers. A phone draws what it drew before it: the same meshes, triangles and texture reads.
// Run: node --test apps/web/src/gen-mesh/scenery-phone.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import * as THREE from 'three';
import { TILE_M } from '@souls/ground';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { landGoesOn } from './beyond.ts';
import { openSea } from './scenery.mesh.ts';
import { MARS_FAR_LAND, MARS_PANORAMA } from '../../../../tools/god-skill/e2e/marsland-far-data.mjs';
const index = new URL('./index.ts', import.meta.url).href, hook = registerHooks({ load(url, ctx, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, ctx); } });
Object.assign(globalThis, { location: new URL('http://offline.invalid/w/fixture?quality=phone') });
const { WorldEntityLayer } = await import('../WorldEntityLayer.ts').finally(() => hook.deregister());
Object.assign(globalThis, { window: globalThis });   // the page's parts are loaded: from here on it is a phone's

function world(extent = 1200, farLand: unknown = MARS_FAR_LAND) {
  const w = new WorldModel({ constants: { extent, ground: 'land' }, seed: 'far', state: { ground: { palette: 'desert' } } as never });
  for (const d of CORE_KIT as DefInput[]) w.defineDef(d, 'core', 0);
  const r = applyBatch(w, { ops: [{ op: 'place', def: 'core/far-land@1', p: [0, 0], params: farLand as never }, { op: 'place', def: 'core/panorama@1', p: [0, 0], params: MARS_PANORAMA as never }] } as never, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  return w;
}
function build(w: WorldModel, gen: string) {
  const e = [...w.entities.values()].find((x) => w.resolvedDef(x.def)?.make.kind === 'gen' && (w.resolvedDef(x.def)!.make as { gen: string }).gen === gen)!;
  const def = w.resolvedDef(e.def)!, b = meshFor(def)!;
  const params: Record<string, unknown> = {};
  for (const [k, f] of Object.entries(def.params)) if ((f as { default?: unknown }).default !== undefined) params[k] = (f as { default?: unknown }).default;
  Object.assign(params, e.params ?? {});
  const ctx = { def, entity: e, params, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx;
  return { obj: b.build(ctx)!, def, baked: ctx.baked, builder: b };
}

/** Triangles and texture reads of each mesh, as counted on main before land went on past the view (a1d6ba88a0). */
const BEFORE: Record<number, Record<string, readonly [number, number]>> = {
  1200: { 'far land: ground': [24000, 3], 'far land: strip 1': [3310, 3], 'far land: strip 2': [486, 3], 'far land: strip 3': [408, 3], 'far land: roads': [7418, 3], 'far land: poles': [1170, 0], 'far land: wires': [504, 0], 'far land: shrubs': [30000, 0], 'far land: sea': [9, 0], panorama: [18224, 0] },
  4000: { 'far land: ground': [24000, 3], 'far land: strip 1': [1186, 3], 'far land: strip 2': [74, 3], 'far land: strip 3': [424, 3], 'far land: roads': [3006, 3], 'far land: poles': [576, 0], 'far land: wires': [240, 0], 'far land: shrubs': [30000, 0], 'far land: sea': [9, 0], panorama: [18224, 0] },
};
test('a phone draws no triangle, mesh or texture read more than before the land went on (#10677)', () => {
  assert.equal(landGoesOn(), false);
  for (const extent of [1200, 4000]) {
    const w = world(extent), seen: Record<string, readonly [number, number]> = {};
    for (const gen of ['far-land/1', 'panorama/1']) build(w, gen).obj.traverse((o) => {
      const m = o as THREE.InstancedMesh; if (!m.geometry) return;
      const own = m.material as THREE.ShaderMaterial, s = own.isShaderMaterial ? own : { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; if (!own.isShaderMaterial) own.onBeforeCompile(s as never, null as never);
      seen[m.name] = [Math.round((m.geometry.index?.count ?? m.geometry.attributes.position.count) / 3 * (m.count ?? 1)), s.fragmentShader.split('texture2D(').length - 1];
    });
    assert.deepEqual(seen, BEFORE[extent]);
  }
});

const shaderOf = (m: THREE.Material) => { const s = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; m.onBeforeCompile(s as never, null as never); return s.fragmentShader; };
test('the hills round a green world stay one ring of 1,152 triangles on a phone, with the strip that joins it to the land, and nothing lies behind them (#10677)', () => {
  const layer = new WorldEntityLayer((p: string) => p) as unknown as { model: unknown; horizon: THREE.Mesh; buildHorizon(): void }, tris = () => { const n: number[] = []; layer.horizon.traverse((o) => n.push((o as THREE.Mesh).geometry.index!.count / 3)); return n; };
  layer.model = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'green', state: { ground: { palette: 'grass' } } as never }); layer.buildHorizon(); layer.buildHorizon(); assert.deepEqual(tris(), [1152 + 4096]); assert.doesNotMatch(shaderOf(layer.horizon.material as THREE.Material), /texture2D/);
  location.search = '?quality=full'; try { layer.buildHorizon(); assert.deepEqual(tris(), [8064 + 4096, 4608]); for (const m of [layer.horizon, layer.horizon.children[0] as THREE.Mesh]) assert.match(shaderOf(m.material as THREE.Material), /float wood = /, 'woods on green land, and they go on past the hills'); } finally { location.search = '?quality=phone'; }
});

test('far-land/1: a large world\'s sea is let go before the view ends, a world of today\'s size keeps its water (#10314)', () => {
  const land = { ...(MARS_FAR_LAND as object), sea: { pts: [[-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1600]], level: -1.2 } };
  const sea = (extent: number) => {
    let mat!: THREE.Material; build(world(extent, land), 'far-land/1').obj.traverse((o) => { if (o.name === 'far land: sea') mat = (o as THREE.Mesh).material as THREE.Material; });
    const s = { vertexShader: '', fragmentShader: '', uniforms: {} as Record<string, { value: unknown }> }; mat.onBeforeCompile(s as never, null as never); return { key: mat.customProgramCacheKey(), bed: s.uniforms.uBed?.value as THREE.Vector3 | undefined };
  };
  const small = sea(1200), large = sea(3000), side = Math.ceil(1500 / TILE_M) * TILE_M;
  assert.equal(small.key, 'l3-water-still'); assert.equal(small.bed, undefined);
  assert.equal(large.key, 'l3-water-still-let-go'); assert.ok(Math.abs(large.bed!.z - (Math.hypot(side, side) + 300)) < 0.01, `the bed ends where the ring does, ${large.bed!.z}`);
});

test('the panorama\'s foot: water by bearing in a world of today\'s size, also where the world\'s own sea is in a large one', () => {
  const pano = (w: WorldModel) => { let mesh!: THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>; build(w, 'panorama/1').obj.traverse((o) => { if ((o as THREE.Mesh).isMesh) mesh = o as typeof mesh; }); return mesh; };
  const pts = [[-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1600]], sea = { pts, level: -1.2 }, land = { ...(MARS_FAR_LAND as object), sea };
  for (const small of [world(1200, land), world(3000, { ...land, sea: null })]) {
    const m = pano(small); assert.match(m.material.vertexShader, /far\.z < 0\.0 \? 0e\+0 : 0e\+0 - far\.z/, 'no land goes on here: ranges and foot stand as they always have'); assert.equal(m.geometry.attributes.water, undefined); assert.ok(!('uSea' in m.material.uniforms)); assert.doesNotMatch(m.material.fragmentShader + m.material.vertexShader, /seaThere|vWater|undefined/);
  }
  // where the drawing stops, 30 km out, the sea and its shore go on; the shore keeps its places
  const large = world(3000, land), open = [[-1000, 1600], [2000, 1700], [2000, 3_000_000], [-3_000_000, 3_000_000], [-3_000_000, 1600]]; assert.deepEqual(openSea(large), open);
  // its east border leaves the shore straight out to sea: no shore where the bearings say that there is water beside it; the west one runs along them and is one
  const wider = openSea(large, { from: 100, to: 262 })!; assert.equal(wider.length, 6); assert.deepEqual([...wider.slice(0, 2), ...wider.slice(3)], open); assert.ok(wider[2][0] > 2_900_000 && Math.abs(wider[2][1] - 520_944) < 1, `${wider[2]}`);
  assert.deepEqual(openSea(large, { from: 185, to: 262 }), open, 'no water by bearing there: a shore');
  const m = pano(large), water = m.geometry.attributes.water, far = m.geometry.attributes.far, n = m.material.uniforms.uSea.value.length; assert.ok(n >= 5 && m.material.fragmentShader.includes(`uniform vec2 uSea[${n}]`)); assert.equal(water.count, m.geometry.attributes.position.count);
  for (let i = 0; i < far.count; i++) assert.equal(water.getX(i) >= 0, far.getX(i) < 0, 'the foot has a water colour, a range none');
  // a shore of many corners: those that change it least go
  const fine = Array.from({ length: 200 }, (_, i) => [-1000 + i * 15, 1600 + (i === 100 ? 90 : i % 2)]), many = (pano(world(3000, { ...land, sea: { ...sea, pts: [...fine, ...pts.slice(2)] } })).material.uniforms.uSea.value as THREE.Vector2[]).map(({ x, y }) => [x, y]);
  assert.equal(many.length, 48); assert.ok(many.some(([x, z]) => x === 500 && z === 1690), 'the headland stays');
});
