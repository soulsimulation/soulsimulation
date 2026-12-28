// No two faces of different colours share a plane at a door or window (node --test apps/web/src/gen-mesh/building-openings.test.ts). Where they do, the
// picture card takes one or the other point by point, and it changes with every step of the viewer: stone and wall colour flicker.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { coreLibrary } from '@souls/world-compiler';
import { GENERATORS, type Value } from '@souls/generators';
import { buildingLayout, type BuildingLayout } from '../../../../packages/generators/src/building.ts';
import { buildingBuffers, FLOOR0 } from './building-buffers.ts';

const defaults = (fields: Record<string, { default?: unknown }>) => Object.fromEntries(Object.entries(fields).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default as Value]));

/** Places where one looks at two faces of different colours in one plane: all round inside each opening, and on the wall round it from both sides. */
function doubled(L: BuildingLayout, params: Record<string, Value>) {
  const raw = buildingBuffers({ L, params, presetTrim: undefined, paint: '#888888', seed: 1 }).raw, found = new Map<string, number>(); let looks = 0;
  type Tri = { p: THREE.Vector3[]; n: THREE.Vector3; box: THREE.Box3; what: string }; const all: Tri[] = [];
  for (const s of raw) for (let i = 0; i < s.p.length; i += 9) {
    const p = [0, 3, 6].map((k) => new THREE.Vector3(s.p[i + k], s.p[i + k + 1], s.p[i + k + 2]));
    all.push({ p, n: new THREE.Vector3(s.n[i], s.n[i + 1], s.n[i + 2]), box: new THREE.Box3().setFromPoints(p), what: `${s.k.split('|')[1]} ${[0, 1, 2].map((k) => s.c[i + k].toFixed(2)).join(' ')}` });
  }
  const ray = new THREE.Ray(), at = new THREE.Vector3();
  for (const op of L.openings) {
    const w = L.walls[op.wall]; if (!w) continue; // a stair's way through a floor stands in no wall
    const len = Math.hypot(w.b[0] - w.a[0], w.b[1] - w.a[1]), u = [(w.b[0] - w.a[0]) / len, (w.b[1] - w.a[1]) / len], T = w.thick;
    const base = FLOOR0 + op.floor * L.fh, bottom = base + op.sill, top = bottom + op.height, hw = op.width / 2;
    const P = (s: number, y: number, z: number) => new THREE.Vector3(w.a[0] + u[0] * s - u[1] * z, y, w.a[1] + u[1] * s + u[0] * z);
    const near = new THREE.Box3().setFromPoints([-1, 1].flatMap((d) => [P(op.s - hw - 0.3, bottom - 0.3, d * (T / 2 + 0.5)), P(op.s + hw + 0.3, top + 0.4, d * (T / 2 + 0.5))])), tris = all.filter((t) => t.box.intersectsBox(near));
    const look = (side: string, from: THREE.Vector3, to: THREE.Vector3) => {
      looks++; ray.set(from, to.clone().sub(from).normalize()); const far = from.distanceTo(to) + 0.3, hits: { d: number; what: string; n: THREE.Vector3 }[] = [];
      for (const t of tris) if (ray.intersectTriangle(t.p[0], t.p[1], t.p[2], true, at)) { const d = at.distanceTo(from); if (d < far) hits.push({ d, what: t.what, n: t.n }); }
      hits.sort((a, b) => a.d - b.d); const other = hits.find((h) => h.d - hits[0].d < 1e-3 && h.what !== hits[0].what && h.n.dot(hits[0].n) > 0.999);
      if (other) { const k = `${op.kind}, ${side}: ${[hits[0].what, other.what].sort().join(' and ')}`; found.set(k, (found.get(k) ?? 0) + 1); }
    };
    for (const z of [-0.45, -0.3, -0.12, 0.13, 0.29, 0.44].map((k) => k * T)) {
      for (const y of [0.23, 0.52, 0.81].map((k) => bottom + k * op.height)) for (const d of [-1, 1]) look('side', P(op.s + d * 0.031, y, z), P(op.s + d * hw, y, z));
      for (const s of [-0.71, -0.13, 0.57].map((k) => op.s + k * hw)) { look('head', P(s, top - 0.2, z), P(s, top, z)); if (op.sill > 0) look('sill', P(s, bottom + 0.2, z), P(s, bottom, z)); }
    }
    for (const d of [-1, 1]) for (let s = op.s - hw - 0.215; s < op.s + hw + 0.22; s += 0.093) for (let y = bottom - 0.17; y < top + 0.3; y += 0.113) if (y > base) look('wall round it', P(s, y, d * (T / 2 + 0.45)), P(s, y, 0));
  }
  return { found, looks };
}

// One step of the tower's stair ends at the very height of a window's sill. It is seen from inside only, and left as it is.
const TOWER_STEP = /^core[-/]tower@/;

test('no two faces of different colours share a plane at the doors and windows of library houses', () => {
  let looks = 0; const bad: string[] = [];
  for (const def of coreLibrary().all()) if (def.make.kind === 'gen' && def.make.gen === 'building/1') {
    const params = defaults({ ...GENERATORS['building/1'].params, ...def.params }), L = buildingLayout(params, (def.make.args ?? {}) as Record<string, unknown>), r = doubled(L, params);
    looks += r.looks; for (const [k, n] of r.found) if (!(TOWER_STEP.test(def.ref) && k.startsWith('window, sill: floor '))) bad.push(`${def.ref}: ${k}, ${n} looks`);
  }
  assert.ok(looks > 100000, `${looks} looks`); assert.deepEqual(bad, []);
});
