import assert from 'node:assert/strict';
import test from 'node:test';
import type { State } from '../looks.ts';
import { alive } from './alive.ts';
import { RIG } from './shape.ts';
import { Walk } from './walk.ts';

const SEEDS = [1, 7, 23, 404, 90210], T = 1_800_000;
const stands = (t: number, doing = 'stands'): State => ({ t, x: 1200, y: 0, z: -800, heading: 40000, speed: 0, went: 0, doing, sees: doing === 'waits' ? 60000 : null });

test('the same moment looks the same, at whatever time and pace the pictures began', () => {
  for (const seed of SEEDS) {
    const at = (from: number, fps: number) => { const w = new Walk(RIG, seed, 1); let pose: number[][] = []; for (let i = 0, n = Math.round((T - from) / 1000 * fps); i <= n; i++) pose = w.step({ ...stands(from + i * 1000 / fps), fresh: i === 0 }, i ? 1 / fps : 0, stands); return pose.flat(); };
    const a = at(T - 4000, 60); for (const b of [at(T - 9000, 30), at(T - 1000, 24), at(T, 30)]) a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) < 1e-6, `${v} is not ${b[i]}`));
  }
});

test('its feet stay where they are, no leg is drawn out, and it is calm', () => {
  for (const seed of SEEDS) for (const size of [1, 0.7]) for (const doing of ['stands', 'looks', 'waits']) {
    const w = new Walk(RIG, seed, size), at = (t: number) => stands(t, doing); let feet: number[][] | null = null, last: number[] | null = null;
    for (let i = 0; i < 60 * 60; i++) {
      const pose = w.step({ ...at(T + i * 1000 / 60), fresh: i === 0 }, i ? 1 / 60 : 0, at), now = w.feet.map((f) => [...f.at]); feet ??= now;
      assert.deepEqual(now, feet); assert.ok(w.feet.every((f) => !f.up)); assert.ok(w.stretch < 0.985, `a leg of ${w.stretch}`); assert.ok(pose.every((m) => m.every(Number.isFinite)));
      const body = pose[1].slice(12, 15); if (last) assert.ok(Math.hypot(...body.map((v, k) => v - last![k])) * 60 < 0.1, 'the body goes over without haste'); last = body;
    }
  }
});

test('within ten minutes it does all it can, and no two do it together', () => {
  const all = SEEDS.map((seed) => Array.from({ length: 6000 }, (_, i) => alive(seed, T / 1000 + i / 10)));
  all.forEach((list, k) => {
    const head = (n: number) => list.map((a) => a.head[n]), range = (v: number[]) => Math.max(...v) - Math.min(...v);
    assert.ok(range(head(0)) > 0.7, `${SEEDS[k]} looks about ${range(head(0))}`); assert.ok(Math.min(...head(1)) < -0.55, `${SEEDS[k]} looks up`); assert.ok(range(head(2)) > 0.3, `${SEEDS[k]} tilts its head`);
    assert.ok(range(list.map((a) => a.body[0])) > 0.012, `${SEEDS[k]} shifts its weight`); assert.ok(Math.max(...list.map((a) => a.body[5])) > 0.045, `${SEEDS[k]} shakes its shell`);
    assert.ok(list.every((a) => Math.abs(a.head[0]) < 0.7 && a.head[1] > -0.9 && Math.abs(a.head[2]) < 0.45 && a.feelers.every((v) => Math.abs(v) <= 0.4)));
  });
  const like = (a: number[], b: number[]) => { const m = (v: number[]) => v.reduce((s, x) => s + x, 0) / v.length, p = m(a), q = m(b); let s = 0, u = 0, v = 0; a.forEach((x, i) => { s += (x - p) * (b[i] - q); u += (x - p) ** 2; v += (b[i] - q) ** 2; }); return s / Math.sqrt(u * v); };
  for (let a = 0; a < all.length; a++) for (let b = 0; b < a; b++) for (const n of [0, 1]) assert.ok(Math.abs(like(all[a].map((v) => v.head[n]), all[b].map((v) => v.head[n]))) < 0.45, `${SEEDS[a]} and ${SEEDS[b]} in step`);
});
