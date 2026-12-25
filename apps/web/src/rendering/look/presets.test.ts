import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, lookMatches } from './index.ts';
import { DEFAULT_LOOK, lookLayers, PRESETS } from './presets.ts';
import { entryFor, resolveLook, type LookValues, type WorldLookEntry } from './record.ts';
import { lookPatches } from './registry.ts';
import { VolumeFill } from './light-volume.ts';
import { WORLD_LOOKS } from './worlds.ts';

const TIERS = ['full', 'phone'] as const, NEUTRAL = {};
const open = (worldId: string, search: string, worlds?: Record<string, WorldLookEntry>, tier: 'full' | 'phone' = 'full') =>
  new LookNext({ worldId, tier, search, renderer: { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, extensions: { has: () => false } } as unknown as THREE.WebGLRenderer, scene: new THREE.Scene(), available: true, ...(worlds ? { worlds } : {}) });
const sorts: [string, LookValues][] = [['default', DEFAULT_LOOK], ...Object.entries(PRESETS)];

void test('a world without an entry shows today\'s page, and the shared default once its address asks for the look', () => {
  const plain = open('some-new-world', ''), asked = open('some-new-world', '?look=next');
  assert.equal(plain.on, false); assert.equal(asked.on, true);
  assert.deepEqual(asked.record, resolveLook('full', DEFAULT_LOOK));
  for (const [name, values] of sorts) assert.ok(!('on' in values) && !('preset' in values), `${name}: only a world's own entry turns its look on`);
  plain.dispose(); asked.dispose();
});

void test('default, then the preset, then the world\'s own lines; without a preset the world\'s lines stand alone', () => {
  const base: LookValues = { light: { sun: 1.1, hemi: 0.9 } }, own: WorldLookEntry = { light: { sun: 1.7 } };
  assert.deepEqual(lookLayers(undefined, base), [base]);
  assert.deepEqual(lookLayers(own, base), [own]);
  assert.deepEqual(lookLayers({ ...own, preset: 'mars' }, base), [base, PRESETS.mars, { ...own, preset: 'mars' }]);
  assert.equal(resolveLook('full', ...lookLayers({ ...own, preset: 'mars' }, base)).light.sun, 1.7);
});

void test('worlds that write all their values keep them one by one, on both tiers', () => {
  for (const [id, entry] of Object.entries(WORLD_LOOKS)) if (!entry.preset) for (const tier of TIERS) {
    const look = open(id, '', undefined, tier), before = resolveLook(tier, entry);
    for (const [group, fields] of Object.entries(before)) for (const [field, value] of Object.entries(fields)) assert.deepEqual((look.record as unknown as Record<string, Record<string, unknown>>)[group][field], value, `${id} ${tier} ${group}.${field}`);
    look.dispose();
  }
  assert.equal(WORLD_LOOKS['verdelis-eden-1'].preset, undefined);
});

void test('a list of worlds handed in stays as it is: nothing is laid under it', () => {
  const look = open('w', '?look=next', {}); assert.deepEqual(look.record, resolveLook('full', NEUTRAL)); look.dispose();
});

void test('phones get no new pass, texture lookup or triangle from the default or a preset', () => {
  const none = resolveLook('phone', NEUTRAL);
  for (const [name, values] of sorts) {
    const r = resolveLook('phone', DEFAULT_LOOK, values);
    assert.deepEqual([r.environment.on, r.environment.anisotropy], [false, 0], name);
    assert.deepEqual([r.reflections, r.surface, r.plants, r.detail.finer], [none.reflections, none.surface, none.plants, none.detail.finer], name);
    assert.deepEqual([r.glass.bothSidesFrom, r.orbs.roundNearest], [0, 0], name); // the back of a pane, rounder bodies: more triangles
  }
});

void test('Eden and Mars College stay as they are until their address asks, keep the page\'s own sky, and cost a phone no new texture or triangle', () => {
  const none = resolveLook('phone', NEUTRAL);
  for (const id of ['eden-2026-1', 'mars-2027-1']) {
    const plain = open(id, ''), asked = open(id, '?look=next'), phone = open(id, '?look=next', undefined, 'phone').record;
    assert.deepEqual([plain.on, asked.on, asked.record.sky.kind, asked.record.ground.of], [false, true, 'page', []], id);
    assert.deepEqual([phone.environment.on, phone.environment.anisotropy, phone.reflections, phone.surface, phone.plants, phone.glass.bothSidesFrom], [false, 0, none.reflections, none.surface, none.plants, 0], id);
    plain.dispose(); asked.dispose();
  }
});

void test('Mars College: a caravan\'s top, 2.4 to 3 m up, is no roof of a room; the lowest porch, just under 3.4 m, still is one', () => {
  const { bounce } = resolveLook('full', ...lookLayers(WORLD_LOOKS['mars-2027-1']));
  assert.ok(bounce.roofs > 0 && bounce.cut >= 3 && bounce.cut < 3.4, String(bounce.cut));
});

void test('Eden: a street lamp lights the house front beside it, and does not flood it', () => {
  const { volume } = resolveLook('full', ...lookLayers(WORLD_LOOKS['eden-2026-1'])), fill = new VolumeFill([0, -3, 0, 36, 24, 36], [{ x: 18, y: 4, z: 18, weight: 1, from: 'published' }], volume); fill.step();
  const { nx, ny, dx, dy, dz } = fill.grid, front = (metres: number) => { const q = ((Math.floor(18 / dz) * ny + Math.floor(7 / dy)) * nx + Math.floor((18 + metres) / dx)) * 4; return volume.strength * (fill.cells[q + 3] / 4 + Math.abs(fill.cells[q]) / 2); };
  assert.ok(front(3) > 0.5 && front(3) < 0.85, `3 m from the lamp: ${front(3)}`); assert.ok(front(5) > 0.15, `5 m: ${front(5)}`);
});

void test('a phone runs only sums in the shaders it has: glass, tone and haze; a pass, a lookup or a grid shows up here', () => {
  const map = new THREE.Texture(), glass = new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.38, roughness: 0.06 }), all = [new THREE.MeshStandardMaterial(), glass, new THREE.MeshStandardMaterial({ roughnessMap: map, metalnessMap: map })];
  const on = (tier: 'full' | 'phone', layers: readonly LookValues[]) => { const record = resolveLook(tier, ...layers); return lookPatches().filter((p) => all.some((m) => p.applies(m, new THREE.Mesh(new THREE.BufferGeometry(), m), record, tier))).map((p) => p.id); };
  for (const layers of [...sorts.map(([, values]) => [DEFAULT_LOOK, values]), ...['eden-2026-1', 'mars-2027-1'].map((id) => lookLayers(WORLD_LOOKS[id]))]) {
    assert.deepEqual(on('phone', layers).filter((id) => !['film-glass', 'tone', 'air-distance'].includes(id)), []);
    assert.ok(on('full', layers).includes('canvas-range'), 'the shade\'s passes run on full, and there only');
  }
});

void test('a preset names no world: its subjects are told by what they are', () => {
  for (const [name, { subjects = {} }] of sorts) {
    assert.equal(subjects.box ?? null, null, `${name}: a box is one world's place`);
    for (const list of [subjects.glass, subjects.orbs, subjects.lamps]) for (const p of list ?? []) assert.match(p, /^is:/, name);
  }
});

void test('glass is told by its material: clear and polished; water, haze, solid things and unknown words are not', () => {
  const of = (values: THREE.MeshStandardMaterialParameters) => lookMatches(['is:glass'], new THREE.MeshStandardMaterial(values), null);
  assert.equal(of({ transparent: true, opacity: 0.38, roughness: 0.06 }), true);
  assert.equal(of({ transparent: true, opacity: 0.78, roughness: 0.2 }), false, 'water');
  assert.equal(of({ transparent: true, opacity: 0.38, roughness: 0.06, name: 'kit water' }), false, 'water by its name');
  assert.equal(of({ transparent: true, opacity: 0.4, roughness: 0.9 }), false, 'cloth');
  assert.equal(of({ roughness: 0.06 }), false, 'polished stone');
  assert.equal(lookMatches(['is:glass'], new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.3 }), null), false);
  const m = new THREE.MeshStandardMaterial({ transparent: true, opacity: 0.38, roughness: 0.06 }), mesh = new THREE.Mesh(new THREE.BoxGeometry(), m);
  assert.equal(lookMatches(['is:glass'], m, mesh), true); m.opacity = 0.9; assert.equal(lookMatches(['is:glass'], m, mesh), true, 'what it was when first seen');
  assert.throws(() => lookMatches(['is:gold'], m, mesh), /is:gold/);
});

void test('a phone\'s list counts for the shared default and the preset too', () => {
  const entry: WorldLookEntry = { on: true, preset: 'mars', phone: ['detail'], light: { sun: 1.7 } }, base = DEFAULT_LOOK;
  const phone = resolveLook('phone', ...lookLayers(entry, base).map((l) => entryFor('phone', { ...l, phone: entry.phone })));
  assert.deepEqual(phone, resolveLook('phone', NEUTRAL));
  const look = open('w', '', { w: entry }, 'phone'); assert.equal(look.on, true); assert.deepEqual(look.record, resolveLook('phone', NEUTRAL)); look.dispose();
});
