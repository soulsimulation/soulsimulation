// The corners of a building/1 house are closed (node --test apps/web/src/gen-mesh/building-corner.test.ts). A wall along x closes the
// corner by reaching past the wall across; its end was not drawn, so an 11 cm slit beside every corner showed the rooms from the side.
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

test('the end is the wall\'s own outer face, once, and nothing else lies in its plane beside it', () => {
  const size = { size: [10, 8] }, room = (id: string, rect: number[]) => ({ id, rect }), exterior = [{ room: 'a', wall: 's', kind: 'door' }];
  for (const [name, rooms, corners] of [['a plain house', [room('a', [0, 0, 10, 8])], 4], ['two rooms side by side', [room('a', [0, 0, 5, 8]), room('b', [5, 0, 10, 8])], 4], ['an L', [room('a', [0, 0, 10, 4]), room('b', [0, 4, 5, 8])], 5]] as const) {
    const L = buildingLayout({ w: 10, d: 8, floors: 1, material: 'brick', plan: { ...size, floors: [{ rooms, exterior }] } } as never), raw = buildingBuffers({ L, params: { quoins: false, chimney: false } as never, presetTrim: undefined, paint: '#884433', seed: 1 }).raw;
    const wall = raw.find((s) => s.k === 'level-0|wall')!, outer = (v: number) => { for (let k = 0; k < (wall.face?.length ?? 0); k += 2) if (v >= wall.face![k] && v < wall.face![k + 1]) return true; return false; }, boxes: { x: number; z: [number, number]; n: number; out: boolean }[] = [];
    for (let i = 0; i < wall.p.length; i += 9) { // upright triangles facing along x, by the plane they lie in
      const n = wall.n[i], y = [1, 4, 7].map((k) => wall.p[i + k]), z = [2, 5, 8].map((k) => wall.p[i + k]);
      if (Math.abs(n) > 0.99 && Math.max(...y) - Math.min(...y) > 2.7) boxes.push({ x: wall.p[i], z: [Math.min(...z), Math.max(...z)], n: Math.sign(n), out: outer(i / 3) });
    }
    const ends = boxes.filter((b) => Math.abs(b.z[1] - b.z[0] - L.t / 2) < 1e-4);
    assert.equal(ends.length, corners * 2, `${name}: two triangles a corner`); assert.ok(ends.every((b) => b.out), `${name}: part of the outer face`);
    for (const e of ends) assert.ok(!boxes.some((b) => !ends.includes(b) && b.n === e.n && Math.abs(b.x - e.x) < 1e-4 && b.z[0] < e.z[1] - 1e-4 && b.z[1] > e.z[0] + 1e-4), `${name}: no face over it`);
  }
});
