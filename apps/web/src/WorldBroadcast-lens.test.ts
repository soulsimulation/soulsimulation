import assert from 'node:assert/strict';
import { test } from 'node:test';
import { WorldBroadcast, openGroundScene } from './WorldBroadcast.ts';
import * as page from './camera/broadcast-page.ts';
import { ZOOM } from './camera/broadcast-sequences.ts';
import { speakNow, speakingNow } from './dialogue-speaking.ts';
import type { Vec3 } from './camera/planner/subject.ts';

// #11216: a lens that opens or closes fast while the camera moves bends the picture: the drawn lens
// stands from cut to cut, through the whole of Broadcast (only a wide one a camera brings into a room closes, slowly).
// (as on the page: its address, and a worker for the map, which stays empty here)
Object.assign(globalThis, { window: globalThis, location: { search: '', pathname: '/', href: 'http://localhost/' }, Worker: class { addEventListener() {} postMessage() {} terminate() {} } });
const ids = ['v2_a_1', 'v2_a_2', 'v2_a_3', 'v2_a_4', 'v2_a_5'], records = Object.fromEntries(ids.map((id) => [id, { id, kind: 'human' }])) as never;
/** Two that talk, two that walk round each other, one that walks off and comes back. */
const at = (i: number, t: number): Vec3 => i < 2 ? [i * 1.6, 0, 0] : i < 4 ? [20 + Math.cos(t * 0.4 + i * 3.1) * 3, 0, 8 + Math.sin(t * 0.4 + i * 3.1) * 3] : [-15 + Math.sin(t / 9) * 11, 0, -6];
type Frame = { t: number; eye: Vec3; look: Vec3; fov: number; path: string; cut: boolean };
async function film(seed: number, aspect: number, seconds = 240): Promise<Frame[]> {
  const real = performance.now, date = Date.now, out: Frame[] = []; let clock = 1000, stage: page.BroadcastStage | null = null;
  performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
  const b = new WorldBroadcast({ views: () => new Promise(() => {}), load: async () => ({ ...page, BroadcastStage: class extends page.BroadcastStage { constructor(...a: ConstructorParameters<typeof page.BroadcastStage>) { super(...a); stage = this; } } }) }, seed);
  for (let i = 0; !stage && i < 200; i++) await new Promise((r) => setTimeout(r, 5));
  speakingNow.clear(); assert.ok(stage, 'the planner\'s part loaded');
  for (const id of ids) (stage as page.BroadcastStage).follow.world.nodeOf.set(id, id);
  (b as unknown as { watchEmpty(): void }).watchEmpty = () => {}; // (its frame time is a real page's)
  const scene = openGroundScene([-60, -60, 60, 60]);
  try {
    for (let i = 0; i < seconds * 30; i++) {
      const t = i / 30; clock = 1000 + t;
      if (i % 240 === 120) speakNow(ids[(i / 240 | 0) % 2], { thread: 'x', since: clock * 1000, text: 'hello there, how are you today' } as never);
      const frame = Object.fromEntries(ids.map((id, k) => [id, { p: at(k, t), yaw: 0, activity: k > 1 ? 'walk' : i % 900 > 700 && k ? 'wave' : 'idle' }])) as never;
      const s = b.sample(frame, records, scene, 1000 + i, 1 / 30, aspect, clock, 1 / 30), on = (b as unknown as { framing: { path: string; cut: boolean } | null }).framing;
      if (s?.pose) out.push({ t, eye: s.pose.position as Vec3, look: s.pose.target as Vec3, fov: s.pose.fov, path: on?.path ?? '', cut: !!on?.cut });
    }
  } finally { performance.now = real; Date.now = date; }
  return out;
}

for (const [name, aspect] of [['a wide screen', 16 / 9], ['a phone', 390 / 844]] as const) test(`#11216: on ${name} the drawn lens never changes faster than ZOOM.soft with no cut`, async () => {
  for (const seed of [1, 2]) {
    const l = await film(seed, aspect);
    assert.ok(l.filter((f) => f.path === 'planner').length > 60 * 30, 'the planner films');
    assert.deepEqual(l.filter((f, i) => i && !f.cut && f.path === 'planner' && l[i - 1].path === 'planner' && Math.abs(f.fov - l[i - 1].fov) > ZOOM.soft / 30 + 1e-6).map((f) => f.t), [], `seed ${seed}`);
  }
});
