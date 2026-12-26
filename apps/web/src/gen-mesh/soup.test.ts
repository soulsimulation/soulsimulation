// drapeArea (#10191): away from the outline the same triangles, number for number, as the plain routine it replaced, over awkward outlines.
import assert from 'node:assert/strict';
import test from 'node:test';
import type { MeshStandardMaterial } from 'three';
import { Soup, distEdge, drapeArea, drapeAreaSteps, hf, inPoly, overLand, soupMesh, type RGB, type V3 } from './soup.ts';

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
    if (corners.every(([x, z]) => inPoly(x, z, poly)) && distEdge(gx + cell / 2, gz + cell / 2, poly) > cell * 0.72) { s.topQuad(V(gx + cell, gz), V(gx, gz), V(gx, gz + cell), V(gx + cell, gz + cell), [C(gx + cell, gz), C(gx, gz), C(gx, gz + cell), C(gx + cell, gz + cell)]); continue; }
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
/** The triangles of a laid ground, each three corners of x, y, z, r, g, b. */
const facesOf = (s: Soup) => { const out: number[][] = []; for (let i = 0; i < s.pos.length; i += 9) { const f: number[] = []; for (let k = 0; k < 9; k += 3) f.push(...s.pos.slice(i + k, i + k + 3), ...s.col.slice(i + k, i + k + 3)); out.push(f); } return out; };
const flatArea = (f: number[]) => Math.abs((f[6] - f[0]) * (f[14] - f[2]) - (f[12] - f[0]) * (f[8] - f[2])) / 2;
/** Away from the outline every triangle is the plain routine's, number for number; along it the ground is as wide as the outline
 *  says and lies in the triangles whole cells have. */
function same(name: string, poly: Outline, cell: number) {
  const a = new Soup(), b = new Soup(); plain(a, poly, cell, hills, 0.02, paint); drapeArea(b, poly, cell, hills, 0.02, paint); const old = facesOf(a), now = facesOf(b), have = new Set(now.map((f) => f.join()));
  for (const f of old) if (flatArea(f) > 1e-6 && !have.has(f.join())) assert.ok([0, 6, 12].some((k) => distEdge(f[k], f[k + 2], poly) < cell * 1.45), `${name}, ${cell} m: ${f}`);
  const all = Math.abs(poly.reduce((n, p, k) => { const q = poly[(k + 1) % poly.length]; return n + p[0] * q[1] - q[0] * p[1]; }, 0)) / 2, wide = now.reduce((n, f) => n + flatArea(f), 0);
  // (a cell whose piece is hollow is filled a little beyond it, as ever)
  if (!/crosses|closes|empty middle|uneven/.test(name)) assert.ok(Math.abs(wide - all) <= all * 1e-5 + 1e-4, `${name}, ${cell} m: ${wide} of ${all} m2`);
  for (const f of now) for (const k of [0, 6, 12]) {
    const gx = Math.floor((f[0] + f[6] + f[12]) / 3 / cell) * cell, gz = Math.floor((f[2] + f[8] + f[14]) / 3 / cell) * cell, u = (f[k] - gx) / cell, v = (f[k + 2] - gz) / cell, h = (i: number, j: number) => hills(gx + i * cell, gz + j * cell) + 0.02;
    const y = u + v <= 1 ? h(0, 0) + (h(1, 0) - h(0, 0)) * u + (h(0, 1) - h(0, 0)) * v : h(1, 1) + (h(0, 1) - h(1, 1)) * (1 - u) + (h(1, 0) - h(1, 1)) * (1 - v); assert.ok(Math.abs(f[k + 1] - y) < 1e-6, `${name}, ${cell} m: ${f[k]} ${f[k + 2]} is ${f[k + 1] - y} m off the grid's own triangles`);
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

test('two grounds whose outlines cross are at one height wherever both lie, also after one is laid, moved and taken away', () => {
  const rough = (x: number, z: number) => hills(x, z) + hf(x * 1.7, z * 1.3) * 0.08, wide: Outline = [[-60, -41], [70, -52], [64, 47], [-31, 58]], small = (dx: number, dz: number): Outline => [[21.3 + dx, -70.2 + dz], [47.7 + dx, -63 + dz], [39 + dx, 12.4 + dz], [30.1 + dx, 80 + dz], [12 + dx, 5 + dz]];
  const lay = (poly: Outline) => { const s = new Soup(); drapeArea(s, poly, 1.5, rough, 0.02, paint); const at = new Map<string, number[][]>(); for (const f of facesOf(s)) { const k = `${Math.floor((f[0] + f[6] + f[12]) / 4.5)} ${Math.floor((f[2] + f[8] + f[14]) / 4.5)}`; (at.get(k) ?? at.set(k, []).get(k)!).push(f); } return at; };
  const high = (at: Map<string, number[][]>, x: number, z: number) => { for (const f of at.get(`${Math.floor(x / 1.5)} ${Math.floor(z / 1.5)}`) ?? []) { const d = (f[8] - f[14]) * (f[0] - f[12]) + (f[12] - f[6]) * (f[2] - f[14]), u = ((f[8] - f[14]) * (x - f[12]) + (f[12] - f[6]) * (z - f[14])) / d, v = ((f[14] - f[2]) * (x - f[12]) + (f[0] - f[12]) * (z - f[14])) / d; if (d && u >= 0 && v >= 0 && u + v <= 1) return u * f[1] + v * f[7] + (1 - u - v) * f[13]; } return undefined; };
  const under = lay(wide), before = JSON.stringify([...under]); let last = 0;
  for (const [dx, dz] of [[0, 0], [0.7, 0.4], [-31.2, 3.9]]) {
    const over = lay(small(dx, dz)); let both = 0, most = 0; for (let i = 0; i < 40000; i++) { const x = -60 + rnd() * 130, z = -60 + rnd() * 120, a = high(under, x, z), b = high(over, x, z); if (a === undefined || b === undefined) continue; both++; most = Math.max(most, Math.abs(a - b)); }
    assert.ok(both > 3000, `${both} places with both`); assert.notEqual(both, last); last = both; assert.ok(most < 2e-5, `moved by ${dx}, ${dz}: ${most} m apart`);
  }
  assert.equal(JSON.stringify([...lay(wide)]), before, 'the wide one never changes: laying, moving or taking away the other asks nothing of it');
});
test('ground of facets (#10581): the very same triangles in the same colours and order, from a fifth of the corners', () => {
  const lay = (poly: Outline, facets: boolean, cell: number, far?: { cells: number; edge: number }) => { let asked = 0; const s = new Soup(facets); if (!facets) s.settle = () => {}; for (const _ of drapeAreaSteps(s, poly, cell, (x, z) => { asked++; return hills(x, z); }, 0.02, paint, far)); return { s, g: s.geometry(), asked }; };
  const wide: Outline = [[-120, -90], [140, -100], [130, 110], [-60, 150], [-140, 20]];
  for (const [name, poly] of [...Object.entries(SHAPES), ['wide', wide] as const]) for (const far of [undefined, { cells: 4, edge: 2 }]) {
    const { s, g, asked } = lay(poly, true, 1.5, far), plain = lay(poly, false, 1.5, far), old = plain.g, index = g.index!.array; assert.equal(s.tris, plain.s.tris, name); assert.equal(asked, plain.asked, `${name}: asks for no more heights`);
    let other = 0; for (const at of ['position', 'color']) { const a = g.attributes[at].array, b = old.attributes[at].array; for (let i = 0; i < index.length; i++) for (let k = 0; k < 3; k++) if (a[index[i] * 3 + k] !== b[i * 3 + k]) other++; } assert.equal(other, 0, `${name}: number for number, in the same order`);
    const n = g.attributes.normal.array; for (let o = 0; o < n.length; o += 3) assert.ok(Math.abs(Math.hypot(n[o], n[o + 1], n[o + 2]) - 1) < 1e-5 && n[o + 1] >= 0.8, `${name}: a corner's normal`);
    if (name === 'wide' && !far) assert.ok(g.attributes.position.count * 4.5 < index.length, `${g.attributes.position.count} corners for ${index.length}`);
  }
  const m = soupMesh(lay(wide, true, 1.5).s, 'ground')!, other = soupMesh(lay(wide, false, 1.5).s, 'ground')!, own = m.material as MeshStandardMaterial, was = other.material as MeshStandardMaterial;
  assert.equal(own.flatShading, true); assert.equal(was.flatShading, false); assert.equal(own.vertexColors, true); assert.equal(own.roughness, was.roughness); assert.equal(m.userData.keepDetail, true, 'drawn whole at every distance');
});
test('ground of facets: a single triangle put in by hand keeps its place and colour', () => {
  const s = new Soup(true), a: V3 = [0, 0, 0], b: V3 = [0, 0, 1], c: V3 = [1, 0, 1], red: RGB = [1, 0, 0]; drapeArea(s, [[0, 0], [6, 0], [6, 6], [0, 6]], 1.5, () => 0, 0.02, () => red); const n = s.tris; s.tri(a, b, c, red); const g = s.geometry();
  assert.equal(g.index!.count, (n + 1) * 3); assert.deepEqual([...g.index!.array.slice(-3)].map((i) => [...g.attributes.position.array.slice(i * 3, i * 3 + 3)]), [a, b, c]);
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
test('a wide flat (#10526): its middle in larger squares, no hole, the same height, and nothing changed at the edge or on hills', () => {
  const flat = uneven(20, -30, 160, 24, 0.3), draw = (sample: (x: number, z: number) => number, far?: { cells: number; edge: number }) => { const s = new Soup(); s.settle = () => {}; for (const _ of drapeAreaSteps(s, flat, 1.5, sample, 0.02, paint, far)); return s; };
  const area = (s: Soup) => { let sum = 0; for (let i = 0; i < s.tris * 9; i += 9) { const p = s.pos; sum += Math.abs((p[i + 3] - p[i]) * (p[i + 8] - p[i + 2]) - (p[i + 6] - p[i]) * (p[i + 5] - p[i + 2])) / 2; } return sum; };
  const slope = (x: number, z: number) => x * 0.01 - z * 0.004, a = draw(slope), b = draw(slope, { cells: 4, edge: 10 });
  assert.ok(b.tris < a.tris / 3, `${b.tris} triangles, ${a.tris} before`); assert.ok(Math.abs(area(a) - area(b)) < area(a) * 1e-4, `${area(b)} m², ${area(a)} before`);
  for (let i = 0; i < b.tris * 9; i += 3) assert.ok(Math.abs(b.pos[i + 1] - slope(b.pos[i], b.pos[i + 2]) - 0.02) < 1e-3);
  const at = (s: Soup) => { const out = new Set<string>(); for (let i = 0; i < s.tris * 9; i += 9) { const x = (s.pos[i] + s.pos[i + 3] + s.pos[i + 6]) / 3, z = (s.pos[i + 2] + s.pos[i + 5] + s.pos[i + 8]) / 3; if (distEdge(x, z, flat) < 9) out.add(`${x.toFixed(3)},${z.toFixed(3)}`); } return out; };
  assert.deepEqual([...at(b)].sort(), [...at(a)].sort());
  const c = draw(hills), d = draw(hills, { cells: 4, edge: 10 }); assert.ok(d.tris > c.tris * 0.97, `${d.tris} of ${c.tris} on hills`);
  // on a saddle the two triangles of a large square leave what its four corners say in the middle: there the squares stay small, or the land would come through
  const saddle = (x: number, z: number) => x * z / 200, e = draw(saddle, { cells: 4, edge: 0 }); for (let i = 0; i < e.tris * 9; i += 9) { const m = [0, 1, 2].map((k) => (e.pos[i + k] + e.pos[i + 3 + k] + e.pos[i + 6 + k]) / 3); assert.ok(m[1] > saddle(m[0], m[2]), `${m[0].toFixed(1)}, ${m[2].toFixed(1)}: ${((m[1] - saddle(m[0], m[2])) * 100).toFixed(1)} cm over it`); }
});
test('what lies on the ground is laid by the land as it is drawn where that is higher, by 10 cm at most (#10581)', () => {
  const bowl = (x: number, z: number) => (x * x + z * z) / 100, over = overLand(bowl); assert.ok(Math.abs(over(1, 0) - 0.02) < 1e-12, 'in the middle of a 2 m side that spans a hollow'); assert.equal(over(2, 4), bowl(2, 4)); assert.equal(overLand((x) => -x * x)(1, 0), -1, 'never below the ground');
  const step = (x: number) => (x > 0.5 ? 5 : 0); assert.ok(Math.abs(overLand(step)(0.4, 0) - 0.1) < 1e-12, 'at a wall it stays by the ground');
  for (let i = 0; i < 3000; i++) { const x = (i * 7.13) % 90 - 45, z = (i * 3.77) % 70 - 35, y = over(x, z); assert.equal(y, overLand(bowl)(x, z), 'the same whatever was asked before'); assert.ok(y >= bowl(x, z) && y <= bowl(x, z) + 0.1); }
});
