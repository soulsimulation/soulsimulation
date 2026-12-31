// XP3: real meshes, library default regression, and the CLI's --on solver against fixture buildings.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import * as THREE from 'three';
import { GENERATORS, type Value } from '@souls/generators';
import { CORE_KIT, WorldModel, applyBatch, type Entity } from '@souls/world-compiler';
// The old server's runQuery layout rows for the facade-kit test below, recorded once per anchor step (#6404).
import recordedLayouts from '../fixtures/building-facade-layouts.json' with { type: 'json' };
// @ts-expect-error CLI modules are plain JS; exercise the actual relation path, without HTTP.
import { view } from '../../../../tools/god-skill/lib/mirror.mjs';
// @ts-expect-error CLI modules are plain JS.
import { solve } from '../../../../tools/god-skill/lib/solver.mjs';
import { buildingLayout } from '../../../../packages/generators/src/building.ts';
import fixtures from '../../../../packages/generators/src/fixtures/building-dress.json' with { type: 'json' };
import defaults from './building-defaults.fixture.json' with { type: 'json' };
import looks from './building-looks.json' with { type: 'json' };
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { keepFewBuildings, keptBuildings } from './building.mesh.ts';
import { Builder, sharedGeometryCount } from './building-kit.ts';

const flags = { chimney: false, shutters: false, flowerBoxes: false, quoins: false, hood: false, doorLamp: false };
const world = () => {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'b1' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  return w;
};
const w = world();
function draw(name: string, extra: Record<string, unknown> = {}, entity?: Entity) {
  const def = w.def(`core/${name}@1`)!;
  const params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
  Object.assign(params, extra);
  const e = entity ?? { id: 'b1', def: def.ref, in: { parent: 'world' }, by: 'b1', born: 0, v: 1, params } as Entity;
  const ctx = { def, entity: e, params, args: def.make.kind === 'gen' ? def.make.args ?? {} : {}, baked: w.bake(def, params as Record<string, Value>, 7), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as MeshCtx;
  return meshFor(def)!.build(ctx)!;
}
// hash: the exact float bytes, pinned on the authoring platform (macOS arm64). grid: the same values on a 1e-3 grid, which
// every platform must match: Linux x64 rounds a few lighthouse trig results one float32 ulp differently (Modal V4, Node 22
// and 26 alike), which changes exact bytes but no shape.
const EXACT = process.platform === 'darwin' && process.arch === 'arm64';
// The builder's own floats: a mesh holds normals and colours in the card's small formats (packed.ts), so the pins are of what went in,
// and each mesh is held against them: each number within half a step of its format.
const floats = new WeakMap<THREE.BufferGeometry, Map<string, ArrayLike<number>>>(), emit = Builder.prototype.emit;
Builder.prototype.emit = function (materials) {
  const raw = this.raw(), out = emit.call(this, materials);
  for (const r of raw) if (r.p.length) { const [group, layer] = r.k.split('|'), m = out.groups.get(group)!.children.find((c) => c.name === `${group} ${layer}`) as THREE.Mesh; floats.set(m.geometry, new Map<string, ArrayLike<number>>([['position', r.p], ['normal', r.n], ['color', r.c]])); }
  return out;
};
const numbers = (a: THREE.BufferAttribute | THREE.InterleavedBufferAttribute, from = 0, to = a.count) => Array.from({ length: (to - from) * 3 }, (_, i) => a.getComponent(from + Math.floor(i / 3), i % 3));
function builtFloats(m: THREE.Mesh, k: string): Float32Array {
  const g = m.geometry, own = floats.get(g)?.get(k) as Float32Array, held = numbers(g.attributes[k]), off = k === 'position' ? 0 : (k === 'color' ? 0.5 / 65535 : / (wall|floor|roof)$/.test(m.name) ? 0.5 / 32767 : 0.5 / 127) + 1e-7;
  assert.ok(own, `${m.name}: its floats`); assert.equal(held.length, own.length); for (let i = 0; i < own.length; i++) if (Math.abs(held[i] - own[i]) > off) assert.fail(`${m.name} ${k} ${i}: ${held[i]} for ${own[i]}`);
  return own;
}
function stats(g: THREE.Object3D) {
  const h = createHash('sha256'), q = createHash('sha256'); let tris = 0, draws = 0;
  g.traverse(o => { const m = o as THREE.Mesh; if (!m.isMesh || m.userData.shadowProxy) return;   // (the shadow proxy is position only: not a drawn part)
    h.update(m.name); q.update(m.name);
    for (const k of ['position', 'normal', 'color']) { const a = builtFloats(m, k); h.update(new Uint8Array(a.buffer, a.byteOffset, a.byteLength)); q.update(new Uint8Array(Int32Array.from(a, (v) => Math.round(v * 1000)).buffer)); }
    tris += m.geometry.attributes.position.count / 3; draws++;
  });
  return { hash: h.digest('hex'), grid: q.digest('hex'), tris, draws };
}
function triangles(g: THREE.Object3D) {
  const out: string[] = [];
  g.traverse(o => { const m = o as THREE.Mesh; if (!m.isMesh || m.userData.shadowProxy) return;
    const a = m.geometry.attributes;
    for (let i = 0; i < a.position.count; i += 3) out.push(m.name + ':' + ['position', 'normal', 'color'].map(k => numbers(a[k], i, i + 3).join(',')).join('|'));
  });
  return out;
}

test('all 40 library buildings retain exact pre-XP3 positions, normals, colours and draw counts', () => {
  assert.equal(defaults.length, new Set(CORE_KIT.filter(d => d.make.kind === 'gen' && d.make.gen === 'building/1').map(d => d.name)).size);   // types, not revisions (door-fitted @2s, #2383)
  for (const { name, hash, ...expected } of defaults) {
    const { hash: actual, ...rest } = stats(draw(name.replace(/^core-/, '')));
    assert.deepEqual(rest, expected, name);
    if (EXACT) assert.equal(actual, hash, `${name}: exact bytes on the authoring platform`);
  }
  // Retired revisions a world may have pinned draw as they did (since then every house has closed corners, and door frames that stand clear of the wall: building-corner.test.ts, building-openings.test.ts). core/apartment-block's revision fc05f52b2fcf (before
  // plan.landing, lane BSGEN 2026-10-21) keeps its full-width stair flights: its plan without `landing`, same facade look.
  for (const { name, strip, ...expected } of RETIRED) {
    const def = w.def(`core/${name.replace(/^core-/, '')}@1`)!, plan = { ...(def.params.plan as { default: Record<string, unknown> }).default };
    for (const k of strip) delete plan[k];
    const { hash: actual, ...rest } = stats(draw(name.replace(/^core-/, ''), { plan }));
    const { hash, ...pinned } = expected;
    assert.deepEqual(rest, pinned, `${name} (retired revision)`);
    if (EXACT) assert.equal(actual, hash, `${name} (retired revision): exact bytes on the authoring platform`);
  }
});
const RETIRED = [{ name: 'core-apartment-block', strip: ['landing'], hash: '18fa99fc153c73b2b4cd6a448d7d982ae5ea1cb371e9bcccb994d26684926037', grid: '3f127709d4107eaf39c2fead29c8675d861c4277306e1ba7be637447a8498abf', tris: 6214, draws: 19 }];

test('every facade-seed alias (building-looks.json) names a current library building revision', () => {
  const current = new Set(CORE_KIT.map((d) => w.resolvedDef(`${d.name}@${d.version ?? 1}`)!).filter((d) => d.make.kind === 'gen' && d.make.gen === 'building/1').map((d) => d.hash));
  // A revision a world pinned before the current one keeps its alias (the world keeps its facade), so a key may be a retired
  // revision, but only of a look some current revision still carries: an edited def whose alias was not carried forward fails.
  const carried = new Set(Object.entries(looks).filter(([hash]) => current.has(hash)).map(([, was]) => was));
  for (const [hash, was] of Object.entries(looks)) { assert.ok(current.has(hash) || carried.has(was), `stale alias ${hash.slice(0, 12)} (was ${was.slice(0, 12)})`); assert.notEqual(hash, was); }
});

test('each ornament switch removes only its own triangles, without changing the remaining seeded facade', () => {
  for (const key of Object.keys(flags)) {
    let removed = 0;
    for (const name of ['cottage', 'townhouse', 'shop']) {
      // Small one-storey cases stay below the renderer's detail threshold in both variants.
      const small = { floors: 1, w: 8, d: 6 };
      const base = triangles(draw(name, small)), changed = triangles(draw(name, { ...small, [key]: false }));
      const counts = new Map<string, number>(); for (const t of base) counts.set(t, (counts.get(t) ?? 0) + 1);
      for (const t of changed) { const n = counts.get(t) ?? 0; assert.ok(n > 0, `${key} changed another triangle in ${name}`); counts.set(t, n - 1); }
      removed += base.length - changed.length;
    }
    assert.ok(removed > 0, `${key} actually removes geometry`);
  }
});

test('authored trim recolours the exterior sill and lintel vertices', () => {
  const params = { ...fixtures[1].params, ...flags, trim: '#112233' }, L = buildingLayout(params);
  const g = draw('cottage', params), wanted = new THREE.Color(params.trim);
  for (const op of L.openings.filter(o => o.exterior && o.kind === 'window')) {
    const wall = L.walls[op.wall], alongX = wall.axis === 'x', y = 0.1 + op.floor * L.fh + op.sill;
    for (const base of [y - 0.07, y + op.height]) {
      let count = 0;
      g.traverse(o => { const m = o as THREE.Mesh; if (!m.isMesh || !m.name.endsWith(' trim')) return;
        const P = m.geometry.attributes.position, C = m.geometry.attributes.color;
        for (let i = 0; i < P.count; i++) {
          const dx = P.getX(i) - op.at[0], dz = P.getZ(i) - op.at[1];
          if (Math.abs(P.getY(i) - base) > 1e-5 || Math.abs(alongX ? dx : dz) > op.width / 2 + 0.13 || Math.abs(alongX ? dz : dx) > wall.thick / 2 + 0.12) continue;
          assert.ok(Math.abs(C.getX(i) - wanted.r) < 8e-6 && Math.abs(C.getY(i) - wanted.g) < 8e-6 && Math.abs(C.getZ(i) - wanted.b) < 8e-6, `${op.id} trim vertex`); count++;
        }
      });
      assert.ok(count >= 6, `${op.id} has a coloured sill/lintel`);
    }
  }
});

test('church and tea-house fixtures remove the unwanted ornaments and mount facade kits via place --on relations', () => {
  for (const fixture of fixtures) {
    const model = world(), params = { ...fixture.params, ...flags };
    const recorded = recordedLayouts.fixtures.find(f => f.name === fixture.name)!, rowsOf = (ids: number[]) => structuredClone(ids.map(i => recordedLayouts.rows[i]));
    const shell = model.defineDef({ schema: 'def/1', name: 'fixture-shell', version: 1, form: 'point', layer: 'solid', make: { kind: 'gen', gen: 'building/1' }, size: { box: [12, 15, 24] } }, 'b1', 1);
    const placed = applyBatch(model, { ops: [{ op: 'place', def: shell.ref, name: fixture.name, p: [30, 0, 40], r: 0.6, params: params as never }] }, 'b1', 1);
    assert.equal(placed.result.accepted, true, JSON.stringify(placed.result));
    const host = model.get(fixture.name)!, baked = model.slotsOf(host);
    // Door lamps, hood, shutters, flower boxes and chimney colours never occur when switched off.
    const mesh = draw('cottage', params), colours = new Set<string>();
    mesh.traverse(o => { const m = o as THREE.Mesh; if (!m.isMesh || m.userData.shadowProxy) return; const c = m.geometry.attributes.color;
      for (let i = 0; i < c.count; i++) colours.add(new THREE.Color(c.getX(i), c.getY(i), c.getZ(i)).getHexString());
    });
    for (const hex of ['8a4a36', 'a3442f', '6e4a30', 'd9485f', 'f1c84b', 'e86aa8', '9b6fd1', 'ff8a3d']) assert.equal(colours.has(hex), false, `${fixture.name}: no unwanted ${hex}`);
    const def = model.defineDef({ schema: 'def/1', name: 'facade-kit', version: 1, form: 'point', layer: 'decor', anchor: 'base', tags: ['building-part'], make: { kind: 'gen', gen: 'kit/2', args: { shapes: [{ kind: 'box', at: [0, 0.5, 0.06], size: [1, 1, 0.12], color: '#224422', collide: false }] } }, size: { box: [1, 1, 0.12] } }, 'b1', 1);
    const anchors = baked.filter(s => /^(opening-|facade-|gable-|ridge$)/.test(s.id));
    assert.ok(anchors.some(s => s.id.startsWith('opening-')) && anchors.some(s => s.id.startsWith('gable-')) && anchors.some(s => s.id === 'ridge'));
    assert.deepEqual(recorded.steps.map(st => st.slot), anchors.map(a => a.id), `${fixture.name}: the recorded layouts are for these anchors`);
    for (const [i, slot] of anchors.entries()) {
      const step = recorded.steps[i];
      const layout = { layout: { entities: rowsOf(step.obbs) } };
      assert.deepEqual(layout.layout.entities.map(r => r.id), [...model.entities.keys()], `${fixture.name}/${slot.id}: one recorded row per entity`);
      const v = view({ rows: layout.layout.entities, snapshot: { entities: [...model.entities.values()], defs: model.allDefs() }, extent: 1000 });
      const solved = solve(v, { def: def.ref, form: 'point', layer: 'decor', box: [1, 1, 0.12] }, { on: `${fixture.name}/${slot.id}` });
      const candidate = solved.items[0].candidates[0];
      assert.deepEqual(candidate.in, { parent: fixture.name, slot: slot.id });
      const name = `ornament-${i}`;
      const r = applyBatch(model, { ops: [{ op: 'place', def: def.ref, name, ...candidate }] }, 'b1', i + 2);
      assert.equal(r.result.accepted, true, `${fixture.name}/${slot.id}: ${JSON.stringify(r.result)}`);
      const child = [...model.entities.values()].find(e => e.name === name)!, pose = model.worldPose(child), hp = model.worldPose(host);
      assert.ok(Math.abs(pose.y - hp.y - slot.p[1]) < 0.001);
      assert.ok(Math.abs(pose.yaw - hp.yaw - slot.yaw) < 0.001);
      const full = { layout: { entities: rowsOf(step.full) } };
      assert.deepEqual(full.layout.entities.map(r => r.id), [...model.entities.keys()]);
      const vv = view({ rows: full.layout.entities, snapshot: { entities: [...model.entities.values()] }, extent: 1000 });
      assert.throws(() => solve(vv, { def: def.ref, form: 'point', layer: 'decor', box: [1, 1, 0.12] }, { on: `${fixture.name}/${slot.id}` }), /is full/);
    }
    console.log(`${fixture.name}: ${anchors.length} facade kits accepted from --on solver; no raw coordinate acts`);
  }
});

test('#8120: a phone in a very large world keeps few houses beside those it draws; the same house again is the same shape, one long gone is made anew, and it looks the same', () => {
  const shapes = (g: THREE.Object3D) => { const out: THREE.BufferGeometry[] = []; g.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && !m.userData.shadowProxy) out.push(m.geometry); }); return out; };
  const house = (wall: string) => draw('cottage', { ...flags, wall }), walls = ['#d0c0a0', '#a0c0d0', '#c0a0a0', '#a0a0c0', '#b0c0a0', '#c0b0d0', '#908070'];
  const before = stats(house(walls[0]!));
  keepFewBuildings(true);
  try {
    const first = house(walls[0]!), made = shapes(first); assert.deepEqual(shapes(house(walls[0]!)), made, 'one shape for both');
    const kept = keptBuildings(); house(walls[0]!); assert.equal(keptBuildings(), kept); assert.ok(kept > 0);
    assert.deepEqual(stats(first), before, 'the same picture as on a computer');
    for (const x of walls.slice(1)) house(x);
    assert.deepEqual(stats(first), before, 'one that still stands keeps its shape');
    const again = house(walls[0]!); assert.notEqual(again.children[0], first.children[0]); assert.deepEqual(stats(again), before, 'made anew: the same picture');
    assert.equal(keptBuildings(), 4); assert.ok(sharedGeometryCount() <= 96, String(sharedGeometryCount()));
  } finally { keepFewBuildings(false); }
});
