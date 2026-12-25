// Lane PERF-MATERIALS: shared materials stay shared. A per-object edit is a cached variant of its source material
// (material-variants.ts), lamp glow levels are variants (motion.ts), and static-merge's merged materials are one per
// distinct values across files (static-merge.ts).
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/gen-mesh/material-variants.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Entity, StoredDef } from '@souls/world-compiler';
import { RainbowThings, holdRainbow } from '../atmosphere/rainbow-things.ts';
import { WindPatches } from '../atmosphere/wind.ts';
import { buildingOf, shareInBuilding, VARIANT_CAP, variantCount, variantOf } from './material-variants.ts';
import { quantizeGlow, setClockNight, STEADY_WOBBLE_HZ, steadyGlowAt, syncLightGlow } from './motion.ts';
import { mergedMaterialCount, mergeStatic } from './static-merge.ts';

test('variantOf: one clone per (source, key), shared, released with its source, capped', () => {
  const base = new THREE.MeshStandardMaterial({ color: '#ff0000', roughness: 0.5 });
  const a = variantOf(base, 'offset', (m) => { m.polygonOffset = true; m.polygonOffsetFactor = -2; });
  const b = variantOf(base, 'offset', (m) => { m.polygonOffsetFactor = -99; });   // never runs: cached
  assert.equal(a, b); assert.notEqual(a, base);
  assert.equal(a.polygonOffsetFactor, -2); assert.equal(base.polygonOffset, false, 'the source is not written');
  assert.equal(a.color.getHexString(), 'ff0000'); assert.equal(a.roughness, 0.5);
  const c = variantOf(base, 'dim', (m) => { m.emissiveIntensity = 0; });
  assert.notEqual(c, a); assert.equal(variantCount(base), 2);
  let disposed = 0; a.addEventListener('dispose', () => disposed++); c.addEventListener('dispose', () => disposed++);
  base.dispose(); assert.equal(disposed, 2, 'variants go with their source'); assert.equal(variantCount(base), 0);
  const other = new THREE.MeshStandardMaterial();
  for (let i = 0; i < VARIANT_CAP + 10; i++) variantOf(other, 'k' + i, () => {});
  assert.equal(variantCount(other), VARIANT_CAP);
  assert.equal(variantCount(new THREE.MeshStandardMaterial()), 0);
});

const bodyLib = new THREE.MeshStandardMaterial({ color: '#777777' });
function lamp(lib: THREE.MeshStandardMaterial, flame = false) {
  const g = new THREE.Group(), body = new THREE.Mesh(new THREE.BoxGeometry(), bodyLib);
  const glow = new THREE.Mesh(new THREE.BoxGeometry(), lib);
  if (flame) { const pivot = new THREE.Group(); pivot.name = 'role:flame'; pivot.userData.role = 'flame'; pivot.add(glow); g.add(pivot); } else g.add(glow);
  g.add(body);
  return { g, glow, body };
}
const entity = (id: string, state: Record<string, unknown> = {}) => ({ id, def: 'core/street-lamp@1', in: { parent: 'world' }, by: 'x', born: 0, v: 1, state, seed: 3 } as unknown as Entity);
const lampDef = { name: 'street-lamp', components: { light: { color: '#ffe9c4', intensity: 1 } }, tags: [], make: { kind: 'gen', gen: 'kit/2', args: {} } } as unknown as StoredDef;

test('lamps at the same glow level share one material; off and flame parts are variants of their own', () => {
  const lib = new THREE.MeshStandardMaterial({ color: '#ffffff', emissive: '#ffe9c4', emissiveIntensity: 1, vertexColors: true });
  lib.userData.kitGlowIntensity = 0.8;
  const a = lamp(lib), b = lamp(lib), c = lamp(lib), f = lamp(lib, true);
  syncLightGlow(a.g, entity('a'), lampDef, null, 100); syncLightGlow(b.g, entity('b'), lampDef, null, 100);
  assert.notEqual(a.glow.material, lib, 'the library material is never written');
  assert.equal(a.glow.material, b.glow.material, 'two lamps at one level draw with one material');
  assert.equal(a.body.material, b.body.material, 'parts without a glow keep the library material');
  assert.equal(lib.emissiveIntensity, 1);
  const level = (a.glow.material as THREE.MeshStandardMaterial).emissiveIntensity;
  assert.equal(level, quantizeGlow(level), 'levels are quantised to ~1% steps');
  assert.ok(level > 0 && level < 2, String(level));
  syncLightGlow(c.g, entity('c', { on: false }), lampDef, null, 100);
  assert.equal((c.glow.material as THREE.MeshStandardMaterial).emissiveIntensity, 0);
  assert.notEqual(c.glow.material, a.glow.material);
  syncLightGlow(f.g, entity('f'), lampDef, null, 100);
  const fm = f.glow.material as THREE.MeshStandardMaterial;
  assert.notEqual(fm, a.glow.material, 'a flame part dims its albedo: its own variant');
  assert.ok(fm.color.r < 0.2 && fm.userData.flameCap, 'dimmed once, not per sync');
  syncLightGlow(f.g, entity('f'), lampDef, null, 101); assert.equal((f.glow.material as THREE.MeshStandardMaterial).color.r, fm.color.r);
  assert.ok(variantCount(lib) <= 4, `variants ${variantCount(lib)}`);
  // a later sync at the same level is a no-op; a different level is another shared variant
  const before = a.glow.material; syncLightGlow(a.g, entity('a'), lampDef, null, 100); assert.equal(a.glow.material, before);
  const seen = new Set<THREE.Material>(); for (let t = 0; t < 40; t++) { syncLightGlow(a.g, entity('a'), lampDef, null, t * 0.37); seen.add(a.glow.material as THREE.Material); }
  assert.ok(seen.size > 1 && seen.size <= 40, `breathing spans a bounded set of quantised levels (${seen.size})`);
});

function model(roughness: number, color: string) {
  const root = new THREE.Group();
  for (let i = 0; i < 3; i++) { const m = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ color, roughness, metalness: 0 })); m.position.x = i; root.add(m); }
  return root;
}
test('static-merge: models with the same plain material values share one merged material', () => {
  const n0 = mergedMaterialCount();
  const a = model(0.8, '#aa3333'), b = model(0.8, '#33aa33'), c = model(0.6, '#aa3333');
  assert.ok(mergeStatic(a, false)); assert.ok(mergeStatic(b, false)); assert.ok(mergeStatic(c, false));
  const mat = (r: THREE.Object3D) => ((r.children.find((o) => (o as THREE.Mesh).isMesh) as THREE.Mesh).material as THREE.MeshStandardMaterial);
  assert.equal(mat(a), mat(b), 'the colour is in the vertices: one material for both');
  assert.notEqual(mat(a), mat(c), 'a different roughness is another material');
  assert.equal(mat(a).vertexColors, true); assert.equal(mat(a).roughness, 0.8); assert.equal(mat(c).roughness, 0.6);
  assert.equal(mergedMaterialCount() - n0 <= 2, true);
  assert.ok(mergeStatic(model(0.8, '#000000'), false)); assert.equal(mergedMaterialCount() - n0 <= 2, true, 'a fourth model adds none');
});

// PERF-BATCH round 2: a steady lamp's glow merges by its base material at the shared level; patterned, flame and off glows stay dynamic
test('steady glows merge by base material at a tracked level; an off lamp is dynamic and thaws its frozen owner', async () => {
  const { glowSourceMaterial, mergedGlowMaterial, steadyGlowLevel } = await import('./motion.ts');
  const base = new THREE.MeshStandardMaterial({ color: '#ffffff', emissive: '#ffe9c4', emissiveIntensity: 1, vertexColors: true }); base.userData.kitGlowIntensity = 0.8;
  const a = lamp(base), b = lamp(base), c = lamp(base);
  syncLightGlow(a.g, entity('a'), lampDef, null, 100); syncLightGlow(b.g, entity('b'), lampDef, null, 100);
  assert.equal(glowSourceMaterial(a.glow), base); assert.equal(glowSourceMaterial(b.glow), base);
  assert.equal(a.glow.userData.renderDynamic, undefined);
  const level = (a.glow.material as THREE.MeshStandardMaterial).emissiveIntensity;
  assert.equal(steadyGlowLevel(base), level);
  const merged = mergedGlowMaterial(base) as THREE.MeshStandardMaterial; assert.ok(merged && merged !== base);
  assert.equal(merged.emissiveIntensity, level); assert.equal(merged.emissive.getHex(), base.emissive.getHex());
  assert.equal(mergedGlowMaterial(base), merged, 'one merged material per base');
  syncLightGlow(a.g, entity('a'), lampDef, null, 101);   // the level moves with the clock: the merged material follows the lamps' variant
  assert.equal(merged.emissiveIntensity, (a.glow.material as THREE.MeshStandardMaterial).emissiveIntensity);
  // an off lamp: dynamic, no source material, its frozen owner asked to thaw
  c.g.userData.frozenDrawn = { thaw: false };
  syncLightGlow(c.g, entity('c', { on: false }), lampDef, null, 100);
  assert.equal(c.glow.userData.renderDynamic, true); assert.equal(glowSourceMaterial(c.glow), null); assert.equal((c.g.userData.frozenDrawn as { thaw: boolean }).thaw, true);
  // switched on again: steady, and the owner thaws once more so the batches take it back
  (c.g.userData.frozenDrawn as { thaw: boolean }).thaw = false;
  syncLightGlow(c.g, entity('c'), lampDef, null, 100);
  assert.equal(c.glow.userData.renderDynamic, undefined); assert.equal(glowSourceMaterial(c.glow), base); assert.equal((c.g.userData.frozenDrawn as { thaw: boolean }).thaw, true);
  assert.equal(mergedGlowMaterial(new THREE.MeshStandardMaterial()), null);
});

test('#1588: the shared steady glow level steps at most ~4 times a second (day, dusk, night), and at least once a second', () => {
  const t0 = 1_800_000_000;   // world seconds (motion.ts worldSeconds passes these through)
  for (const night of [0, 0.5, 1]) {
    setClockNight(night);
    let steps = 0, last = quantizeGlow(steadyGlowAt(t0, null));
    for (let f = 1; f <= 60 * 60; f++) { const q = quantizeGlow(steadyGlowAt(t0 + f / 60, null)); if (q !== last) { last = q; steps++; } }
    assert.ok(steps <= 60 * STEADY_WOBBLE_HZ, `night ${night}: ${steps} steps in 60 s`);
    assert.ok(steps >= 60, `night ${night}: still breathing (${steps} steps in 60 s)`);
    if (night === 0) assert.ok(steps / 60 < 4.5, `by day ${steps / 60} steps/s`);
  }
  setClockNight(null);
});

const clay = (name = 'clay', edit: (m: THREE.MeshPhysicalMaterial) => void = () => {}) => { const m = new THREE.MeshPhysicalMaterial({ name, color: '#aa5533', roughness: 0.4, clearcoat: 0.3 }); m.userData.edenAsset = true; edit(m); return m; };
/** A thing as the page builds it: its model in a group, `building` its def's tag. */
const thing = (m: THREE.Material, building: string | null, mesh = 'Mesh_0') => { const o = new THREE.Group(), part = new THREE.Mesh(new THREE.BoxGeometry(), m); part.name = mesh; o.add(part); if (building) shareInBuilding(o, building); return part; };

test('the parts of one building wear one material where theirs say the same; nothing else does', () => {
  const dome = buildingOf({ tags: ['walls', 'part-of-dome'] })!; assert.equal(dome, 'part-of-dome'); assert.equal(buildingOf({ tags: ['dome'] }), null);
  const first = thing(clay(), dome).material; assert.equal(thing(clay(), dome).material, first);
  assert.notEqual(thing(clay(), 'part-of-barn').material, first); const alone = clay(); assert.equal(thing(alone, null).material, alone);
  const other: ((m: THREE.MeshPhysicalMaterial) => void)[] = [(m) => { m.roughness = 0.41; }, (m) => { m.color.r += 1e-4; }, (m) => { m.side = THREE.DoubleSide; }, (m) => { m.clearcoat = 0; }, (m) => { m.transparent = true; }, (m) => { m.normalScale.x = 2; }, (m) => { m.map = new THREE.Texture(); }, (m) => { m.userData.glow = 1; }, (m) => { m.attenuationColor.g = 0.5; }, (m) => { m.onBeforeCompile = () => {}; }];
  for (const edit of other) { const m = clay('clay', edit); assert.equal(thing(m, dome).material, m, String(edit)); }
  const glass = clay('glass'); assert.equal(thing(glass, dome).material, glass); const none = clay(''); thing(clay(''), dome); assert.equal(thing(none, dome).material, none, 'without a name a look finds it by its mesh');
});
test('with the wind on: no wall sways and the plant beside it does, whoever loads first; a part that comes later is dressed as the others', () => {
  for (const plantFirst of [true, false]) {
    const scene = new THREE.Scene(), wind = new WindPatches(), building = `part-of-hall-${plantFirst}`;
    const plant = () => thing(clay(), null, 'leaf clusters'), wall = () => thing(clay(), building, 'Mesh_0'), [a, b] = plantFirst ? [plant(), wall()] : [wall(), plant()], [leaves, stone] = plantFirst ? [a, b] : [b, a];
    scene.add(a.parent!); wind.scan(scene, 0); scene.add(b.parent!); wind.scan(scene, 1);
    assert.deepEqual(wind.modes(), { crown: 1 }); assert.ok(Object.hasOwn(leaves.material as THREE.Material, 'onBeforeCompile')); assert.equal(Object.hasOwn(stone.material as THREE.Material, 'onBeforeCompile'), false);
    const mine = stone.material as THREE.MeshPhysicalMaterial; mine.onBeforeCompile = () => {}; mine.side = THREE.DoubleSide;   // a look has dressed it
    const late = wall(); scene.add(late.parent!); wind.scan(scene, 2); assert.equal(late.material, mine); assert.equal(wind.count, 1);
  }
});
test('one part fades, is tinted or goes dark: the part beside it, of the same material, stays as it is', () => {
  const one = thing(clay(), 'part-of-mill'), beside = thing(clay(), 'part-of-mill'), shared = beside.material as THREE.MeshPhysicalMaterial, was = JSON.stringify(shared.toJSON()); assert.equal(one.material, shared);
  holdRainbow(one.parent!); const scene = new THREE.Scene(); scene.add(one.parent!, beside.parent!); const fading = new RainbowThings(); fading.scan(scene);
  for (const k of [0.7, 0.2, 0]) { fading.apply(k); assert.equal((one.material as unknown as THREE.Material).opacity, k); assert.equal(beside.material, shared); assert.equal(shared.opacity, 1); assert.equal(shared.transparent, false); }
  const tinted = variantOf(shared, 'look:red', (m) => { m.color.set('#ff0000'); }); assert.notEqual(tinted, shared);
  assert.equal(JSON.stringify(shared.toJSON()), was); assert.equal(thing(clay(), 'part-of-mill').material, shared, 'the next part wears the untouched one');
});
