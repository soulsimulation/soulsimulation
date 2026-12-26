// #10877: the sky's fixed shapes are worked out here and no longer filtered on the card. Held against the sums they stand for.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { duskShare, HEIGHTS, skyShapes, skyShares } from './environment/sky-light.ts';

/** The shapes in a direction as the map held them that three filtered: at 128 heights, evenly mixed between two. */
const rows = Array.from({ length: HEIGHTS }, (_, i) => { const h = Math.sin(((i + 0.5) / HEIGHTS - 0.5) * Math.PI); return [...skyShares(h), duskShare(0, h, 1) / 0.2]; });
function drawn(x: number, y: number, z: number): number[] {
  const at = Math.min(Math.max((Math.asin(Math.min(1, Math.max(-1, y))) / Math.PI + 0.5) * HEIGHTS - 0.5, 0), HEIGHTS - 1), j = Math.min(Math.floor(at), HEIGHTS - 2), a = rows[j], b = rows[j + 1], side = Math.max(x / (Math.hypot(x, z) || 1), 0);
  return a.map((v, i) => (v + (b[i] - v) * (at - j)) * (i < 3 ? 1 : 0.2 + 0.8 * side * side));
}
/** What three's filter stands for: every direction of the half sphere around the normal, weighted by GGX seen along it, times the cosine. */
function whole(e: number, round: number, alpha: number): number[] {
  const a2 = alpha * alpha, n = [Math.cos(e) * Math.cos(round), Math.sin(e), Math.cos(e) * Math.sin(round)], sum = [0, 0, 0, 0]; let all = 0;
  const up = Math.abs(n[1]) < 0.9 ? [0, 1, 0] : [1, 0, 0], cross = (a: number[], b: number[]) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const t = cross(up, n), l = Math.hypot(...t), u = t.map((x) => x / l), v = cross(n, u), RINGS = 200, SIDES = 72;
  for (let i = 0; i < RINGS; i++) { // finer towards the normal, where a sharp lobe is
    const s = (i + 0.5) / RINGS, off = s * s * Math.PI / 2, cos = Math.cos(off), sin = Math.sin(off), k = cos / (1 + a2 + (a2 - 1) * cos) ** 2 * sin * s;
    for (let j = 0; j < SIDES; j++) { const p = (j + 0.5) / SIDES * 2 * Math.PI, d = n.map((x, q) => x * cos + (u[q] * Math.cos(p) + v[q] * Math.sin(p)) * sin); const c = drawn(d[0], d[1], d[2]); for (let q = 0; q < 4; q++) sum[q] += c[q] * k; all += k; }
  }
  return sum.map((x) => x / all);
}
const shapes = skyShapes(), numbers = shapes.length / 5 / HEIGHTS;
/** As the one program reads the table. */
function read(level: number, j: number, round: number): number[] {
  const a = [...shapes.subarray((level * HEIGHTS + j) * numbers, (level * HEIGHTS + j + 1) * numbers)]; return [a[0], a[1], a[2], [0, 1, 2, 3, 5].reduce((s, m, i) => s + a[3 + i] * Math.cos(m * round), 0)];
}
const rough = (lod: number) => (1 - Math.sqrt(1 - lod / 5)) ** 2, ROUNDS = [0, 1, Math.PI / 2, 2.2, Math.PI];

void test('the sky\'s shapes at every roughness are what the filter makes of them, all around the horizon', () => {
  for (const [level, lods] of [[1, [[1, 0.75], [2, 0.25]]], [2, [[2, 0.5], [3, 0.5]]], [3, [[3, 0.25], [4, 0.75]]], [4, [[5, 1]]]] as const) for (const j of [3, 30, 58, 63, 64, 66, 70, 90, 124]) {
    const e = ((j + 0.5) / HEIGHTS - 0.5) * Math.PI; for (const round of ROUNDS) {
      const want = [0, 0, 0, 0]; for (const [lod, k] of lods) whole(e, round, rough(lod)).forEach((x, i) => { want[i] += k * x; }); const got = read(level, j, round);
      got.forEach((x, i) => assert.ok(Math.abs(x - want[i]) < 0.006, `level ${level}, height ${j}, ${round.toFixed(1)} round, number ${i}: ${x.toFixed(4)} for ${want[i].toFixed(4)}`));
    }
  }
});

void test('without roughness they are the drawn shapes themselves; and the three shares are always the whole sky', () => {
  for (let j = 0; j < HEIGHTS; j++) {
    const e = ((j + 0.5) / HEIGHTS - 0.5) * Math.PI; for (const round of ROUNDS) { const want = [...skyShares(Math.sin(e)), duskShare(Math.cos(e) * Math.cos(round), Math.sin(e), Math.cos(e) * Math.sin(round))]; read(0, j, round).forEach((x, i) => assert.ok(Math.abs(x - want[i]) < 0.008, `${j} ${round} ${i}: ${x} for ${want[i]}`)); }
    for (let level = 0; level < 5; level++) { const [a, b, c] = read(level, j, 0); assert.ok(Math.abs(a + b + c - 1) < 1e-4); }
  }
});
