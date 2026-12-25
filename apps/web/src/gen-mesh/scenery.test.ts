// far-land/1 and panorama/1 mesh halves build without a browser (lane MARSLAND-FAR): the Mars data draws within budget,
// nothing of the far land lies on the walkable terrain, the ground ring meets the terrain's edge, the pole line stands
// outside, and the panorama carries every range.
//   node --test apps/web/src/gen-mesh/scenery.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { SKY_DEPTH } from '../atmosphere/sky-depth.ts';
import { TILE_M } from '@souls/ground';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { openSea } from './scenery.mesh.ts';
import { MARS_FAR_LAND, MARS_PANORAMA } from '../../../../tools/god-skill/e2e/marsland-far-data.mjs';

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

test('far-land/1: Mars data within budget, nothing on the walkable terrain, joined at its edge', () => {
  const w = world(), { obj, def, baked, builder } = build(w, 'far-land/1');
  assert.equal(def.layer, 'decor'); assert.ok(def.tags.includes('horizon')); assert.equal(baked.colliders.length, 0); assert.ok(builder.world);
  const st = obj.userData.farLand as { tris: number; draws: number; shrubs: number; poles: number };
  assert.ok(st.tris > 20000 && st.tris < 75000, `tris ${st.tris}`);
  assert.ok(st.draws <= 10, `draws ${st.draws}`);
  assert.ok(st.poles > 20 && st.shrubs > 200, JSON.stringify(st));
  const [ex0, ez0, ex1, ez1] = w.ground().extent, R = [Math.floor(ex0 / TILE_M) * TILE_M, Math.floor(ez0 / TILE_M) * TILE_M, Math.ceil(ex1 / TILE_M) * TILE_M, Math.ceil(ez1 / TILE_M) * TILE_M];
  const inside = (x: number, z: number) => x > R[0] + 0.01 && x < R[2] - 0.01 && z > R[1] + 0.01 && z < R[3] - 0.01;
  let ringEdge = 0, ringMin = Infinity;
  obj.traverse((o) => {
    const m = o as THREE.Mesh; if (!m.isMesh || !m.geometry?.index) return;
    const p = m.geometry.attributes.position, idx = m.geometry.index;
    if (o.name === 'far land: ground') { for (let i = 0; i < p.count; i++) { const x = p.getX(i), z = p.getZ(i); ringMin = Math.min(ringMin, Math.max(Math.abs(x), Math.abs(z))); if (Math.abs(Math.max(Math.abs(x), Math.abs(z)) - R[2]) < 0.01) ringEdge++; } return; }
    if (!/strip|roads/.test(o.name)) return;
    // ribbons: no triangle's centroid on the walkable terrain (straddling quads are split; at most a sliver remains)
    for (let t = 0; t < idx.count; t += 3) { const a = idx.getX(t), b = idx.getX(t + 1), c = idx.getX(t + 2); const cx = (p.getX(a) + p.getX(b) + p.getX(c)) / 3, cz = (p.getZ(a) + p.getZ(b) + p.getZ(c)) / 3; assert.ok(!inside(cx, cz) || Math.min(cx - R[0], R[2] - cx, cz - R[1], R[3] - cz) < 3, `${o.name} triangle at ${cx.toFixed(1)},${cz.toFixed(1)} on the terrain`); }
  });
  assert.ok(Math.abs(ringMin - R[2]) < 0.01, `ring starts at ${ringMin}, terrain ends at ${R[2]}`);
  assert.ok(ringEdge >= 300, `ring vertices on the edge: ${ringEdge}`);
});

test('far-land/1: a dashed road goes on as core/street draws it: the whole width asphalt, no shoulder, no yellow (#10526)', () => {
  const road = (lines: unknown, more = {}) => { const { obj } = build(world(1200, { roads: [{ pts: [[-2000, 0], [2000, 0]], w: 12, lines, ...more }] }), 'far-land/1'), m = obj.getObjectByName('far land: roads') as THREE.Mesh, c = m.geometry.attributes.color.array, p = m.geometry.attributes.position; let yellow = 0, light = 0, far = 0, wide = 0;
    for (let i = 0; i < p.count; i++) { const [r, g, b] = [c[i * 3], c[i * 3 + 1], c[i * 3 + 2]]; if (b < g * 0.5) yellow++; if (Math.abs(p.getZ(i)) < 0.1 && b > 0.5) { light++; far = Math.max(far, Math.abs(p.getX(i))); } wide = Math.max(wide, Math.abs(p.getZ(i))); } return { yellow, light, far, wide }; };
  assert.ok(road(true).yellow > 0);
  const d = road('dashed'); assert.equal(d.yellow, 0); assert.ok(Math.abs(d.wide - 6) < 0.01, `${d.wide}`);
  assert.ok(road('dashed', { middle: '#c79a1e' }).yellow > 200);
  const w = world(1200, { roads: [{ pts: [[-2000, 0], [2000, 0]], w: 12, lines: 'dashed' }] }), edge = Math.ceil(600 / TILE_M) * TILE_M, at = (build(w, 'far-land/1').obj.getObjectByName('far land: roads') as THREE.Mesh).geometry.attributes.position;
  let near = Infinity; for (let i = 0; i < at.count; i++) near = Math.min(near, Math.abs(at.getX(i))); assert.ok(Math.abs(edge - near - 6) < 0.01, `it begins ${edge - near} m inside the edge, under the world's own road`);
  assert.ok(d.light > 200 && d.far > 900 && d.far < 1100, JSON.stringify(d));   // dashes near the world's edge only
});

/** How far the ground ring reaches from its middle: the nearest and the farthest of its outer edge. */
function reach(extent: number) {
  const { obj } = build(world(extent), 'far-land/1'), ground = obj.getObjectByName('far land: ground') as THREE.Mesh, p = ground.geometry.attributes.position, most = new Map<number, number>();
  assert.equal(obj.name, 'far land'); assert.ok(obj.userData.farLand, 'the look finds the ring by its name and its data');
  for (let i = 0; i < p.count; i++) { const a = Math.round(Math.atan2(p.getZ(i), p.getX(i)) * 1000), r = Math.hypot(p.getX(i), p.getZ(i)); most.set(a, Math.max(most.get(a) ?? 0, r)); }
  const all = [...most.values()].filter((r) => r > extent / 2 + 60); return { near: Math.min(...all), far: Math.max(...all) };
}
test('far-land/1: a world of 1.2 km keeps the radius it gives, to the metre (#10191)', () => {
  assert.equal((MARS_FAR_LAND as { radius?: number }).radius ?? 2300, 2300);
  const { near, far } = reach(1200); assert.ok(Math.abs(near - 2300) < 0.01 && Math.abs(far - 2300) < 0.01, `${near} to ${far}`);
});
test('far-land/1: a world of 4 km has its ring 300 m past its farthest corner, all the way round (#10191)', () => {
  const side = Math.ceil(2000 / TILE_M) * TILE_M, want = Math.hypot(side, side) + 300, { near, far } = reach(4000);
  assert.ok(Math.abs(near - want) < 0.01 && Math.abs(far - want) < 0.01, `${near} to ${far}, not ${want}`);
});

test('panorama/1: every range drawn, layered far to near, within budget; sea bearings carry water', () => {
  const w = world(), { obj } = build(w, 'panorama/1');
  const mesh = obj.children[0] as THREE.Mesh, st = mesh.userData.panorama as { tris: number; ranges: number };
  const given = (MARS_PANORAMA.ranges as { foothills?: number }[]).length, withFoot = (MARS_PANORAMA.ranges as { foothills?: number }[]).filter((r) => (r.foothills ?? 0.5) > 0).length;
  assert.equal(st.ranges, given + withFoot);
  assert.ok(st.tris < 30000, `tris ${st.tris}`);
  assert.equal(mesh.frustumCulled, false); assert.ok(mesh.renderOrder < 1e6, 'drawn before the sky dome');
  assert.equal((mesh.material as THREE.ShaderMaterial).uniforms.uSkyDepth, SKY_DEPTH, 'it stands before the sky, wherever that is (#10191)');
  const far = mesh.geometry.attributes.far as THREE.BufferAttribute;
  let layers = 0, waterVerts = 0; for (let i = 0; i < far.count; i++) { layers = Math.max(layers, far.getZ(i)); if (far.getZ(i) < -1.4) waterVerts++; }
  assert.equal(layers, st.ranges, 'one depth layer per range'); assert.ok(waterVerts > 1000, `water skirt vertices ${waterVerts}`);
  // no NaN vertices where facet jitter steps past a range's profile (they were dropped facets and a NaN bounding-box warning)
  for (const name of ['position', 'color'] as const) { const arr = mesh.geometry.attributes[name].array as Float32Array; assert.ok(!arr.some(Number.isNaN), `${name} has NaN`); }
});

test('#10837: a range spans one turn at most, whatever its bearings say; one that is no number draws nothing', () => {
  const w = world(), entity = [...w.entities.values()].find((e) => (w.resolvedDef(e.def)?.make as { gen?: string } | undefined)?.gen === 'panorama/1')!, water = (entity.params as { water?: unknown }).water;
  const drawn = (from: unknown, to: unknown, wet: unknown = water) => {
    entity.params = { ...entity.params, water: wet, ranges: [{ from, to, d: 15000, h: 500, foothills: 0 }] } as never;
    const mesh = build(w, 'panorama/1').obj.children[0] as THREE.Mesh, at = (n: string) => mesh.geometry.attributes[n].array as Float32Array;
    assert.ok(!at('position').some((v) => !Number.isFinite(v)), `${from} to ${to}`);
    return { ...(mesh.userData.panorama as { tris: number; ranges: number }), position: at('position'), color: at('color'), far: at('far') };
  };
  const none = drawn(NaN, 90), turn = drawn(0, 360), quarter = drawn(300, 390); assert.equal(none.ranges, 0); assert.equal(turn.ranges, 1);
  assert.equal(turn.tris - none.tris, 1200 * 8, 'a turn is 1,200 columns'); assert.equal(quarter.tris - none.tris, 300 * 8);
  // the small ones first: a page that still counts them all fails here, and does not stand still at 1e9
  for (const [from, to] of [[0, 1e4], [0, 1e9], [0, Number.MAX_VALUE], [1e9, 2e9], [-1e9, 1e9]]) assert.equal(drawn(from, to).tris, turn.tris, `${from} to ${to}`);
  for (const [from, to] of [[0, Infinity], [0, -Infinity], [0, NaN], [Infinity, 90], [-Infinity, Infinity], [1e300, 90]]) assert.equal(drawn(from, to).tris, none.tris, `${from} to ${to}`);
  // `to` before `from`: over north, the same mountains as with 360 added, however many turns it lies back
  for (const to of [30, -330, 30 - 3.6e9]) { const over = drawn(300, to); for (const k of ['position', 'color', 'far'] as const) assert.deepEqual(over[k], quarter[k], `300 to ${to}: ${k}`); }
  assert.ok(drawn(0, -1e9).tris <= turn.tris);
  // the far sea's bearings are reckoned too: from 3.6e9 + 135 is from 135
  const sea = drawn(0, 90, { from: 135, to: 225 }); for (const wet of [{ from: 3.6e9 + 135, to: 225 }, { from: 135, to: 225 - 3.6e9 }]) assert.deepEqual(drawn(0, 90, wet).color, sea.color, JSON.stringify(wet));
});

test('the panorama\'s foot: water by bearing in a world of today\'s size, also where the world\'s own sea is in a large one', () => {
  const pano = (w: WorldModel) => { let mesh!: THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>; build(w, 'panorama/1').obj.traverse((o) => { if ((o as THREE.Mesh).isMesh) mesh = o as typeof mesh; }); return mesh; };
  const pts = [[-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1600]], sea = { pts, level: -1.2 }, land = { ...(MARS_FAR_LAND as object), sea };
  for (const small of [world(1200, land), world(3000, { ...land, sea: null })]) {
    const m = pano(small); assert.equal(openSea(small), null); assert.equal(m.geometry.attributes.water, undefined); assert.ok(!('uSea' in m.material.uniforms)); assert.doesNotMatch(m.material.fragmentShader + m.material.vertexShader, /sea|vRay|undefined/i);
  }
  // where the drawing stops, 30 km out, the sea and its shore go on; the shore keeps its places
  const large = world(3000, land), open = [[-1000, 1600], [2000, 1700], [2000, 3_000_000], [-3_000_000, 3_000_000], [-3_000_000, 1600]]; assert.deepEqual(openSea(large), open);
  // its east border leaves the shore straight out to sea: no shore where the bearings say that there is water beside it; the west one runs along them and is one
  const wider = openSea(large, { from: 100, to: 262 })!; assert.equal(wider.length, 6); assert.deepEqual([...wider.slice(0, 2), ...wider.slice(3)], open); assert.ok(wider[2][0] > 2_900_000 && Math.abs(wider[2][1] - 520_944) < 1, `${wider[2]}`);
  assert.deepEqual(openSea(large, { from: 185, to: 262 }), open, 'no water by bearing there: a shore');
  const m = pano(large), water = m.geometry.attributes.water, far = m.geometry.attributes.far, n = m.material.uniforms.uSea.value.length; assert.ok(n >= 5 && m.material.fragmentShader.includes(`uniform vec2 uSea[${n}]`)); assert.equal(water.count, m.geometry.attributes.position.count);
  for (let i = 0; i < far.count; i++) assert.equal(water.getX(i) >= 0, far.getX(i) < 0, 'the foot has a water colour, a range none');
  // a shore of many corners: those that change it least go
  const fine = Array.from({ length: 200 }, (_, i) => [-1000 + i * 15, 1600 + (i === 100 ? 90 : i % 2)]), many = openSea(world(3000, { ...land, sea: { ...sea, pts: [...fine, ...pts.slice(2)] } }))!;
  assert.equal(many.length, 48); assert.ok(many.some(([x, z]) => x === 500 && z === 1690), 'the headland stays');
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
