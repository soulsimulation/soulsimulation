// The indoor camera's code is a file of its own and comes after the camera that uses it (interior-load.ts).
import assert from 'node:assert/strict';
import { test } from 'node:test';
import * as THREE from 'three';
import { loadIndoors } from './interior-load.ts';
import { INTERIOR } from './interior-numbers.ts';
import type { MapNode } from './space-map/inputs.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { Vec3 } from './planner/subject.ts';

const g = globalThis as unknown as Record<string, unknown>;
g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} };
g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
g.window ??= globalThis;
const { BroadcastStage, sequences } = await import('./broadcast-page.ts');

const node = (id: string, kind: string, x: number, z: number, extra: Partial<MapNode> = {}): MapNode => ({ id, kind, parent: null, slot: null, pos: [x * 1e6, 0, z * 1e6], rot: [2 ** 30, 0, 0, 0], ...extra });
const wall = (id: string, x: number, z: number, hx: number, hz: number) => node(id, 'eden:wall', x, z, { solids: [[0, 0, hx * 1000, hz * 1000, 0, 0, 2600, 1, 0]] });
/** A walled room 6 by 5 metres from (0, 0), its door in the west wall. */
const room = new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', 0, 0),
  node('r', 'eden:room', 0, 0, { outline: [[0, 0], [6000, 0], [6000, 5000], [0, 5000]], fields: { 9: 2600 } }),
  node('doors', 'eden:house', 0, 0, { doorways: [[0, 1500, 90000, 1000, 2100]] }),
  wall('n', 3, -0.1, 3.2, 0.1), wall('s', 3, 5.1, 3.2, 0.1), wall('e', 6.1, 2.5, 0.1, 2.7), wall('w1', -0.1, 0.5, 0.1, 0.5), wall('w2', -0.1, 3.5, 0.1, 1.5)], removed: [] } })!;

test('code that did not come is tried twice, and asked for again by the next camera', async () => {
  let asked = 0;
  // (the wait before the second try holds no process open: retry-import.ts)
  const open = setInterval(() => {}, 1000);
  try { assert.equal(await loadIndoors(() => { asked++; return Promise.reject(new Error('no net')); }), null); } finally { clearInterval(open); }
  assert.equal(asked, 2);
});

test('a room is filmed before the indoor camera is here, and from its own places, with all Broadcast told it, once it is', async () => {
  let come!: () => void; const wait = new Promise<void>((r) => { come = r; });
  const code = loadIndoors(() => wait.then(() => import('./interior.ts'))), told = await sequences(1);
  const stage = new BroadcastStage(1, told), roots = [new THREE.Group()]; stage.follow.world.space.map.apply(room);
  let eye: Vec3 = [-8, 3, 6], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity, frame = 0;
  const film = (seconds: number) => {
    const seen: { shot: string; fov: number; inside: boolean }[] = [];
    for (const end = frame + seconds * 30; frame < end; frame++) {
      const t = frame / 30, out = stage.shot({ key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities: { a: { p: [3, 0, 2.5], yaw: 0, activity: 'idle' } }, chunks: [], tick: frame, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 2, roots }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) continue;
      const p = out.pose; if (p.cut) cutAt = t; eye = p.eye; look = p.look;
      assert.ok([...p.eye, ...p.look, p.fov].every(Number.isFinite), `a picture at ${t} s`);
      seen.push({ shot: p.shot, fov: p.fov, inside: p.eye[0] > 0 && p.eye[0] < 6 && p.eye[2] > 0 && p.eye[2] < 5 && p.eye[1] < 2.6 });
    }
    return seen;
  };
  const before = film(4);
  assert.equal(stage.follow.interior, null); assert.ok(before.length > 0, 'filmed without it'); assert.ok(before.every((s) => !s.shot.startsWith('room')));
  come(); await code; await 0;
  const it = stage.follow.interior!; assert.ok(it, 'here'); assert.equal(it.sides, told.sides); assert.equal(it.plans.lately, told.places);
  const after = film(20), last = after.at(-1)!;
  assert.ok(last.shot.startsWith('room') && last.inside && last.fov <= INTERIOR.direct.fov + 1e-6, JSON.stringify(last));
  // and the next camera has it at once
  assert.ok(new BroadcastStage(2, told).follow.interior);
});
