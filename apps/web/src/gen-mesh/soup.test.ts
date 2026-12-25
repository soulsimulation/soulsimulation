// drapeArea (#10191): the same triangles, number for number, as the plain routine it replaced, over awkward outlines.
import assert from 'node:assert/strict';
import test from 'node:test';
import type { MeshStandardMaterial } from 'three';
import { Soup, distEdge, drapeArea, drapeAreaSteps, hf, inPoly, soupMesh, type RGB, type V3 } from './soup.ts';

type Outline = [number, number][];
/** The routine as it was: every cell of the bounding box, every point against the whole outline. */
function plain(s: Soup, poly: Outline, cell: number, sample: (x: number, z: number) => number, lift: number, color: (x: number, z: number, edge: number) => RGB) {
  const clip = (x0: number, z0: number, x1: number, z1: number): Outline => {
    let out = poly;
    const edges: [(p: [number, number]) => boolean, (a: [number, number], b: [number, number]) => [number, number]][] = [
      [(p) => p[0] >= x0, (a, b) => { const t = (x0 - a[0]) / (b[0] - a[0]); return [x0, a[1] + (b[1] - a[1]) * t]; }],
      [(p) => p[0] <= x1, (a, b) => { const t = (x1 - a[0]) / (b[0] - a[0]); return [x1, a[1] + (b[1] - a[1]) * t]; }],
      [(p) => p[1] >= z0, (a, b) => { const t = (z0 - a[1]) / (b[1] - a[1]); return [a[0] + (b[0] - a[0]) * t, z0]; }],
      [(p) => p[1] <= z1, (a, b) => { const t = (z1 - a[1]) / (b[1] - a[1]); return [a[0] + (b[0] - a[0]) * t, z1]; }],
    ];
    for (const [inside, cut] of edges) {
      const inp = out; out = [];
      for (let i = 0; i < inp.length; i++) {
        const cur = inp[i], prev = inp[(i + inp.length - 1) % inp.length];
        if (inside(cur)) { if (!inside(prev)) out.push(cut(prev, cur)); out.push(cur); } else if (inside(prev)) out.push(cut(prev, cur));
      }
      if (!out.length) return out;
    }
    return out;
  };
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  for (const [x, z] of poly) { x0 = Math.min(x0, x); z0 = Math.min(z0, z); x1 = Math.max(x1, x); z1 = Math.max(z1, z); }
  const V = (x: number, z: number): V3 => [x, sample(x, z) + lift, z], C = (x: number, z: number) => color(x, z, distEdge(x, z, poly));
  for (let gz = Math.floor(z0 / cell) * cell; gz < z1; gz += cell) for (let gx = Math.floor(x0 / cell) * cell; gx < x1; gx += cell) {
    const corners: Outline = [[gx, gz], [gx + cell, gz], [gx + cell, gz + cell], [gx, gz + cell]];
    if (corners.every(([x, z]) => inPoly(x, z, poly)) && distEdge(gx + cell / 2, gz + cell / 2, poly) > cell * 0.72) { s.topQuad(V(gx, gz), V(gx, gz + cell), V(gx + cell, gz + cell), V(gx + cell, gz), [C(gx, gz), C(gx, gz + cell), C(gx + cell, gz + cell), C(gx + cell, gz)]); continue; }
    const piece = clip(gx, gz, gx + cell, gz + cell); if (piece.length < 3) continue;
    for (let k = 1; k < piece.length - 1; k++) {
      const a = piece[0], b = piece[k], c = piece[k + 1], A = V(a[0], a[1]), B = V(b[0], b[1]), Cc = V(c[0], c[1]);
      const ny = (B[2] - A[2]) * (Cc[0] - A[0]) - (B[0] - A[0]) * (Cc[2] - A[2]);
      if (ny >= 0) s.tri(A, B, Cc, [C(a[0], a[1]), C(b[0], b[1]), C(c[0], c[1])]); else s.tri(A, Cc, B, [C(a[0], a[1]), C(c[0], c[1]), C(b[0], b[1])]);
    }
  }
}
const hills = (x: number, z: number) => Math.sin(x * 0.13) * 1.7 + Math.cos(z * 0.21) * 0.9;
const paint = (x: number, z: number, d: number): RGB => [hf(x, z), d < 4 ? d / 4 : 1, Math.min(1, d / 40)];
function same(name: string, poly: Outline, cell: number) {
  const a = new Soup(), b = new Soup(); plain(a, poly, cell, hills, 0.02, paint); drapeArea(b, poly, cell, hills, 0.02, paint);
  for (const k of ['pos', 'nor', 'col'] as const) {
    assert.equal(b[k].length, a[k].length, `${name}, ${cell} m: how many`);
    const at = a[k].findIndex((v, i) => !Object.is(v, b[k][i])); assert.equal(at, -1, `${name}, ${cell} m: ${k}[${at}] was ${a[k][at]}, is ${b[k][at]}`);
  }
  return a.tris;
}
let seed = 7; const rnd = () => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return seed / 4294967296; };
/** An outline round (cx, cz) with uneven edges: `rough` 0 a circle, 1 a star. */
const uneven = (cx: number, cz: number, r: number, n: number, rough: number, flat = 1): Outline => Array.from({ length: n }, (_, i) => { const a = i / n * Math.PI * 2, k = r * (1 - rough * rnd()); return [cx + Math.cos(a) * k, cz + Math.sin(a) * k * flat]; });

const SHAPES: Record<string, Outline> = {
  'corners on grid points': [[0, 0], [30, 0], [30, 18], [0, 18]],
  'the same, the other way round': [[0, 18], [30, 18], [30, 0], [0, 0]],
  'a point on a cell\'s edge': [[-7.5, 3.2], [6, -4.5], [13.5, 9.1], [2.25, 12]],
  'smaller than one cell': [[0.2, 0.3], [0.9, 0.4], [0.5, 1.1]],
  'thinner than a cell': [[-20, 0.4], [25, 0.6], [25, 1], [-20, 0.7]],
  'a C round an empty middle': [[0, 0], [40, 0], [40, 9], [9, 9], [9, 31], [40, 31], [40, 40], [0, 40]],
  'a hook that closes nearly all round': [[0, 0], [40, 0], [40, 40], [16, 40], [16, 31], [31, 31], [31, 9], [9, 9], [9, 40], [0, 40]],
  'a hole, cut in along one line': [[0, 0], [36, 0], [36, 36], [0, 36], [0, 18], [12, 18], [12, 24], [24, 24], [24, 12], [12, 12], [12, 18], [0, 18]],
  'an outline that touches itself': [[0, 0], [12, 12], [24, 0], [24, 24], [12, 12], [0, 24]],
  'an outline that crosses itself': [[0, 0], [30, 21], [30, 0], [0, 21]],
  'a point given twice': [[0, 0], [21, 2], [21, 2], [18, 20], [3, 17]],
  'no area': [[0, 0], [10, 0], [20, 0]],
};
test('awkward outlines: the same triangles, number for number', () => { for (const [name, poly] of Object.entries(SHAPES)) for (const cell of [1, 1.5, 2]) same(name, poly, cell); });
test('uneven outlines, small and long: the same triangles, number for number', () => {
  let tris = 0;
  for (let i = 0; i < 20; i++) tris += same(`uneven ${i}`, uneven(rnd() * 90 - 45, rnd() * 90 - 45, 8 + rnd() * 50, 3 + Math.floor(rnd() * 60), rnd(), 0.2 + rnd()), [1, 1.5, 2][i % 3]);
  assert.ok(tris > 10_000, `${tris} triangles compared`);
});
test('a long strip asks for the ground once a grid point, not once a cell, and never far outside it', () => {
  const strip: Outline = []; for (let i = 0; i <= 60; i++) strip.push([i * 10, Math.sin(i / 9) * 180]); for (let i = 60; i >= 0; i--) strip.push([i * 10, Math.sin(i / 9) * 180 + 12]);
  let asked = 0; const s = new Soup(); drapeArea(s, strip, 1.5, (x, z) => { asked++; return hills(x, z); }, 0.02, paint);
  assert.ok(asked < s.tris * 2.2, `${asked} for ${s.tris} triangles`);
  let steps = 0; for (const _ of drapeAreaSteps(new Soup(), strip, 1.5, hills, 0.02, paint)) steps++;
  assert.ok(steps > 200, `${steps} steps: still a row at a time`);
});

test('a large mesh keeps equal corners once, and its triangles are the same, bit for bit', () => {
  // flat in the west, hilly in the east; 300 by 400 m at 1 m: 720,000 corners
  const height = (x: number, z: number) => (x < 0 ? 2 : 2 + Math.sin(x / 9) * Math.cos(z / 7)), colour = (x: number, z: number): RGB => [0.5 + hf(x, z) * 0.1, 0.4, x < -100 ? -0 : 0];
  const area: Outline = [[-150, -200], [150, -190], [149, 200], [-150, 200]], small: Outline = [[-60, -60], [60, -60], [60, 60], [-60, 60]];
  const make = (poly: Outline, whole: boolean) => { const s = new Soup(); if (whole) s.settle = () => {}; drapeArea(s, poly, 1, height, 0.02, colour); return { s, g: s.geometry() }; };
  const { s, g } = make(area, false), old = make(area, true), index = g.index!; assert.ok(index); assert.equal(old.g.index, null); assert.equal(make(small, false).g.index, null, 'a smaller mesh is as it was');
  assert.equal(index.count, old.g.attributes.position.count); assert.equal(s.tris, old.s.tris); assert.ok(g.attributes.position.count < index.count * 0.6, `${g.attributes.position.count} of ${index.count} corners`);
  for (const name of ['position', 'normal', 'color']) {
    const a = new Uint32Array(g.attributes[name].array.buffer), b = new Uint32Array(old.g.attributes[name].array.buffer); let other = 0;
    for (let i = 0; i < index.count; i++) for (let k = 0; k < 3; k++) if (a[index.array[i] * 3 + k] !== b[i * 3 + k]) other++;
    assert.equal(other, 0, name);
  }
  assert.deepEqual(g.boundingBox, old.g.boundingBox); assert.equal(soupMesh(s, 'large')!.userData.keepDetail, true);
});
test('shared corners: what shares a place but not its normal or colour stays apart, so no edge goes soft', () => {
  const red: RGB = [1, 0, 0], grey: RGB = [0.5, 0.5, 0.5], a: V3 = [0, 0, 0], b: V3 = [0, 0, 1], c: V3 = [1, 0, 1], d: V3 = [1, 0, 0];
  const s = new Soup(), corners = () => s.geometry().attributes.position.count; for (let i = 0; i < 34_000; i++) s.tri(a, b, c, grey);
  assert.equal(corners(), 3, 'the same triangle over and over');
  s.tri(a, c, d, grey); assert.equal(corners(), 4, 'a flat neighbour of the same colour shares its two');
  s.tri(a, c, d, red); assert.equal(corners(), 7, 'another colour: three of its own');
  s.tri(a, c, [1, -1, 0], grey); assert.equal(corners(), 10, 'another slope: three of its own'); assert.equal(s.geometry().index!.count, 34_003 * 3);
  assert.throws(() => new Soup().add(s), /shared already/, 'its corners are no longer in the lists that `add` copies');
});
test('ground of facets (#10581): the same triangles in the same colours from a fifth of the corners, small or large', () => {
  const lay = (poly: Outline, facets: boolean, cell: number, far?: { cells: number; edge: number }) => { let asked = 0; const s = new Soup(facets); s.settle = facets ? s.settle : () => {}; for (const _ of drapeAreaSteps(s, poly, cell, (x, z) => { asked++; return hills(x, z); }, 0.02, paint, far)); return { s, g: s.geometry(), asked }; };
  const wide: Outline = [[-120, -90], [140, -100], [130, 110], [-60, 150], [-140, 20]];
  for (const [name, poly] of [...Object.entries(SHAPES), ['wide', wide] as const]) for (const far of [undefined, { cells: 4, edge: 2 }]) {
    const { s, g, asked } = lay(poly, true, 1.5, far), plain = lay(poly, false, 1.5, far), old = plain.g, index = g.index!.array; assert.equal(s.tris, plain.s.tris, name); assert.equal(asked, plain.asked, `${name}: asks for no more heights`);
    let other = 0; for (const at of ['position', 'color']) { const a = g.attributes[at].array, b = old.attributes[at].array; for (let i = 0; i < index.length; i++) for (let k = 0; k < 3; k++) if (a[index[i] * 3 + k] !== b[i * 3 + k]) other++; }
    assert.equal(other, 0, `${name}: every triangle, number for number, in the same order`);
    // the corners' own normals: of length 1, never downward, and near those of the triangles round them (one without an area has none)
    const n = g.attributes.normal.array, f = old.attributes.normal.array; let off = 0; for (let i = 0; i < index.length; i++) { const o = index[i] * 3, dot = n[o] * f[i * 3] + n[o + 1] * f[i * 3 + 1] + n[o + 2] * f[i * 3 + 2]; assert.ok(Math.abs(Math.hypot(n[o], n[o + 1], n[o + 2]) - 1) < 1e-5 && n[o + 1] >= 0, `${name}: corner ${index[i]}: ${n[o]} ${n[o + 1]} ${n[o + 2]}, triangle ${f[i * 3]} ${f[i * 3 + 1]} ${f[i * 3 + 2]}`); if (f[i * 3 + 1]) off = Math.max(off, Math.acos(Math.min(1, dot))); } assert.ok(off < 0.35, `${name}: ${off}`);
    if (name === 'wide' && !far) assert.ok(g.attributes.position.count * 4.5 < index.length, `${g.attributes.position.count} corners for ${index.length}`);
  }
  const s = lay(wide, true, 1.5).s, m = soupMesh(s, 'ground')!, other = soupMesh(lay(wide, false, 1.5).s, 'ground')!, own = m.material as MeshStandardMaterial, was = other.material as MeshStandardMaterial;
  assert.equal(own.flatShading, true); assert.equal(was.flatShading, false); assert.equal(own.vertexColors, true); assert.equal(own.roughness, was.roughness); assert.equal(m.userData.keepDetail, true, 'drawn whole at every distance');
});
test('ground of facets: a single triangle put in by hand keeps its place and colour', () => {
  const s = new Soup(true), a: V3 = [0, 0, 0], b: V3 = [0, 0, 1], c: V3 = [1, 0, 1], red: RGB = [1, 0, 0]; drapeArea(s, [[0, 0], [6, 0], [6, 6], [0, 6]], 1.5, () => 0, 0.02, () => red); const n = s.tris; s.tri(a, b, c, red); const g = s.geometry();
  assert.equal(g.index!.count, (n + 1) * 3); assert.deepEqual([...g.index!.array.slice(-3)].map((i) => [...g.attributes.position.array.slice(i * 3, i * 3 + 3)]), [a, b, c]);
});
test('a wide flat (#10526): its middle in larger squares, no hole, the same height, and nothing changed at the edge or on hills', () => {
  const flat = uneven(20, -30, 160, 24, 0.3), draw = (sample: (x: number, z: number) => number, far?: { cells: number; edge: number }) => { const s = new Soup(); s.settle = () => {}; for (const _ of drapeAreaSteps(s, flat, 1.5, sample, 0.02, paint, far)); return s; };
  const area = (s: Soup) => { let sum = 0; for (let i = 0; i < s.tris * 9; i += 9) { const p = s.pos; sum += Math.abs((p[i + 3] - p[i]) * (p[i + 8] - p[i + 2]) - (p[i + 6] - p[i]) * (p[i + 5] - p[i + 2])) / 2; } return sum; };
  const slope = (x: number, z: number) => x * 0.01 - z * 0.004, a = draw(slope), b = draw(slope, { cells: 4, edge: 10 });
  assert.ok(b.tris < a.tris / 3, `${b.tris} triangles, ${a.tris} before`); assert.ok(Math.abs(area(a) - area(b)) < area(a) * 1e-4, `${area(b)} m², ${area(a)} before`);
  for (let i = 0; i < b.tris * 9; i += 3) assert.ok(Math.abs(b.pos[i + 1] - slope(b.pos[i], b.pos[i + 2]) - 0.02) < 1e-3);
  const at = (s: Soup) => { const out = new Set<string>(); for (let i = 0; i < s.tris * 9; i += 9) { const x = (s.pos[i] + s.pos[i + 3] + s.pos[i + 6]) / 3, z = (s.pos[i + 2] + s.pos[i + 5] + s.pos[i + 8]) / 3; if (distEdge(x, z, flat) < 9) out.add(`${x.toFixed(3)},${z.toFixed(3)}`); } return out; };
  assert.deepEqual([...at(b)].sort(), [...at(a)].sort());
  const c = draw(hills), d = draw(hills, { cells: 4, edge: 10 }); assert.ok(d.tris > c.tris * 0.97, `${d.tris} of ${c.tris} on hills`);
});
