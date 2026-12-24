// The nearest place on a road (#10191): the same, number for number, as measuring against every piece of its line.
import assert from 'node:assert/strict';
import test from 'node:test';
import { line, type Line } from './l3-path.ts';
import { nearestOn } from './roads.mesh.ts';

function plain(L: Line, x: number, z: number) {
  let best = Infinity, bq = 0;
  for (let i = 1; i < L.c.length; i++) {
    const a = L.c[i - 1], b = L.c[i], vx = b[0] - a[0], vz = b[1] - a[1], n = vx * vx + vz * vz; let t = n ? ((x - a[0]) * vx + (z - a[1]) * vz) / n : 0; t = t < 0 ? 0 : t > 1 ? 1 : t;
    const d = Math.hypot(x - a[0] - vx * t, z - a[1] - vz * t); if (d < best) { best = d; bq = L.s[i - 1] + (L.s[i] - L.s[i - 1]) * t; }
  }
  return { d: best, q: bq };
}
let seed = 11; const rnd = () => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return seed / 4294967296; };
const LINES: Record<string, [number, number][]> = {
  'one piece': [[0, 0], [40, 3]],
  'as many pieces as a run, and one more': Array.from({ length: 18 }, (_, i) => [i * 5, 0]),
  'a ring that ends where it begins': Array.from({ length: 65 }, (_, i) => [Math.cos(i / 32 * Math.PI) * 50, Math.sin(i / 32 * Math.PI) * 50]),
  'there and back over itself': [...Array.from({ length: 40 }, (_, i) => [i * 4, 0] as [number, number]), ...Array.from({ length: 40 }, (_, i) => [(39 - i) * 4, 0] as [number, number])],
  'a long winding one': (() => { let x = 0, z = 0, a = 0; return Array.from({ length: 700 }, () => { a += (rnd() - 0.5) * 0.7; return [x += Math.cos(a) * 3, z += Math.sin(a) * 3] as [number, number]; }); })(),
};
test('the nearest place on a line, and which one where two are as near', () => {
  for (const [name, c] of Object.entries(LINES)) {
    const L = line(c), [mx, mz] = c[c.length >> 1], at = (x: number, z: number) => { const a = plain(L, x, z), b = nearestOn(L, x, z); assert.ok(Object.is(a.d, b.d) && Object.is(a.q, b.q), `${name} at ${x}, ${z}: ${JSON.stringify(a)}, now ${JSON.stringify(b)}`); };
    for (const [x, z] of c) at(x, z);                                                                      // on its points
    at(0, 0); for (let i = 0; i < 1500; i++) { const r = [8, 80, 900][i % 3]; at(mx + (rnd() - 0.5) * r, mz + (rnd() - 0.5) * r); }  // near and far; the ring's middle
  }
});
