import assert from 'node:assert/strict';
import test from 'node:test';
import { landBeyond } from './land-beyond.ts';

/** Ground that falls and rises by several metres towards its edge, as Eden's does. */
const hilly = (x: number, z: number) => 12 + 9 * Math.sin(x / 23) + 7 * Math.cos(z / 17) + (Math.abs(x) + Math.abs(z)) / 40;
const triangles = ({ position: p, index }: ReturnType<typeof landBeyond>) => Array.from({ length: index.length / 3 }, (_, t) => [0, 1, 2].map((k) => { const v = index[t * 3 + k] * 3; return [p[v], p[v + 1], p[v + 2]]; }));
/** The height of the highest triangle over a place, seen from above; null: one looks through there. */
function over(list: number[][][], x: number, z: number): number | null {
  let top: number | null = null;
  for (const [a, b, c] of list) {
    const d = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]); if (Math.abs(d) < 1e-9) continue;
    const u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / d, v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / d;
    if (u >= -1e-6 && v >= -1e-6 && u + v <= 1 + 1e-6) { const y = a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]); if (top === null || y > top) top = y; }
  }
  return top;
}

for (const [name, land] of [['a square world', [-512, -512, 512, 512]], ['a small one', [-64, -64, 64, 64]], ['one that has grown to three sides', [-640, -1024, 576, 768]], ['a long one', [-64, -1024, 128, 1024]]] as const) for (const goesOn of [false, true])
  test(`the land beyond meets the land all along its edge, at its heights: ${name}${goesOn ? ', land behind it' : ''}`, () => {
    const [x0, z0, x1, z1] = land, list = triangles(landBeyond(land, hilly, { base: 0, seed: 7, under: 0.5, goesOn })), cx = (x0 + x1) / 2, cz = (z0 + z1) / 2;
    const near = list.filter((t) => t.some(([x, , z]) => x > x0 - 60 && x < x1 + 60 && z > z0 - 60 && z < z1 + 60));
    for (let k = 0; k < 160; k++) { // places along the edge, off the points the strip is made of
      const u = (k + 0.37) / 160 * 4, i = Math.floor(u), t = u - i, [x, z] = [[x1, z0 + (z1 - z0) * t], [x1 + (x0 - x1) * t, z1], [x0, z1 + (z0 - z1) * t], [x0 + (x1 - x0) * t, z0]][i];
      const at = over(near, x, z); assert.ok(at !== null && Math.abs(at - hilly(x, z)) < 0.4, `${x},${z}: ${at} beside the land's ${hilly(x, z)}`);
      // and on outwards nobody looks through it
      for (const out of [0.5, 3, 8, 15, 30]) { const l = Math.hypot(x - cx, z - cz); assert.ok(over(near, x + ((x - cx) / l) * out, z + ((z - cz) / l) * out) !== null, `${out} m outside ${x},${z}`); }
      // under the land: below it, never through it
      const inX = x === x0 ? 1 : x === x1 ? -1 : 0, inZ = z === z0 ? 1 : z === z1 ? -1 : 0, y = over(near, x + inX, z + inZ);
      if (y !== null) assert.ok(y < hilly(x + inX, z + inZ) + 0.4, `under the land at ${x},${z}`);
    }
  });

test('every face of the land beyond looks up', () => {
  for (const goesOn of [false, true]) for (const [a, b, c] of triangles(landBeyond([-640, -1024, 576, 768], hilly, { base: 0, seed: 3, under: 0.5, goesOn }))) {
    const up = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]); assert.ok(up >= -1e-6, `${a} ${b} ${c}: ${up}`);
  }
});
