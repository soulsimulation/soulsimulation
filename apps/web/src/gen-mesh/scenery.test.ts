// far-land/1 and panorama/1 mesh halves build without a browser (lane MARSLAND-FAR): the Mars data draws within budget,
// nothing of the far land lies on the walkable terrain, the ground ring meets the terrain's edge, the pole line stands
// outside, and the panorama carries every range.
//   node --test apps/web/src/gen-mesh/scenery.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { BEFORE_SKY, SKY_DEPTH, seeTo, skyDepth, viewPast } from '../atmosphere/sky-depth.ts';
import { TILE_M } from '@souls/ground';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { reliefOf } from './ranges.ts';
import { lightFar } from '../rendering/look/sky/dome.ts';
import { FAR_SKY, FAR_SKY_GLSL, levelBeyond, LONG_AIR, pathBeyond, putBeyond, roundPast, STACK, straightBeyond, strayBeyond, waverBeyond } from './beyond.ts';
import { openSea, withinBox } from './scenery.mesh.ts';
import { seaMurk, waterMaterial } from './water.ts';
import { patchWaterSurface } from '../WorldWaterDetail.ts';
import { MARS_FAR_LAND, MARS_PANORAMA } from '../../../../tools/god-skill/e2e/marsland-far-data.mjs';

function world(extent = 1200, farLand: unknown = MARS_FAR_LAND, panorama: unknown = MARS_PANORAMA) {
  const w = new WorldModel({ constants: { extent, ground: 'land' }, seed: 'far', state: { ground: { palette: 'desert' } } as never });
  for (const d of CORE_KIT as DefInput[]) w.defineDef(d, 'core', 0);
  const r = applyBatch(w, { ops: [{ op: 'place', def: 'core/far-land@1', p: [0, 0], params: farLand as never }, { op: 'place', def: 'core/panorama@1', p: [0, 0], params: panorama as never }] } as never, 'god', 1);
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
  // with what goes on past the view's end (#10677): ground, sea and, in one, strips, roads and the sea's bed (some 10,000)
  assert.ok(st.tris > 20000 && st.tris < 115_000, `tris ${st.tris}`);
  assert.ok(st.draws <= 13, `draws ${st.draws}`);
  assert.ok(st.poles > 20 && st.shrubs > 200, JSON.stringify(st));
  const [ex0, ez0, ex1, ez1] = w.ground().extent, R = [Math.floor(ex0 / TILE_M) * TILE_M, Math.floor(ez0 / TILE_M) * TILE_M, Math.ceil(ex1 / TILE_M) * TILE_M, Math.ceil(ez1 / TILE_M) * TILE_M];
  const inside = (x: number, z: number) => x > R[0] + 0.01 && x < R[2] - 0.01 && z > R[1] + 0.01 && z < R[3] - 0.01;
  let ringEdge = 0, ringMin = Infinity;
  obj.traverse((o) => {
    const m = o as THREE.Mesh; if (!m.isMesh || !m.geometry?.index) return;
    const p = m.geometry.attributes.position, idx = m.geometry.index;
    if (o.name === 'far land: ground') { for (let i = 0; i < p.count; i++) { const x = p.getX(i), z = p.getZ(i); ringMin = Math.min(ringMin, Math.max(Math.abs(x), Math.abs(z))); if (Math.abs(Math.max(Math.abs(x), Math.abs(z)) - R[2]) < 0.01) ringEdge++; } return; }
    if (!/strip|roads|ways/.test(o.name)) return;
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

test('#10837: a range spans one turn at most, whatever its bearings say; one that is no number draws nothing', () => {
  const w = world(), entity = [...w.entities.values()].find((e) => (w.resolvedDef(e.def)?.make as { gen?: string } | undefined)?.gen === 'panorama/1')!, water = (entity.params as { water?: unknown }).water;
  const drawn = (from: unknown, to: unknown, wet: unknown = water) => {
    entity.params = { ...entity.params, water: wet, ranges: [{ from, to, d: 15000, h: 500, foothills: 0 }] } as never;
    const mesh = build(w, 'panorama/1').obj.children[0] as THREE.Mesh, at = (n: string) => mesh.geometry.attributes[n].array as Float32Array;
    assert.ok(!at('position').some((v) => !Number.isFinite(v)), `${from} to ${to}`);
    return { ...(mesh.userData.panorama as { tris: number; ranges: number }), position: at('position'), color: at('color'), far: at('far') };
  };
  const none = drawn(NaN, 90), turn = drawn(0, 360), quarter = drawn(300, 390); assert.equal(none.ranges, 0); assert.equal(turn.ranges, 1);
  assert.equal(turn.tris - none.tris, 1200 * 20, 'a turn is 1,200 columns'); assert.equal(quarter.tris - none.tris, 300 * 20);
  // the small ones first: a page that still counts them all fails here, and does not stand still at 1e9
  for (const [from, to] of [[0, 1e4], [0, 1e9], [0, Number.MAX_VALUE], [1e9, 2e9], [-1e9, 1e9]]) assert.equal(drawn(from, to).tris, turn.tris, `${from} to ${to}`);
  for (const [from, to] of [[0, Infinity], [0, -Infinity], [0, NaN], [Infinity, 90], [-Infinity, Infinity], [1e300, 90]]) assert.equal(drawn(from, to).tris, none.tris, `${from} to ${to}`);
  // `to` before `from`: over north, the same mountains as with 360 added, however many turns it lies back
  for (const to of [30, -330, 30 - 3.6e9]) { const over = drawn(300, to); for (const k of ['position', 'color', 'far'] as const) assert.deepEqual(over[k], quarter[k], `300 to ${to}: ${k}`); }
  assert.ok(drawn(0, -1e9).tris <= turn.tris);
  // the far sea's bearings are reckoned too: from 3.6e9 + 135 is from 135
  const sea = drawn(0, 90, { from: 135, to: 225 }); for (const wet of [{ from: 3.6e9 + 135, to: 225 }, { from: 135, to: 225 - 3.6e9 }]) assert.deepEqual(drawn(0, 90, wet).color, sea.color, JSON.stringify(wet));
});

test('#10837: the shore of a far sea is reckoned from its bearings too, however many turns they lie back', () => {
  const land = { ...(MARS_FAR_LAND as object), sea: { pts: [[-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1600]], level: -1.2 } };
  const shore = (water: unknown) => {
    const w = world(1200, land, { ...(MARS_PANORAMA as object), water }), t = process.cpuUsage(), { obj } = build(w, 'far-land/1'), { user } = process.cpuUsage(t);
    return { at: (obj.getObjectByName('far land: sea beyond') as THREE.Mesh).geometry.attributes.position.array, s: user / 1e6 };
  };
  const sea = shore({ from: 100, to: 262 }); assert.notDeepEqual(shore({ from: 185, to: 262 }).at, sea.at, 'the bearings say where the shore is');
  // about as far back as an edit may say (1e12): a page that counts the turns takes seconds for it
  const back = shore({ from: 100, to: 262 - 360 * 2.7e9 }); assert.deepEqual(back.at, sea.at); assert.ok(back.s < sea.s + 1, `${back.s} s, not ${sea.s}`);
});

test('panorama/1: every range drawn, layered far to near, within budget; sea bearings carry water', () => {
  const w = world(), { obj } = build(w, 'panorama/1');
  const mesh = obj.children[0] as THREE.Mesh, st = mesh.userData.panorama as { tris: number; ranges: number };
  const given = (MARS_PANORAMA.ranges as { foothills?: number }[]).length, withFoot = (MARS_PANORAMA.ranges as { foothills?: number }[]).filter((r) => (r.foothills ?? 0.5) > 0).length;
  assert.equal(st.ranges, given + withFoot);
  assert.ok(st.tris < 45000, `tris ${st.tris}`);   // #10774: ranges have valleys; on a phone nothing more (scenery-phone.test.ts)
  assert.equal(mesh.frustumCulled, false); assert.ok(mesh.renderOrder < 1e6, 'drawn before the sky dome');
  assert.equal((mesh.material as THREE.ShaderMaterial).uniforms.uSkyDepth, SKY_DEPTH, 'it stands before the sky, wherever that is (#10191)');
  const far = mesh.geometry.attributes.far as THREE.BufferAttribute;
  let layers = 0, waterVerts = 0; for (let i = 0; i < far.count; i++) { layers = Math.max(layers, far.getZ(i)); if (far.getZ(i) < -1.4) waterVerts++; }
  assert.equal(layers, st.ranges, 'one depth layer per range'); assert.ok(waterVerts > 1000, `water skirt vertices ${waterVerts}`);
  // no NaN vertices where facet jitter steps past a range's profile (they were dropped facets and a NaN bounding-box warning)
  for (const name of ['position', 'color'] as const) { const arr = mesh.geometry.attributes[name].array as Float32Array; assert.ok(!arr.some(Number.isNaN), `${name} has NaN`); }
});

test('a stream bed that goes on ends in the ground it lies on, no pale ribbon round it where that is still dark from the strip (#10677)', () => {
  const plain = { ...(MARS_FAR_LAND as object), strips: [{ pts: [[-2600, 700], [0, 700], [2600, 700]], w: 120, m: 'scrub', bed: true }], roads: [], areas: [], sea: null }, { obj } = build(world(1200, plain), 'far-land/1');
  const part = (name: string) => (obj.getObjectByName(name) as THREE.Mesh).geometry, land = part('far land: ground beyond'), ways = part('far land: ways beyond'), bright = (g: THREE.BufferGeometry, i: number) => { const c = g.attributes.color; return 0.2126 * c.getX(i) + 0.7152 * c.getY(i) + 0.0722 * c.getZ(i); };
  const p = land.attributes.position, idx = land.index!, V = (i: number) => new THREE.Vector3(p.getX(i), 0, p.getZ(i)), under = (x: number, z: number) => {
    const at = new THREE.Vector3(x, 0, z), w = new THREE.Vector3(); for (let k = 0; k < idx.count; k += 3) { const [a, b, c] = [0, 1, 2].map((j) => idx.getX(k + j)); if (Math.hypot(p.getX(a) - x, p.getZ(a) - z) < 900 && THREE.Triangle.getBarycoord(at, V(a), V(b), V(c), w) && Math.min(w.x, w.y, w.z) > -1e-6) return bright(land, a) * w.x + bright(land, b) * w.y + bright(land, c) * w.z; }
    return NaN;
  };
  let most = -1, n = 0; const q = ways.attributes.position;
  for (let i = 0; i < q.count; i++) { const x = q.getX(i), z = q.getZ(i); if (Math.abs(x) < 2610 || Math.hypot(x, z) > 2800) continue; const d = bright(ways, i) - under(x, z); assert.ok(!Number.isNaN(d)); n++; most = Math.max(most, d); }
  assert.ok(n > 4, `${n} points`); assert.ok(most < 0.012, `${most} brighter than the ground there`);
});
test('the sea of a world, past the end of its drawing too, whatever the world\'s size (#10191, #10677)', () => {
  const pts = [[-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1600]], land = { ...(MARS_FAR_LAND as object), sea: { pts, level: -1.2 } };
  assert.equal(openSea(world(3000, { ...land, sea: null })), null);
  for (const extent of [1200, 3000]) {
    // where the drawing stops, 30 km out, the sea and its shore go on; the shore keeps its places
    const w = world(extent, land), open = [[-1000, 1600], [2000, 1700], [2000, 3_000_000], [-3_000_000, 3_000_000], [-3_000_000, 1600]]; assert.deepEqual(openSea(w), open);
    // its east border leaves the shore straight out to sea: no shore where the bearings say that there is water beside it; the west one runs along them and is one
    const wider = openSea(w, { from: 100, to: 262 })!; assert.equal(wider.length, 6); assert.deepEqual([...wider.slice(0, 2), ...wider.slice(3)], open); assert.ok(wider[2][0] > 2_900_000 && Math.abs(wider[2][1] - 520_944) < 1, `${wider[2]}`);
    assert.deepEqual(openSea(w, { from: 185, to: 262 }), open, 'no water by bearing there: a shore');
  }
});

test('far-land/1: land, strips, roads and sea go on past the horizon, drawn after everything near and before the mountains (#10677)', () => {
  for (const extent of [1200, 4000]) {
    const { obj } = build(world(extent), 'far-land/1'), side = Math.ceil(extent / 2 / TILE_M) * TILE_M, R = extent > 1200 ? Math.hypot(side, side) + 300 : 2300;
    const mesh = (name: string) => obj.getObjectByName(name) as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>, spread = (m: THREE.Mesh) => { const p = m.geometry.attributes.position, i = m.geometry.index; let most = 0; for (let k = 0; k < (i?.count ?? p.count); k++) { const v = i ? i.getX(k) : k; most = Math.max(most, Math.hypot(p.getX(v), p.getZ(v))); } return most; };
    assert.equal(obj.children.find((o) => (o as THREE.Mesh).isMesh)?.name, 'far land: ground', 'the look finds the ring first');
    const past = obj.getObjectByName('far land: beyond')!.children as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>[];
    assert.deepEqual([...past].sort((a, b) => a.renderOrder - b.renderOrder).map((m) => m.name), ['far land: ground beyond', 'far land: ways beyond', 'far land: sea beyond']);
    for (const m of past) {
      assert.ok(m.renderOrder > 1e5 && m.renderOrder < 1e6 - 1); assert.equal(m.material.transparent, false, 'among the solid ones, under the mountains'); assert.equal(m.frustumCulled, false); assert.ok(m.userData.cameraTransparent);
      assert.equal(m.material.depthWrite, m.name === 'far land: ground beyond');
      const s = { ...THREE.ShaderLib.standard, uniforms: { ...THREE.ShaderLib.standard.uniforms } as Record<string, unknown> }; m.material.onBeforeCompile(s as never, null as never);
      for (const text of ['uSkyDepth', 'slope * farAway', 'vFogDepth = min(vFogDepth, viewReach)', 'attribute vec']) assert.ok(s.vertexShader.includes(text), `${m.name}: ${text}`); for (const text of ['uFarHaze * uFarLight', 'farGone(vPastView)']) assert.ok(s.fragmentShader.includes(text), text); assert.equal(s.uniforms.uFarSky, FAR_SKY.uFarSky); assert.equal(s.uniforms.uSkyDepth, SKY_DEPTH);
      assert.ok(!m.geometry.attributes.position.array.some(Number.isNaN) && m.geometry.attributes.normal);
    }
    assert.ok(spread(past.find((m) => /ground/.test(m.name))!) > 290_000); assert.ok(spread(past.find((m) => /sea/.test(m.name))!) > 290_000); const over = past.find((m) => /ways/.test(m.name))!.geometry.attributes, blue = (c: typeof over.color, i: number) => c.getZ(i) - c.getX(i) > 0.05; let ways = 0; for (let i = 0; i < over.color.count; i++) if (!blue(over.color, i)) ways = Math.max(ways, Math.hypot(over.position.getX(i), over.position.getZ(i)));   // the blue in it is the sea's bed
    assert.ok(ways > R + 3000 && ways < R + 8000, `a road pales into the land and ends: ${ways}`);
    // nearby each ends with the ring, so nothing hangs over what is not land; past it the same ground begins in the same colours
    for (const name of ['far land: strip 1', 'far land: roads']) assert.ok(spread(mesh(name)) < R + 60, `${name} ${spread(mesh(name))}`);
    const at = (m: THREE.Mesh) => { const p = m.geometry.attributes.position, c = m.geometry.attributes.color, out = new Map<string, string>(); for (let i = 0; i < p.count; i++) if (Math.abs(Math.hypot(p.getX(i), p.getZ(i)) - R) < 0.01) out.set(`${p.getX(i)} ${p.getY(i)} ${p.getZ(i)}`, `${c.getX(i)} ${c.getY(i)} ${c.getZ(i)}`); return out; };
    const near = at(mesh('far land: ground')); const there = at(mesh('far land: ground beyond')); assert.ok(near.size >= 300 && there.size >= 150); let same = 0; for (const [place, colour] of there) { const was = near.get(place)!, [r, , b] = was.split(' ').map(Number); if (b - r > 0.05) continue; same++; assert.equal(was, colour); } assert.ok(same > 100, `${same} on land`);   // under the sea it is land from there on
  }
});

test('a path that leaves the drawn land runs straight on; what was given out there and turns back is left out (#10677)', () => {
  const { path, ends } = pathBeyond([[-3100, 770], [-3400, 490], [-3100, 595], [-2000, 560], [0, 0], [500, 10]], 0, 0, 2400);
  assert.deepEqual(path, [[-3400, 490], [-3100, 595], [-2000, 560], [0, 0], [500, 10]]); assert.equal(ends.length, 1, 'an end inside stays an end');
  const [run] = ends, last = run.at(-1)!; assert.deepEqual(run[0], [-3400, 490]); assert.ok(last[0] < -25_000 && last[1] < 490, `${last}`);
  assert.deepEqual(pathBeyond([[3000, 0], [3000, 900]], 0, 0, 2400), { path: [[3000, 0], [3000, 900]], ends: [] });
  assert.equal(pathBeyond([[-3000, 0], [0, 0], [3000, 0]], 0, 0, 2400).ends.length, 2);
});
test('a level surface is cut along rings and spokes and keeps its outline and its size (#10677)', () => {
  const bent: [number, number][] = [[1000, 0], [9000, 0], [9000, 7000], [5000, 2000], [1000, 7000]], g = levelBeyond(bent, 0, 0, 500, -1), p = g.attributes.position;
  let area = 0; for (let i = 0; i < p.count; i += 3) area += Math.abs((p.getX(i + 1) - p.getX(i)) * (p.getZ(i + 2) - p.getZ(i)) - (p.getZ(i + 1) - p.getZ(i)) * (p.getX(i + 2) - p.getX(i))) / 2;
  const want = Math.abs(bent.reduce((s, [x, z], i) => { const [u, v] = bent[(i + 1) % bent.length]; return s + x * v - u * z; }, 0)) / 2; assert.ok(Math.abs(area / want - 1) < 1e-4, `${area} of ${want}`);
  for (let i = 0; i < p.count; i++) assert.equal(p.getY(i), -1);
});
test('panorama/1: a range thins out over the plain before its foot, and the page reads its place from its rock (#10677)', () => {
  const g = (build(world(), 'panorama/1').obj.children[0] as THREE.Mesh).geometry, far = g.attributes.far, p = g.attributes.position; assert.equal(far.itemSize, 4);
  const first = new Map<number, number>(); let clear = 0, thin = 0;
  for (let i = 0; i < far.count; i++) { const l = far.getZ(i); if (l <= 0) { assert.equal(far.getW(i), 1); continue; } if (!first.has(l)) first.set(l, far.getX(i)); if (p.getY(i) > 0) { assert.equal(far.getX(i), first.get(l)); assert.equal(far.getW(i), 3, 'rock says that it is rock'); } else { assert.ok(far.getX(i) <= first.get(l)! && far.getX(i) >= first.get(l)! * 0.69); thin++; if (far.getW(i) === 0) clear++; } }
  assert.ok(clear > 500 && thin > clear, `${clear} ${thin}`);
});

test('what a world states of its air counts, for its mountains and for the end of its land; the page\'s own sky only where it states nothing (#10677)', () => {
  const real = [{ name: 'red canyon', panorama: { visibility: 45_000, haze: '#c49a72', ranges: [[42_600, 8088], [43_800, 8293], [63_400, 10_255], [113_600, 9225]] } }, { name: 'desert basin and beach town', panorama: { visibility: 90_000, haze: '#9fbdd8', ranges: [[11_000, 800], [22_000, 1150], [40_000, 1900], [60_000, 700], [90_000, 1500]] } }];
  for (const { name, panorama: { ranges, ...air } } of real) {
    const obj = build(world(1000, MARS_FAR_LAND, { ...air, ranges: ranges.map(([d, h], i) => ({ from: i * 40, to: i * 40 + 30, d, h })) }), 'panorama/1').obj, m = (obj.children[0] as THREE.Mesh).material as THREE.ShaderMaterial;
    assert.match(m.vertexShader, /vGoes = far\.z > 0\.0 \? 0\.0 : D;/, `${name}: nothing of a mountain goes over into the sky`); assert.match(m.fragmentShader, /farEnd\(vFarTo, uHaze \* uLight, uVis, vGoes\)[^;]*farGone\(vGoes\)/);
    assert.equal(m.uniforms.uVis.value, air.visibility); assert.equal(LONG_AIR.uFarVis.value, air.visibility, `${name}: the land has the same sight`); assert.equal(`#${LONG_AIR.uFarHaze.value.getHexString()}`, air.haze);
    obj.dispatchEvent({ type: 'removed' } as never); assert.equal(LONG_AIR.uFarVis.value, 0, 'a green world without a panorama states nothing: farEnd is the sky itself');
  }
  assert.match(FAR_SKY_GLSL, /vec3 farEnd\([^{]*\{ return mix\(farSky\(d\), haze, seen > 0\.0 \? 1\.0 - exp\(-max\(metres, 0\.0\) \/ seen\) : 0\.0\); \}/);
});

test('far-land/1: the sea nearby is let go where the ring under it ends, in a world of any size (#10314, #10677)', () => {
  const land = { ...(MARS_FAR_LAND as object), sea: { pts: [[-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1600]], level: -1.2 } };
  const sea = (extent: number) => {
    let mat!: THREE.Material; build(world(extent, land), 'far-land/1').obj.traverse((o) => { if (o.name === 'far land: sea') mat = (o as THREE.Mesh).material as THREE.Material; });
    const s = { vertexShader: '', fragmentShader: '', uniforms: {} as Record<string, { value: unknown }> }; mat.onBeforeCompile(s as never, null as never); return { key: mat.customProgramCacheKey(), bed: s.uniforms.uBed?.value as THREE.Vector3 | undefined };
  };
  const small = sea(1200), large = sea(3000), side = Math.ceil(1500 / TILE_M) * TILE_M;
  assert.equal(small.key, 'l3-water-still-let-go'); assert.equal(small.bed!.z, 2300);
  assert.equal(large.key, 'l3-water-still-let-go'); assert.ok(Math.abs(large.bed!.z - (Math.hypot(side, side) + 300)) < 0.01, `the bed ends where the ring does, ${large.bed!.z}`);
});

test('the far land goes over into the sky as it is drawn just now, and a world without a panorama has its own air (#10677)', () => {
  const sky = { uHorizon: { value: new THREE.Color(0.2, 0.4, 0.8) }, uSunColor: { value: new THREE.Color() }, uDusk: { value: new THREE.Vector4(1, 0.5, 0, 0.3) }, uSun: { value: new THREE.Vector4(1, 0, 0, 0.5) } }, scene = new THREE.Scene(), mesh = putBeyond(new THREE.Mesh(), 0, 'x');
  const draw = () => mesh.onBeforeRender(null as never, scene, null as never, null as never, null as never, null as never);
  draw(); assert.equal(FAR_SKY.uFarReach.value, 0, 'no sky: the land stays as it is');
  const panorama = build(world(), 'panorama/1').obj; scene.userData.skyNow = () => sky; draw(); const far = FAR_SKY.uFarReach.value; assert.ok(far > 0); assert.deepEqual(FAR_SKY.uFarSky.value.toArray(), [0.2, 0.4, 0.8]); assert.equal(FAR_SKY.uFarDusk.value.w, 0.3);
  const next = build(world(), 'panorama/1').obj; panorama.dispatchEvent({ type: 'removed' } as never); assert.ok(LONG_AIR.uFarVis.value > 0, 'the new one stands before the old one goes'); next.dispatchEvent({ type: 'removed' } as never); assert.equal(LONG_AIR.uFarVis.value, 0);
  assert.ok(FAR_SKY_GLSL.includes('vec3 farSky(') && FAR_SKY_GLSL.includes('float farGone('));
});
test('a shore goes on in bays past what is given, and what is given keeps its place (#10677)', () => {
  const sea: [number, number][] = [[-1000, 1600], [2000, 1700], [3_000_000, 2000], [3_000_000, 3_000_000], [-3_000_000, 3_000_000], [-3_000_000, 1600]], out = waverBeyond(sea, 0, 0, 2600, 3)!;
  assert.equal(waverBeyond(null, 0, 0, 1, 0), null); for (const p of sea) assert.ok(out.includes(p));
  const added = out.filter((p) => !sea.includes(p)); assert.ok(added.length > 80 && added.length < 200, `${added.length}`);
  for (const [x, z] of added) { assert.ok(Math.hypot(x, z) > 2600 * 0.98, `${x} ${z}`); assert.ok(Math.abs(z - 1600) < 5500); }
  const east = added.filter((p) => p[0] > 0).map((p) => p[0]); assert.deepEqual(east, [...east].sort((a, b) => a - b), 'in the order of the outline');
});

test('the far sea is worked on once, also where the world has water of its own at the sea\'s level: a name said twice in its shader and it is not drawn (#10677)', () => {
  const { sea } = MARS_FAR_LAND as unknown as { sea: { c: string; murk?: number } }; patchWaterSurface(waterMaterial({ color: sea.c, opacity: seaMurk(sea) }));   // WorldEntityLayer.rebuildWater draws that water with it
  const w = world(), seas = () => { const found: THREE.MeshStandardMaterial[] = []; build(w, 'far-land/1').obj.traverse((o) => { if (/far land: sea/.test(o.name)) found.push((o as THREE.Mesh).material as THREE.MeshStandardMaterial); }); assert.ok(found.length >= 2); return found; };
  for (let again = 0; again < 3; again++) for (const m of seas()) {
    patchWaterSurface(m);   // as the page does with every water it finds
    const sh = { uniforms: {}, vertexShader: THREE.ShaderLib.physical.vertexShader, fragmentShader: THREE.ShaderLib.physical.fragmentShader } as THREE.WebGLProgramParametersWithUniforms; m.onBeforeCompile(sh, null as never);
    for (const text of [sh.vertexShader, sh.fragmentShader]) for (const name of ['varying vec3 vWaterSurfW', 'varying float vPastView', 'uniform vec4 uEdenWaterSky']) assert.ok(text.split(name).length <= 2, `${name}, built ${again + 1} times`);
  }
});

test('of a sea only what lies near is cut out, and its bays stay as they are (#10677)', () => {
  const sea: [number, number][] = [[-1000, 1600], [2000, 1700], [3_000_000, 2000], [3_000_000, 3_000_000], [-3_000_000, 3_000_000], [-3_000_000, 1600]], out = withinBox(sea, 100, 0, 5000);
  for (const p of sea.slice(0, 2)) assert.ok(out.some((q) => q[0] === p[0] && q[1] === p[1]));
  assert.deepEqual([Math.min(...out.map((p) => p[0])), Math.max(...out.map((p) => p[0])), Math.max(...out.map((p) => p[1]))].map(Math.round), [-4900, 5100, 5000]);
  assert.deepEqual(withinBox(sea, 0, -9000, 5000), []);
});

test('past the world\'s edge a shore has no corners, and inside it keeps its place (#10677)', () => {
  const sea: [number, number][] = [[-2889, 1420], [-2469, 1550], [-2039, 1710], [-1849, 1798], [-300, 1750], [900, 1700], [3600, 2150], [3600, 30_000], [-30_000, 30_000], [-30_000, 1420]], rect = [-1950, -1500, 1000, 1900] as const, out = roundPast(sea, rect);
  for (const p of [sea[3], sea[4], sea[5], sea[7], sea[8], sea[9]]) assert.ok(out.some((q) => q[0] === p[0] && q[1] === p[1]), `${p} keeps its place`);
  const n = out.length, outside = out.map((_, i) => i).filter((i) => out[i][0] < -2000 && out[i][0] > -3700 && out[i][1] < 3000); assert.ok(outside.length > 30, `${outside.length}`);
  for (const i of outside) {
    const a = out[(i + n - 1) % n], b = out[i], c = out[(i + 1) % n], turn = Math.abs(Math.atan2((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]), (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1])));
    assert.ok(turn < 0.06, `${b}: ${turn.toFixed(3)}`);
  }
});
test('a road given in straight pieces bends past the world\'s edge, and its ends stay (#10677)', () => {
  const road: [number, number][] = [[-3419, 490], [-3119, 595], [-2859, 645], [-2669, 660], [-1700, 395], [-700, -365]], out = roundPast(road, [-1950, -1500, 1000, 1900], false);
  assert.deepEqual([out[0], out.at(-1), out.at(-2)], [road[0], road[5], road[4]]); assert.ok(out.length > 40 && out.length < 70, `${out.length}`);
  for (let i = 1; out[i + 1][0] < -2100; i++) { const [a, b, c] = out.slice(i - 1, i + 2), turn = Math.abs(Math.atan2((b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]), (b[0] - a[0]) * (c[0] - b[0]) + (b[1] - a[1]) * (c[1] - b[1]))); assert.ok(turn < 0.06, `${b}: ${turn.toFixed(3)}`); }
});
test('the wet strip that a world states goes on past its edge, in its colour; a world that states none has no such thing (#10677)', () => {
  const land = (wet?: object) => ({ ...(MARS_FAR_LAND as object), sea: { pts: [[-3000, 1400], [-1000, 1600], [2000, 1700], [2000, 30_000], [-30_000, 30_000], [-30_000, 1400]], level: -0.3, beach: 16, ...(wet && { wet }) } });
  const strip = (wet?: object) => { const found: THREE.Mesh[] = []; build(world(1200, land(wet)), 'far-land/1').obj.traverse((o) => { if (o.name === 'far land: wet strip') found.push(o as THREE.Mesh); }); return found; };
  assert.equal(strip().length, 0); const [mesh, ...again] = strip({ c: '#7d776b', up: 4, under: 8 }); assert.ok(mesh); assert.equal(again.length, 0, 'laid once');
  const p = mesh.geometry.attributes.position, c = mesh.geometry.attributes.color; let own = 0; const wet = new THREE.Color('#7d776b');
  for (let i = 0; i < p.count; i++) if (Math.abs(c.getX(i) - wet.r) < 0.01) own++;
  assert.ok(own > p.count * 0.4, `${own} of ${p.count}`);
});

test('no far ground is painted in the blue of a sea; that lies over it with the outline of the sea (#10677)', () => {
  const parts = new Map<string, THREE.BufferAttribute[]>(); build(world(), 'far-land/1').obj.traverse((o) => { const g = (o as THREE.Mesh).geometry; if (g) parts.set(o.name, [g.attributes.position, g.attributes.color] as THREE.BufferAttribute[]); });
  const blue = (c: THREE.BufferAttribute, i: number) => c.getZ(i) - c.getX(i) > 0.05, [at, ground] = parts.get('far land: ground beyond')!, [, over] = parts.get('far land: ways beyond')!, sea = parts.get('far land: sea beyond')![0]; let far = 0, bed = 0;
  for (let i = 0; i < at.count; i++) if (Math.hypot(at.getX(i), at.getZ(i)) > 3000) { far++; assert.ok(!blue(ground, i), `${at.getX(i)}, ${at.getZ(i)}`); }
  for (let i = 0; i < over.count; i++) if (blue(over, i)) bed++;
  assert.ok(far > 1000 && sea.count > 1000 && bed >= sea.count, `${far} points of the ground, ${bed} of the bed, ${sea.count} of the sea`);
});

test('past what is given a way goes straight on, and only a stream bed in bends (#10677)', () => {
  const run: [number, number][] = [[0, 0], [250, 0], [40_000, 0]], side = (p: [number, number][]) => Math.max(...p.map(([, z]) => Math.abs(z)));
  assert.equal(side(straightBeyond(run)), 0); assert.ok(straightBeyond(run).at(-1)![0] > 2400); assert.ok(side(strayBeyond(run, 7)) > 100);
  // in a world: what lies past the ring keeps the strip's line, or leaves it
  const off = (m: string, bed?: boolean) => {
    const plain = { ...(MARS_FAR_LAND as object), strips: [], roads: [], sea: null }, ways = (land: object) => { const found: THREE.Mesh[] = []; build(world(1200, land), 'far-land/1').obj.traverse((o) => { if (/strips and roads|ways/.test(o.name)) found.push(o as THREE.Mesh); }); return found[0]; };
    const p = ways({ ...plain, strips: [{ pts: [[-2600, 700], [0, 700], [2600, 700]], w: 40, m, ...(bed === undefined ? {} : { bed }) }] }).geometry.attributes.position; let far = 0, n = 0; for (let i = 0; i < p.count; i++) if (Math.hypot(p.getX(i), p.getZ(i)) > 3000) { n++; far = Math.max(far, Math.abs(p.getZ(i) - 700)); }
    assert.ok(n > 0, 'nothing goes on past the ring'); return far;
  };
  assert.ok(off('scrub') <= 21, `${off('scrub')}`); assert.ok(off('wash') > 60, `${off('wash')}`);
  assert.ok(off('mud', true) > 60); assert.ok(off('mud') <= 21); assert.ok(off('wash', false) <= 21);   // a strip's own word goes before its finish
});

test('sky, foot of the mountains, land, ways and ranges stand apart in steps of the depth buffer, rounding included (#10677)', () => {
  const step = 2 / 2 ** 24, f = Math.fround;
  // the usual view, a long one and that of 4 km of land; the near plane on the ground and as far out as a camera high up moves it
  for (const end of [2400, 6000, Math.ceil(viewPast(4000 * Math.SQRT2 + 300))]) for (const near of [0.1, 1.5, 10]) {
    const camera = new THREE.PerspectiveCamera(45, 1, near, 2400); seeTo(camera, end);
    try {
      // as the shader counts it (FAR_DEPTH), in 32 bits
      const e = camera.projectionMatrix.elements, m22 = f(e[10]), m32 = f(e[14]), m = f(f(m32 / f(m22 + 1)) * f(0.88)), sky = f(SKY_DEPTH.value), before = SKY_DEPTH.value > 0.999995 ? f(sky - f(BEFORE_SKY)) : f(f(f(m22 * -m) + m32) / m);
      const at = (o: number) => (sky - f(before + f(o))) / step, [foot, ground, over, ranges] = [at(STACK.foot), at(STACK.ground), at(STACK.over), at(STACK.ranges)];
      // a card is off by up to about 6 across a triangle: with 2.5 the panorama's plain showed through the land in scraps
      assert.ok(foot >= 10, `the foot ${foot} steps before the sky`); assert.ok(ground - foot >= 8, `the land ${ground - foot} before the foot`); assert.ok(over - ground >= 4.5, `ways and sea ${over - ground} before the land`); assert.ok(ranges - ground >= 4.5, `the ranges ${ranges - ground} before the land`);
    } finally { SKY_DEPTH.value = skyDepth(2400); }
  }
});

test('a range is a relief that the light of the hour falls on; a smooth wall keeps the light it is painted with (#10774)', () => {
  const line = Float32Array.from({ length: 134 }, (_, i) => 700 + 120 * Math.sin(i * 0.31) + 60 * Math.sin(i * 1.7)), m = reliefOf({ from: 0, to: 40, d: 20_000, h: 1000, rough: 0.3, seed: 3 }, line);
  let left = 0, right = 0; for (let c = 0; c < m.columns; c++) { assert.equal(m.up[(c + 1) * m.rows - 1], line[c], 'the crest is the one it was given'); for (let j = 1; j < m.rows; j++) assert.ok(m.up[c * m.rows + j] >= m.up[c * m.rows + j - 1], 'it rises from the foot to the crest'); }
  for (const a of m.along) if (a > 0.15) left++; else if (a < -0.15) right++;
  assert.ok(left > m.along.length * 0.15 && right > m.along.length * 0.15, `slopes to both sides, ${left} ${right}`);
  assert.equal(reliefOf({ from: 0, to: 40, d: 20_000, h: 1e12, rough: 0.3, seed: 3 }, line).columns, 134, 'an absurd height does not hold up the page');
  for (const [rough, foothills, relief] of [[0.3, 0, true], [0.3, 0.5, true], [0.06, 0, false], [0.06, 0.5, false]] as const) {
    const mesh = build(world(1000, MARS_FAR_LAND, { ranges: [{ from: 0, to: 40, d: 20_000, h: 1000, rough, foothills }] }), 'panorama/1').obj.children[0] as THREE.Mesh, g = mesh.geometry, look = { uniforms: {}, vertexShader: '', fragmentShader: (mesh.material as THREE.ShaderMaterial).fragmentShader };
    assert.ok(lightFar(look as never)); assert.match(look.fragmentShader, /float dims = uAirFar;/, 'the look dims it with all far land'); const { far, stands, position } = g.attributes;
    for (let i = 0; i < far.count; i++) { const l = Math.hypot(stands.getX(i), stands.getY(i), stands.getZ(i)); assert.ok(far.getZ(i) > 0 && relief ? Math.abs(l - 1) < 1e-4 : l === 0, `${rough} at ${position.getY(i)}: ${l}`); }
  }
});

test('a range has the same light from the sky whether the lamp gives all of it or a sky map takes a share over, and the sun leaves it from the foot up (#10774)', async () => {
  (globalThis as unknown as { location?: URL }).location ??= new URL('http://offline.invalid/w/fixture');
  const { Daylight } = await import('../daylight.ts');
  const scene = new THREE.Scene(), light = new Daylight(scene); light.update('2026-06-21T17:00:00.000');
  const mesh = build(world(1000, MARS_FAR_LAND, { ranges: [{ from: 0, to: 40, d: 20_000, h: 1000, rough: 0.3, foothills: 0 }] }), 'panorama/1').obj.children[0] as THREE.Mesh, { uSkyLit, uGroundLit, uShade, uSunFar } = (mesh.material as THREE.ShaderMaterial).uniforms;
  const drawn = () => { scene.updateMatrixWorld(true); mesh.onBeforeRender(null as never, scene, null as never, null as never, null as never, null as never); return [uSkyLit.value.clone(), uGroundLit.value.clone()] as THREE.Color[]; };
  const [sky, ground] = drawn(), lamp = light.hemi.intensity; light.setSkyShare(0.35); const [shared, level] = drawn();
  assert.ok(sky.b > 0.05, `there is a sky: ${sky.b}`); assert.ok(Math.abs(light.hemi.intensity / lamp - 0.35) < 1e-9, 'the lamp gives its share only');
  for (const k of ['r', 'g', 'b'] as const) { assert.ok(Math.abs(shared[k] / sky[k] - 1) < 1e-6, `${k}: ${shared[k]} for ${sky[k]}`); assert.ok(level[k] < ground[k], 'level land counts the lamps alone, as before'); }
  // the lamp stays a little above the horizon after sunset; the earth's shadow says what of a range it still reaches
  const lit = (metres: number) => THREE.MathUtils.smoothstep(metres, uShade.value - 150, uShade.value + 450); let day = 0, glow = 0, gone = 0, night = 0;   // of the lamp's light, whatever that is just then
  for (let minute = 0; minute < 24 * 60; minute++) {
    light.update(`2026-06-21T${String(Math.floor(minute / 60)).padStart(2, '0')}:${String(minute % 60).padStart(2, '0')}:00.000`); drawn(); const up = light.elevation!;
    if (up > 1) { day++; assert.equal(lit(0), 1, `${up} degrees up: down to the foot`); } else if (up < -0.6 && up > -0.8) { glow++; assert.ok(lit(100) === 0 && lit(1500) > 0.9, `${up} degrees: the upper slopes alone`); } else if (up < -2) { if (uSunFar.value.r > 0) gone++; else night++; assert.equal(lit(2500) * uSunFar.value.r, 0, `${up} degrees: no more`); }
  }
  assert.ok(day > 300 && glow > 0 && gone > 0 && night > 0, `${day} by day, ${glow} at sunset, ${gone} with the lamp still on, ${night} without`);
});

test('the far land begins in the colour of the paint that reaches the world\'s edge, and in the ground\'s own where none does (#10677)', () => {
  const far = { ground: '#93612f', mottle: 0, areas: [], strips: [], roads: [], sea: null }, plain = world(1200, far), painted = world(1200, far);
  const lay = (area: number[][], params: Record<string, unknown>) => { const r = applyBatch(painted, { ops: [{ op: 'place', def: 'core/ground-paint@1', shape: { area }, params: { material: 'sand', edge: 0, stripes: false, ...params } }] } as never, 'god', 2); assert.equal(r.result.accepted, true, JSON.stringify(r.result)); };
  lay([[-603, -603], [0, -603], [0, 603], [-603, 603]], { color: '#a67847' });          // the west half, up to the edge and past it
  lay([[100, -590], [590, -590], [590, 590], [100, 590]], { color: '#203040' });         // ends 10 m before the edge: no matter out there
  const ring = (w: WorldModel) => { const g = (build(w, 'far-land/1').obj.getObjectByName('far land: ground') as THREE.Mesh).geometry, p = g.attributes.position, c = g.attributes.color, out: [number, number, number[]][] = []; for (let i = 0; i < p.count; i++) if (Math.abs(Math.max(Math.abs(p.getX(i)), Math.abs(p.getZ(i))) - 640) < 0.01) out.push([p.getX(i), p.getZ(i), [c.getX(i), c.getY(i), c.getZ(i)]]); return out; };
  const was = ring(plain), now = ring(painted), paint = new THREE.Color('#a67847').toArray(); assert.ok(now.length >= 300, `${now.length}`); let west = 0;
  const level = (v: number) => new THREE.Color(v, v, v).convertLinearToSRGB().r * 255, apart = (a: number[], b: number[]) => Math.max(...a.map((v, i) => Math.abs(level(v) - level(b[i]))));
  now.forEach(([x, , c], i) => { if (x < -5) { west++; assert.ok(apart(c, paint) < 3, `${x}: ${c.map(level)}`); assert.ok(apart(was[i][2], paint) > 20, 'this test tells the two apart'); } else if (x > 5) assert.deepEqual(c, was[i][2]); });
  assert.ok(west > 100);
});
