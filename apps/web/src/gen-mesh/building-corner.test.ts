// The corners of a building/1 house are closed (node --test apps/web/src/gen-mesh/building-corner.test.ts). A wall along x closes the
// corner by reaching past the wall across; its end was not drawn, so an 11 cm slit beside every corner showed the rooms from the side.
// Now the outer face of the wall across goes on over that end, with not one triangle more: published houses stand at their triangle budget.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { coreLibrary } from '@souls/world-compiler';
import { GENERATORS, type Value } from '@souls/generators';
import { buildingLayout, type BuildingLayout } from '../../../../packages/generators/src/building.ts';
import { buildingBuffers } from './building-buffers.ts';

const defaults = (fields: Record<string, { default?: unknown }>) => Object.fromEntries(Object.entries(fields).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default as Value]));
const solid = (L: BuildingLayout, params: Record<string, Value>) => buildingBuffers({ L, params, presetTrim: undefined, paint: '#888888', seed: 1 }).raw.map((s) => {
  const g = new THREE.BufferGeometry(); g.setAttribute('position', new THREE.BufferAttribute(s.p, 3));
  return new THREE.Mesh(g, new THREE.MeshBasicMaterial({ side: THREE.FrontSide })); });
/** The heights at which one looks past the outer half of a wall's end into the house, from two metres beside it. */
function open(L: BuildingLayout, meshes: THREE.Mesh[]) {
  const out: string[] = []; let ends = 0;
  for (const w of L.walls) if (w.exterior && w.axis === 'x') for (const [end, dir] of [[Math.min(w.a[0], w.b[0]), 1], [Math.max(w.a[0], w.b[0]), -1]]) {
    if (Math.abs(Math.abs(end) - L.W / 2) > 1e-6) continue; // the house's own corners; an end between two rooms of one front meets the next wall
    ends++;
    for (let y = w.y0 + 0.15; y < w.y1 - 0.15; y += 0.25) {
      const ray = new THREE.Raycaster(new THREE.Vector3(end - dir * 2, y, w.a[1] + (w.out![1] * w.thick) / 4), new THREE.Vector3(dir, 0, 0)), hit = ray.intersectObjects(meshes)[0];
      if (!hit || hit.distance > 2 + 0.01) out.push(`${w.id} at ${end.toFixed(2)}, ${y.toFixed(2)} m`);
    }
  }
  return { out, ends };
}

test('no corner of a library house stands open', () => {
  let ends = 0; const bad: string[] = [];
  for (const def of coreLibrary().all()) if (def.make.kind === 'gen' && def.make.gen === 'building/1') {
    const params = defaults({ ...GENERATORS['building/1'].params, ...def.params }), L = buildingLayout(params, (def.make.args ?? {}) as Record<string, unknown>);
    if (L.round || L.open || L.material === 'glass') continue; // a round house's walls meet each other; a glass one has a frame at the corner
    const r = open(L, solid(L, params)); ends += r.ends; if (r.out.length) bad.push(`${def.ref}: ${r.out[0]}`);
  }
  assert.ok(ends > 100, `${ends} ends looked at`); assert.deepEqual(bad, []);
});

test('a corner is closed by the outer face of the wall across, drawn once: no face of its own, none doubled', () => {
  const size = { size: [10, 8] }, room = (id: string, rect: number[]) => ({ id, rect }), exterior = [{ room: 'a', wall: 's', kind: 'door' }];
  for (const [name, rooms, corners] of [['a plain house', [room('a', [0, 0, 10, 8])], 4], ['two rooms side by side', [room('a', [0, 0, 5, 8]), room('b', [5, 0, 10, 8])], 4], ['an L', [room('a', [0, 0, 10, 4]), room('b', [0, 4, 5, 8])], 5]] as const) {
    const L = buildingLayout({ w: 10, d: 8, floors: 1, material: 'brick', plan: { ...size, floors: [{ rooms, exterior }] } } as never), raw = buildingBuffers({ L, params: { quoins: false, chimney: false } as never, presetTrim: undefined, paint: '#884433', seed: 1 }).raw;
    const wall = raw.find((s) => s.k === 'level-0|wall')!, outer = (v: number) => { for (let k = 0; k < (wall.face?.length ?? 0); k += 2) if (v >= wall.face![k] && v < wall.face![k + 1]) return true; return false; }, faces: { x: number; z: [number, number]; n: number }[] = [];
    for (let i = 0; i < wall.p.length; i += 18) { // the quads of the outer face that look along x and are as high as the storey
      const at = (k: number) => [0, 3, 6, 9, 12, 15].map((v) => wall.p[i + v + k]), y = at(1), z = at(2);
      if (Math.abs(wall.n[i]) > 0.99 && outer(i / 3) && Math.max(...y) - Math.min(...y) > 2.7) faces.push({ x: wall.p[i], z: [Math.min(...z), Math.max(...z)], n: Math.sign(wall.n[i]) });
    }
    let past = 0;
    for (const w of L.walls) if (w.exterior && w.axis === 'z') for (const z of [w.a[1], w.b[1]]) for (const f of faces) if (f.n === Math.sign(w.out![0]) && Math.abs(f.x - w.a[0] - f.n * (w.thick / 2)) < 1e-4 && f.z.some((v, k) => Math.abs(v - z - (k ? 1 : -1) * (w.thick / 2)) < 1e-4)) past++;
    assert.equal(past, corners, `${name}: ends drawn round the corner`);
    for (const f of faces) assert.ok(!faces.some((o) => o !== f && o.n === f.n && Math.abs(o.x - f.x) < 1e-4 && o.z[0] < f.z[1] - 1e-4 && o.z[1] > f.z[0] + 1e-4), `${name}: no face over another`);
  }
});
