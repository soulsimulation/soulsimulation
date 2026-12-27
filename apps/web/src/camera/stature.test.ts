// #11381: Broadcast frames a Soul as it sits or lies, not as if it stood: head and body in every picture.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { Vec3 } from './planner/subject.ts';
import { onScreen } from './broadcast-moves.ts';

/** The page's stage, in a test. */
const page = () => {
  const g = globalThis as unknown as Record<string, unknown>;
  g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} };
  g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
  g.window ??= globalThis;
  return import('./broadcast-page.ts');
};
/** Where a drawn body reaches: metres before the point where it is, beside it and up. The first two: its head and its chest. */
type Figure = readonly (readonly [number, number, number])[];
const ASLEEP: Figure = [[0.1, 0, 0.85], [0, 0, 0.45], [0.45, 0, 0.05], [-0.35, 0, 0.05]], SEATED: Figure = [[0, 0, 1.38], [0, 0, 0.95], [0.5, 0, 0.05], [-0.2, 0, 0.45]],
  LYING: Figure = [[-0.85, 0, 0.7], [-0.4, 0, 0.7], [0.85, 0, 0.6], [0, 0, 0.45]], STANDING: Figure = [[0, 0, 1.75], [0, 0, 1.2], [0, 0, 0.05]];
type Doing = { activity: string; state?: Record<string, unknown>; figure: Figure };
const CASES: Record<string, Doing> = {
  'asleep on the ground': { activity: 'sleep', figure: ASLEEP },
  'on a chair': { activity: 'sit', state: { baseActivity: 'sit', seatHeight: 0.45 }, figure: SEATED },
  'eating on a chair': { activity: 'eat', state: { baseActivity: 'sit', seatHeight: 0.45 }, figure: SEATED },
  'lying on a bed': { activity: 'lie', state: { seatHeight: 0.45 }, figure: LYING },
};
const FPS = 30;
type Seen = { t: number; eye: Vec3; look: Vec3; fov: number; cut: boolean; close: boolean };
/** One Soul in the open, filmed for `secs`; `doing` at a time. */
async function film(doing: (t: number) => Doing, aspect: number, seed: number, secs: number, each: (s: Seen, at: (q: readonly [number, number, number]) => Vec3) => void): Promise<number> {
  const { BroadcastStage, sequences } = await page(), stage = new BroadcastStage(seed, await sequences(seed)), yaw = seed * 1.3;
  let eye: Vec3 = [Math.cos(seed) * 14, 2, Math.sin(seed) * 14], look: Vec3 = [0, 1, 0], shown = 45, cutAt = -Infinity, n = 0, close = false;
  const at = ([f, s, u]: readonly [number, number, number]): Vec3 => [Math.cos(yaw) * f - Math.sin(yaw) * s, u, Math.sin(yaw) * f + Math.cos(yaw) * s];
  for (let i = 0; i < secs * FPS; i++) {
    const t = i / FPS, d = doing(t), out = stage.shot({ key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities: { a: { p: [0, 0, 0], yaw, activity: d.activity, state: d.state ?? {} } } as never, chunks: [], tick: Math.floor(t * 20), dt: 1 / FPS, step: 1 / FPS, fov: 45, shown, aspect, roots: [] }, eye, look, t, cutAt, () => true);
    if (!out || out === 'reject' || 'round' in out) continue;
    // (a shot is a close until the next cut, whatever beat goes on in it)
    n++; const p = out.pose; if (p.cut) { cutAt = t; close = out.scale === 'C'; }
    each({ t, eye: p.eye, look: p.look, fov: p.fov, cut: p.cut, close }, at); eye = p.eye; look = p.look; shown = p.fov;
  }
  return n;
}

for (const [what, doing] of Object.entries(CASES)) test(`a Soul ${what}: head and body in every picture of two minutes, wide and upright, and never from behind`, async () => {
  const bad: string[] = [];
  for (const aspect of [16 / 9, 0.46]) for (let seed = 1; seed <= 6; seed++) {
    let out = 0, behind = 0, small = 0, worst = '';
    const n = await film(() => doing, aspect, seed, 120, (s, at) => {
      const seen = (q: readonly [number, number, number]) => onScreen(s.eye, s.look, s.fov, aspect, at(q), 0.97), parts = s.close ? doing.figure.slice(0, 2) : doing.figure;
      if (!parts.every(seen)) { out += 1 / FPS; worst ||= `${s.t.toFixed(1)} s${s.close ? ', a close' : ''}: from ${s.eye.map((x) => x.toFixed(1))} to ${s.look.map((x) => x.toFixed(2))}, ${s.fov.toFixed(0)} degrees`; }
      const f = at([1, 0, 0]), l = Math.hypot(s.eye[0], s.eye[2]); if ((f[0] * s.eye[0] + f[2] * s.eye[2]) / l < Math.cos((110 * Math.PI) / 180)) behind += 1 / FPS;
      if (Math.max(...doing.figure.map((q) => q[2])) / (2 * Math.hypot(...s.eye) * Math.tan((s.fov * Math.PI) / 360)) < 0.05) small += 1 / FPS;
    });
    if (n < 100 * FPS) bad.push(`${aspect.toFixed(2)}, seed ${seed}: filmed ${(n / FPS).toFixed(0)} s`);
    if (out > 0.05) bad.push(`${aspect.toFixed(2)}, seed ${seed}: ${out.toFixed(1)} s not whole (${worst})`);
    if (behind > 0.05) bad.push(`${aspect.toFixed(2)}, seed ${seed}: ${behind.toFixed(1)} s from behind`);
    if (small > 0.05) bad.push(`${aspect.toFixed(2)}, seed ${seed}: ${small.toFixed(1)} s tiny`);
  }
  assert.deepEqual(bad, []);
});

test('a Soul that sits down, lies down or gets up during a shot: the picture follows softly, and the lens stands', async () => {
  const bad: string[] = [], stand: Doing = { activity: 'idle', figure: STANDING };
  for (const [what, low] of Object.entries(CASES)) for (let seed = 1; seed <= 6; seed++) {
    let last: Seen | null = null;
    await film((t) => (t % 40 < 20 ? stand : low), 16 / 9, seed, 80, (s) => {
      if (last && !s.cut) {
        const u = last.look.map((x, k) => x - last!.eye[k]), v = s.look.map((x, k) => x - s.eye[k]), a = (Math.acos(Math.min(1, u.reduce((q, x, k) => q + x * v[k], 0) / (Math.hypot(...u) * Math.hypot(...v)))) * 180) / Math.PI;
        if (a > 1.2) bad.push(`${what}, seed ${seed}, ${s.t.toFixed(2)} s: ${a.toFixed(1)} degrees in one picture`);
        if (Math.abs(s.fov - last.fov) > 1e-6) bad.push(`${what}, seed ${seed}, ${s.t.toFixed(2)} s: the lens goes from ${last.fov.toFixed(1)} to ${s.fov.toFixed(1)}`);
      }
      last = s;
    });
  }
  assert.deepEqual(bad.slice(0, 12), []);
});
