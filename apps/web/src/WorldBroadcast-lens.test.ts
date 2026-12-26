import assert from 'node:assert/strict';
import { test } from 'node:test';
import { WorldBroadcast, openGroundScene } from './WorldBroadcast.ts';
import * as page from './camera/broadcast-page.ts';
import { headInView, MOVES, onScreen, SlowLens } from './camera/broadcast-moves.ts';
import { speakNow, speakingNow } from './dialogue-speaking.ts';
import type { Vec3 } from './camera/planner/subject.ts';

// #11216: a lens that opens or closes fast while the camera moves bends the picture: with no cut the drawn lens
// changes by at most MOVES.lens degrees a second, and nothing else of Broadcast changes with it.
// (as on the page: its address, and a worker for the map, which stays empty here)
Object.assign(globalThis, { window: globalThis, location: { search: '', pathname: '/', href: 'http://localhost/' }, Worker: class { addEventListener() {} postMessage() {} terminate() {} } });
const ids = ['v2_a_1', 'v2_a_2', 'v2_a_3', 'v2_a_4', 'v2_a_5'], records = Object.fromEntries(ids.map((id) => [id, { id, kind: 'human' }])) as never;
/** Two that talk, two that walk round each other, one that walks off and comes back. */
const at = (i: number, t: number): Vec3 => i < 2 ? [i * 1.6, 0, 0] : i < 4 ? [20 + Math.cos(t * 0.4 + i * 3.1) * 3, 0, 8 + Math.sin(t * 0.4 + i * 3.1) * 3] : [-15 + Math.sin(t / 9) * 11, 0, -6];
type Frame = { t: number; eye: Vec3; look: Vec3; fov: number; path: string; cut: boolean };
async function film(seed: number, aspect: number, limited: boolean, seconds = 240): Promise<Frame[]> {
  const real = performance.now, date = Date.now, out: Frame[] = []; let clock = 1000, stage: page.BroadcastStage | null = null;
  performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
  const b = new WorldBroadcast({ views: () => new Promise(() => {}), load: async () => ({ ...page, BroadcastStage: class extends page.BroadcastStage { constructor(...a: ConstructorParameters<typeof page.BroadcastStage>) { super(...a); stage = this; } } }) }, seed);
  for (let i = 0; !stage && i < 200; i++) await new Promise((r) => setTimeout(r, 5));
  speakingNow.clear(); assert.ok(stage, 'the planner\'s part loaded');
  for (const id of ids) (stage as page.BroadcastStage).follow.world.nodeOf.set(id, id);
  if (!limited) Object.assign(stage, { slow: null });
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

for (const [name, aspect] of [['a wide screen', 16 / 9], ['a phone', 390 / 844]] as const) test(`#11216: on ${name} no lens changes faster than MOVES.lens with no cut, and places and cuts are those without the limit`, async () => {
  for (const seed of [1, 2]) {
    await film(seed, aspect, false, 10); // (not compared: the first film of a seed differs a little from the next ones, with the limit or without)
    const free = await film(seed, aspect, false), slow = await film(seed, aspect, true);
    const fast = (l: Frame[]) => l.filter((f, i) => i && !f.cut && f.path === 'planner' && l[i - 1].path === 'planner' && Math.abs(f.fov - l[i - 1].fov) > MOVES.lens / 30 + 1e-6).map((f) => f.t);
    assert.ok(slow.filter((f) => f.path === 'planner').length > 60 * 30, 'the planner films'); assert.ok(fast(free).length > 30, `without the limit there are fast changes: ${fast(free).length} frames`);
    assert.deepEqual(fast(slow), [], `seed ${seed}`);
    assert.deepEqual(slow.map((f) => [f.eye, f.path, f.cut]), free.map((f) => [f.eye, f.path, f.cut]), `seed ${seed}: the same places and cuts`);
  }
});

test('#11216: the drawn lens: at once on a cut and after a gap, slowly otherwise and on a cut to the same picture; the head stays in; it settles on the lens asked', () => {
  const N = MOVES.lens, eye: Vec3 = [0, 1.5, 0], look: Vec3 = [0, 0.95, 4], lens = new SlowLens(), draw = (t: number, asked: number, cut = false, from = eye, soul?: Vec3) => lens.draw(t, from, look, asked, cut, 16 / 9, soul);
  assert.equal(draw(0, 40).fov, 40, 'the first frame'); assert.equal(draw(1 / 30, 60, true, [3, 1.5, 0]).fov, 60, 'a cut');
  assert.equal(draw(2, 30, false, [3, 1.5, 0]).fov, 30, 'after a second and more not drawn');
  assert.ok(Math.abs(draw(2 + 1 / 30, 50, true, [3, 1.5, 0]).fov - 30) <= N / 30, 'a cut to the same picture');
  lens.reset(); assert.equal(draw(2.1, 50).fov, 50, 'after something else was on screen');
  // opened from 25 to 70 degrees at once, with a Soul whose head only the wide lens holds
  const soul: Vec3 = [0, 0, 1.4]; let was = draw(10, 25, true).fov, speed = 0;
  for (let i = 1; i < 30 * 30; i++) {
    const o = draw(10 + i / 30, 70, false, eye, soul), v = (o.fov - was) * 30;
    assert.ok(v >= -1e-9 && v <= N + 1e-6 && Math.abs(v - speed) <= 4 * N / 30 + 1e-6, `${(i / 30).toFixed(2)} s: ${v.toFixed(2)} degrees a second after ${speed.toFixed(2)}`);
    if (headInView(eye, look, 70, 16 / 9, soul) && o.fov > 32) assert.ok(headInView(eye, o.look, o.fov + 1e-6, 16 / 9, soul), `${(i / 30).toFixed(2)} s: the head is out at ${o.fov.toFixed(0)} degrees`);
    was = o.fov; speed = v;
  }
  assert.equal(was, 70); assert.deepEqual(draw(41, 70, false, eye, soul).look, look, 'and the look is the one asked again');
});

test('#11216: a body of 1.95 m, taller than most, that the camera comes to within 1.7 m of keeps its crown in the picture, and its feet', () => {
  const lens = new SlowLens(), look: Vec3 = [0, 0.95, 0], crown = [0, 1.95, 0], feet = [0, 0, 0]; let turned = 0;
  for (let i = 0; i <= 4 * 30; i++) {
    // (5.2 m to 1.7 m in 2 s while the lens asked opens from 46 to 72 degrees in 1.2 s, as measured on a real page; then back)
    const t = i / 30, z = t < 2 ? 5.2 - 3.5 * (t / 2) : 1.7 + 0.8 * Math.max(0, t - 2.3), asked = 46 + 26 * Math.min(1, t / 1.2), eye: Vec3 = [0, 1.55, z];
    const o = lens.draw(t, eye, look, asked, i === 0, 16 / 9, feet), says = `${t.toFixed(2)} s, ${z.toFixed(1)} m: lens ${o.fov.toFixed(0)}`;
    assert.ok(onScreen(eye, look, asked, 16 / 9, crown, 1) && onScreen(eye, look, asked, 16 / 9, feet, 1), `${says}: the lens asked shows all of it`);
    assert.ok(onScreen(eye, o.look, o.fov, 16 / 9, crown, 1), `${says}: the crown is out`);
    assert.ok(onScreen(eye, o.look, o.fov, 16 / 9, feet, 1), `${says}: the feet are out`);
    turned = Math.max(turned, Math.atan2(o.look[1] - eye[1], z) - Math.atan2(look[1] - eye[1], z));
  }
  assert.ok(turned > 0.02, 'the look was lifted for it');
});
