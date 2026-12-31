// A laid deck is drawn where feet stand (#11070): the tops of its boards lie on the world's planks, its rails and beams
// follow them, and a thing without planks is drawn as it was.
//   node --test apps/web/src/gen-mesh/planks.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { prepareFor, queryOf } from '@souls/generators';
import { CORE_KIT, WorldModel, applyBatch } from '@souls/world-compiler';
import { MaterialLib } from './materials.ts';
import { meshFor, type MeshCtx } from './registry.ts';
import type { Plank } from './planks.ts';
import './water.mesh.ts';

type P2 = [number, number];
/** Planks 1 m deep and 3 m wide from (0, 0) along x, at these heights. */
const row = (...ys: number[]): Plank[] => ys.map((y, i) => ({ y, ring: [[i, 1.5], [i, -1.5], [i + 1, -1.5], [i + 1, 1.5]] as P2[] }));
const hump = row(0.12, 0.27, 0.38, 0.46, 0.46, 0.38, 0.27, 0.12);

function draw(def: string, path: P2[], planks?: Plank[], more: Record<string, unknown> = {}): THREE.Mesh {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'mesh' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const d = w.resolvedDef(def)!, made = prepareFor(d.make.kind === 'gen' ? d.make.gen : '', queryOf(w), { path }, {} as never);
  const done = applyBatch(w, { ops: [{ op: 'place', def, name: 'it', shape: { path }, params: (made?.params ?? {}) as never }] }, 'god', 1);
  assert.ok(done.result.accepted, JSON.stringify(done.result));
  const entity = w.get('it')!, defaults = Object.fromEntries(Object.entries(d.params).flatMap(([k, f]) => ((f as { default?: unknown }).default === undefined ? [] : [[k, (f as { default: unknown }).default]])));
  const ctx = { def: d, entity, params: { ...defaults, ...(entity.params ?? {}), ...(planks ? { planks } : {}), ...more }, args: {}, baked: w.bake(d, entity.params ?? {}, 0, entity.shape), model: w, materials: new MaterialLib(), tint: (_k: unknown, f: string) => f } as unknown as MeshCtx;
  return meshFor(d)!.build(ctx) as THREE.Mesh;
}
/** The heights a line straight down meets at (x, z), the highest first. */
function under(m: THREE.Mesh, x: number, z: number): number[] {
  const g = m.geometry, p = g.attributes.position, out: number[] = [], n = g.index ? g.index.count : p.count, v = (i: number) => { const k = g.index ? g.index.getX(i) : i; return [p.getX(k), p.getY(k), p.getZ(k)]; };
  for (let i = 0; i < n; i += 3) {
    const [a, b, c] = [v(i), v(i + 1), v(i + 2)], d = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]); if (Math.abs(d) < 1e-9) continue;
    const s = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / d, t = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / d;
    if (s >= 0 && t >= 0 && s + t <= 1) out.push(a[1] + s * (b[1] - a[1]) + t * (c[1] - a[1]));
  }
  return out.sort((q, r) => r - q);
}

test('#11070: the boards lie on the world\'s planks, 1 cm over them, on a hump, a slope and a platform', () => {
  const pier: Plank[] = [...row(0.12, 0.27, 0.42, 0.45, 0.45), { y: 0.45, ring: [[5, 2.5], [5, -2.5], [10, -2.5], [10, 2.5]] }];
  for (const [def, planks] of [['core/bridge@1', hump], ['core/pier@1', pier], ['core/bridge@1', row(0.12, 0.2, 0.28, 0.36)]] as [string, Plank[]][]) {
    const m = draw(def, [[0, 0], [planks.length, 0]], planks);
    for (const k of planks) for (const [t, u] of [[0.13, 0.2], [0.5, 0.45], [0.9, 0.8]]) {
      const [a, b, c, d] = k.ring, x = a[0] + (d[0] - a[0]) * t, z = a[1] + (b[1] - a[1]) * u, top = under(m, x, z)[0];
      assert.ok(Math.abs(top - k.y - 0.01) < 1e-6, `${def} at ${x}, ${z}: drawn at ${top}, walked at ${k.y}`); void c;
    }
  }
});

test('#11070: beside the boards the rail runs a metre over them from end to end, and no beam stands in the way', () => {
  const m = draw('core/bridge@1', [[0, 0], [8, 0]], hump);
  for (let x = 0.3; x < 8; x += 0.5) for (const z of [1.44, -1.44]) {
    const y = hump[Math.floor(x)].y, top = under(m, x, z)[0];
    assert.ok(top > y + 0.95 && top < y + 1.2, `rail at ${x}, ${z}: ${top} over ${y}`);
  }
  // open at both ends: nothing over the first and the last board between the rails
  for (const x of [0.02, 7.98]) for (const z of [-1, 0, 1]) assert.ok(under(m, x, z)[0] < 0.2);
  const bare = draw('core/bridge@1', [[0, 0], [8, 0]], hump, { rails: false });
  bare.geometry.computeBoundingBox(); assert.ok(bare.geometry.boundingBox!.max.y < 0.6, `no rails asked for, none drawn: ${bare.geometry.boundingBox!.max.y}`);
});

test('#11070: a bridge and a pier without the world\'s planks are drawn as they were', () => {
  const top = (m: THREE.Mesh, x: number, z = 0) => under(m, x, z)[0];
  const bridge = draw('core/bridge@1', [[0, 0], [10, 0]]), pier = draw('core/pier@1', [[0, 0], [10, 0]]);
  assert.ok(Math.abs(top(bridge, 5.1) - 1.54) < 0.02, `the old arch, 1.4 m over its ends: ${top(bridge, 5.1)}`);
  assert.ok(Math.abs(top(pier, 1.1) - top(pier, 8.1)) < 1e-6, 'level all along');
});

test('#11181: round a pier\'s platform no rail is drawn, as the world has none there; along the way to it the rails stay', () => {
  const pier: Plank[] = [...row(0.45, 0.45, 0.45, 0.45, 0.45), { y: 0.45, ring: [[5, 2.5], [5, -2.5], [10, -2.5], [10, 2.5]] }];
  const m = draw('core/pier@1', [[0, 0], [5, 0]], pier, { rails: true });
  for (const [x, z] of [[9.94, 0.6], [9.94, -1.9], [7.3, 2.44], [7.3, -2.44], [5.06, 2.1], [5.06, -2.1]]) assert.ok(under(m, x, z)[0] < 0.55, `at ${x}, ${z}: ${under(m, x, z)[0]}`);
  for (const z of [1.44, -1.44]) assert.ok(under(m, 2.5, z)[0] > 1.4, 'the rail of the way');
  const old = draw('core/pier@1', [[0, 0], [10, 0]], undefined, { rails: true }), y = under(old, 1.1, 0)[0]; // without the world's planks
  let most = -9; const p = old.geometry.attributes.position; for (let i = 0; i < p.count; i++) if (p.getX(i) > 10.2) most = Math.max(most, p.getY(i));
  assert.ok(most < y + 0.6, `over the platform at ${y} nothing but its mooring post: ${most}`);
});
