// #10526: a ground without an outline: where it fades to, and that two halves of one agree.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { EDGE_M, NOISE_SIDE, SOFT_LIFT, noiseBytes, WAY, softAlong, softAway, softCell, softGround, softMore, softOrder, softPieces, softRich, softSides, softStrip, softText } from './soft-ground.ts';
import { Soup, drapeAreaSteps } from './soup.ts';

const box = (x0: number, z0: number, x1: number, z1: number): [number, number][] => [[x0, z0], [x1, z0], [x1, z1], [x0, z1]];
test('it fades to every side but those it is whole toward, whichever way its outline runs', () => {
  for (const poly of [box(0, 0, 400, 100), box(0, 0, 400, 100).reverse()]) {
    assert.equal(softSides(poly).fade.length, 4);
    const open = softSides(poly, 'se').fade; assert.equal(open.length, 2);
    assert.equal(softAway(open)(399, 99), 99);          // from the north side, not from the south or the east one a metre off
    assert.equal(softAway(softSides(poly).fade)(399, 99), 1);
  }
  assert.equal(softAway([])(0, 0), EDGE_M);
});
test('an end toward the edge of the world only runs out, and no other piece that faces the same way does', () => {
  const step: [number, number][] = [[0, 0], [300, 0], [300, 100], [600, 100], [600, 300], [0, 300]], { fade, past } = softSides(step, 's', 'e');
  assert.deepEqual(past, [[[600, 100], [600, 300]]]); assert.equal(fade.length, 4); assert.equal(softAway(past)(590, 200), 10); assert.equal(softAway(fade)(290, 50), 10);
});
test('two halves of one ground say the same at their seam, and their streaks run the same way', () => {
  const west = softSides(box(0, 0, 500, 200), 'e').fade, east = softSides(box(500, 0, 900, 200), 'w').fade;
  for (const z of [10, 60, 100]) assert.equal(softAway(west)(500, z), softAway(east)(500, z));
  assert.deepEqual(softAlong([[0, 0], [500, 40], [500, 200], [0, 160]]), softAlong(box(500, 0, 900, 200)));
});
test('the short lists of a block say what all pieces say', () => {
  const poly = Array.from({ length: 60 }, (_, i): [number, number] => { const a = (i / 60) * Math.PI * 2, r = 300 + 40 * Math.sin(a * 7); return [Math.cos(a) * r, Math.sin(a) * r]; }), sides = softSides(poly).fade, away = softAway(sides);
  for (let i = 0; i < 400; i++) { const x = ((i * 97) % 700) - 350, z = ((i * 53) % 700) - 350, all = Math.min(EDGE_M, ...sides.map((s) => softAway([s])(x, z))); assert.ok(Math.abs(away(x, z) - all) < 1e-9, `${x}, ${z}`); }
});
test('a web of tracks is drawn along the way it was worn, and only with one', () => {
  const way = [[0, 0, 4], [50, 10, 9], [90, 60, 4]]; assert.deepEqual(softMore({ web: 0.9, way }).way, way); assert.equal(softMore({ web: 0.9, way }).web, 0.9);
  for (const bad of [undefined, 'x', [[0, 0, 4]], [[0, 0], [1, 1]], Array.from({ length: WAY + 1 }, (_, i) => [i, 0, 1])]) assert.equal(softMore({ web: 0.9, way: bad }).web, 0);
});
test('one material for one look; it is blended, and never hides what lies on it', () => {
  const of = { color: '#aaacaa', fade: 40, streaks: 0.5, streak: '#ffffff', along: [1, 0] as [number, number] }, m = softGround(of);
  assert.equal(softGround({ ...of }), m); assert.notEqual(softGround({ ...of, fade: 20 }), m); assert.equal(m.transparent, true); assert.equal(m.depthWrite, false);
});
test('it lies over the ground and under every ordinary painted ground, whatever squares are joined, and which of two is on top is fixed', () => {
  const uneven = (x: number, z: number) => 3 + 0.004 * Math.sin(x / 9) * Math.cos(z / 7), area = box(-131, -90, 140, 101);
  const sheet = (cell: number, lift: number, far?: { cells: number; edge: number }) => {   // its height at each whole metre
    const s = new Soup(), at = new Map<string, number>(); s.settle = () => {}; for (const _ of drapeAreaSteps(s, area, cell, uneven, lift, () => [1, 0, 0], far)) { /* all */ }
    for (let i = 0; i < s.tris * 9; i += 9) {
      const [ax, ay, az, bx, by, bz, cx, cy, cz] = s.pos.slice(i, i + 9), m = (bx - ax) * (cz - az) - (cx - ax) * (bz - az); if (Math.abs(m) < 1e-9) continue;
      for (let x = Math.ceil(Math.min(ax, bx, cx)); x <= Math.max(ax, bx, cx); x++) for (let z = Math.ceil(Math.min(az, bz, cz)); z <= Math.max(az, bz, cz); z++) {
        const u = ((x - ax) * (cz - az) - (cx - ax) * (z - az)) / m, v = ((bx - ax) * (z - az) - (x - ax) * (bz - az)) / m; if (u >= -1e-6 && v >= -1e-6 && u + v <= 1 + 1e-6) at.set(`${x},${z}`, ay + u * (by - ay) + v * (cy - ay));
      }
    }
    return { at, tris: s.tris };
  };
  const soft = sheet(2, SOFT_LIFT, { cells: 4, edge: 0 }), plain = sheet(1.5, 0.02), whole = sheet(2, SOFT_LIFT); assert.ok(soft.tris < whole.tris / 2, `${soft.tris} of ${whole.tris}: squares are joined`);
  let over = 1, under = 1; for (const [k, y] of soft.at) { const [x, z] = k.split(',').map(Number); over = Math.min(over, y - uneven(x, z)); under = Math.min(under, plain.at.get(k)! - y); }
  assert.ok(soft.at.size > 50_000 && over > 0.005 && under > 0.0002, `${over} m over the ground, ${under} m under the other`);
  assert.ok(softOrder(60, 1e6) < softOrder(50, 1e6) && softOrder(24, 2e6) < softOrder(24, 1e6) && softOrder(7, 9e9) < 0 && softOrder(25, 0) < softOrder(24, 9e9));
});
test('#10723: laid in larger squares wherever height and colour run evenly, it is the same ground to the eye: no hole, no other colour, near the edge too', () => {
  const uneven = (x: number, z: number) => 3 + (x > 60 ? 0.3 * Math.sin(x / 5) * Math.cos(z / 7) : 0), poly: [number, number][] = [[-131, -90], [20, -96], [33, -20], [140, -31], [150, 101], [-20, 70], [-120, 104]], away = softAway(softSides(poly).fade);
  const lay = (far?: { cells: number; edge: number; bend?: number }) => { const s = new Soup(), at = new Map<string, number[]>(); s.settle = () => {}; for (const _ of drapeAreaSteps(s, poly, 2, uneven, SOFT_LIFT, (x, z) => [away(x, z) / EDGE_M, 0, 0], far)) { /* all */ }
    let m2 = 0; for (let i = 0; i < s.tris * 9; i += 9) { const P = s.pos.slice(i, i + 9), C = s.col.slice(i, i + 9), m = (P[3] - P[0]) * (P[8] - P[2]) - (P[6] - P[0]) * (P[5] - P[2]); m2 += Math.abs(m) / 2; if (Math.abs(m) < 1e-9) continue;
      for (let x = Math.ceil(Math.min(P[0], P[3], P[6])); x <= Math.max(P[0], P[3], P[6]); x++) for (let z = Math.ceil(Math.min(P[2], P[5], P[8])); z <= Math.max(P[2], P[5], P[8]); z++) { const u = ((x - P[0]) * (P[8] - P[2]) - (P[6] - P[0]) * (z - P[2])) / m, v = ((P[3] - P[0]) * (z - P[2]) - (x - P[0]) * (P[5] - P[2])) / m;
        if (u >= -1e-6 && v >= -1e-6 && u + v <= 1 + 1e-6) at.set(`${x},${z}`, [P[1] + u * (P[4] - P[1]) + v * (P[7] - P[1]), C[0] + u * (C[3] - C[0]) + v * (C[6] - C[0])]); } }
    return { at, m2, tris: s.tris }; };
  const small = lay(), was = lay({ cells: 4, edge: 0 }), is = lay({ cells: 8, edge: 0, bend: 0.1 / EDGE_M }); let high = 0, pale = 0;
  assert.ok(is.tris < was.tris * 0.95, `${is.tris} of ${was.tris}`); assert.equal(is.at.size, small.at.size); assert.ok(Math.abs(is.m2 - small.m2) < 0.01, 'no hole and nothing twice');
  for (const [k, [y, c]] of small.at) { const [y2, c2] = is.at.get(k)!; high = Math.max(high, Math.abs(y - y2)); pale = Math.max(pale, Math.abs(c - c2)); }
  assert.ok(high <= 0.0055 && pale * EDGE_M < 0.35, `${high} m higher or lower, ${pale * EDGE_M} m nearer to the edge or farther`);
});
test('a patch three metres wide has corners well inside it, so it is seen', () => {
  const patch = box(0.3, 0.3, 3.3, 3.1), away = softAway(softSides(patch).fade), inside = (cell: number) => { let most = 0; for (const _ of drapeAreaSteps(new Soup(), patch, cell, () => 0, SOFT_LIFT, (x, z) => { most = Math.max(most, away(x, z)); return [0, 0, 0]; }, { cells: 4, edge: 0 })) { /* every row */ } return most; };
  assert.equal(softCell(1.5, 1.4), 0.5); assert.equal(softCell(400, 40), 2);
  assert.ok(inside(softCell(1.5, 1.4)) > 1, 'its middle is over a metre from the edge');
});
test('a ground in several pieces comes apart where its outline meets itself, and one in a single piece stays as it is', () => {
  const a = box(0, 0, 4, 4), b = box(10, 0, 12, 2), joined = [a[0], a[1], b[0], b[1], b[2], b[3], b[0], a[1], a[2], a[3], a[0]], size = (p: number[][]) => Math.abs(p.reduce((t, [x, z], i) => { const [u, v] = p[(i + 1) % p.length]; return t + x * v - u * z; }, 0) / 2);
  assert.deepEqual(softPieces(a), [a]); assert.deepEqual(softPieces(joined).map(size).sort((x, y) => x - y), [4, 16]);
});
test('a phone gets the plain program, letter by letter as it was before crust, gravel and tracks: no picture looked up, 8 sums of noise at a point', () => {
  const { head, colour, light } = softText(false), text = head + colour;
  assert.equal(createHash('sha256').update(text).digest('hex'), '1ac28bc31ec8efeb043e319faefa17bc740cc126b055404f24edf5cfc13ee783');
  assert.equal(light, ''); assert.equal(text.split('softNoise(').length - 2, 8); assert.doesNotMatch(text, /texture|for \(/);
  const of = { color: '#aaacaa', fade: 40, streaks: 0.5, streak: '#ffffff', along: [1, 0] as [number, number] }, all = { ...of, more: softMore({ mosaic: 1, close: 1, tracks: 1 }) };
  assert.equal(softRich(of), false, 'nor does a computer need more for a plain ground'); assert.equal(softRich(all), true);
  assert.equal(softGround(all, false).customProgramCacheKey(), softGround(of).customProgramCacheKey()); assert.notEqual(softGround(all, true).customProgramCacheKey(), softGround(of).customProgramCacheKey());
});
test('ground painted as wet has no dried plates; dry ground has the ones it had, to the point', () => {
  const { colour, head, light } = softText(true), none = ' * (1.0 - step(0.001, uWet.x));   // and none in ground that is wet: it lies on under the water, clear to the eye', text = head + colour + light;
  assert.equal(text.split(none).length, 2, 'once, in the sum all plates hang on'); assert.match(colour, /if \(hollow > 0\.0\) dried = hollow \*/); assert.match(colour, /if \(dried > 0\.0\) \{\n\s+vec2 bent/);
  const step = (edge: number, x: number) => (x < edge ? 0 : 1), left = (wet: number) => 1 - step(0.001, softMore({ wet }).wet); assert.equal(left(0), 1); assert.equal(left(1), 0); assert.equal(left(0.05), 0);
  // without that factor, which is exactly 1 on dry ground, the lines that make the plates are those of 25 Dec 2026
  const plates = colour.slice(colour.indexOf('    vec2 big = '), colour.indexOf('    float lump = ')); assert.ok(plates.includes(none)); assert.equal(createHash('sha256').update(plates.replace(none, ';')).digest('hex').slice(0, 16), '5f41cda9bf9fac44');
  const college = JSON.parse(readFileSync(new URL('../../../../worlds/templates/mars-two.json', import.meta.url), 'utf8')) as unknown; let wet = 0; JSON.stringify(college, (k, v) => { if (k === 'wet' && typeof v === 'number' && v > 0) wet++; return v; }); assert.equal(wet, 0, 'Mars College paints no ground as wet');
});
test('a way is a narrow strip along its middle where only the plain program draws it', () => {
  const strip = softStrip([[0, 0, 9], [100, 0, 9], [200, 0, 1]]), wide = (x: number) => { const z = strip.filter((p) => Math.abs(p[0] - x) < 1).map((p) => p[1]); return Math.max(...z) - Math.min(...z); };
  assert.equal(strip.length, 6); assert.equal(wide(0), 5); assert.equal(wide(100), 5); assert.equal(wide(200), 2);
});
test('the noise that is read is the noise that was worked out, and nothing else of the program is another', () => {
  // softHash and softNoise as the shader has them, with a graphics card's 32-bit numbers
  const { fround } = Math, part = (v: number) => fround(v - Math.floor(v)), wrap = (v: number) => ((v % 512) + 512) % 512;
  const hash = (x: number, y: number) => { let a = part(fround(wrap(x) * fround(0.1031))), b = part(fround(wrap(y) * fround(0.1130))); const d = fround(fround(a * fround(b + fround(33.33))) + fround(b * fround(a + fround(33.33)))); a = fround(a + d); b = fround(b + d); return part(fround(fround(fround(fround(a + b) * a) * fround(7.13)) + b)); };
  const mix = (a: number, b: number, t: number) => a + (b - a) * t, four = (x: number, y: number, h: number[]) => { let u = x - Math.floor(x), v = y - Math.floor(y); u = u * u * (3 - 2 * u); v = v * v * (3 - 2 * v); return mix(mix(h[0], h[1], u), mix(h[2], h[3], u), v); };
  const bytes = noiseBytes(), at = (x: number, y: number) => { const k = 4 * ((Math.floor(y) & (NOISE_SIDE - 1)) * NOISE_SIDE + (Math.floor(x) & (NOISE_SIDE - 1))); return four(x, y, [0, 1, 2, 3].map((e) => bytes[k + e] / 255)); };
  const was = (x: number, y: number) => { const i = Math.floor(x), j = Math.floor(y); return four(x, y, [hash(i, j), hash(i + 1, j), hash(i, j + 1), hash(i + 1, j + 1)]); };
  let off = 0, sum = 0, n = 0; for (let i = 0; i < 20_000; i++) { const x = ((i * 7.913) % 3000) - 1500, y = ((i * 13.377) % 2600) - 1300, a = at(x, y); if (Math.abs(a - was(x, y)) > 0.003) off++; sum += a; n++; }
  assert.equal(off, 0, `${off} of ${n} points another`); assert.ok(Math.abs(sum / n - 0.5) < 0.01, `its middle is ${sum / n}`);
  for (const [x, y] of [[-0.001, 3.4], [511.999, 3.4], [7.3, -0.001], [7.3, 511.999]]) assert.ok(Math.abs(at(x, y) - at(x + 0.002, y + (y % 1 === 0.4 ? 0 : 0.002))) < 0.01, 'no seam where it begins again');
  const read = softText(true, true), summed = softText(true), cut = (h: string) => h.replace(/(?:uniform highp sampler2D uSoftNoise;\n)?float softNoise\(vec2 p\)\{[\s\S]*?f\.y\); \}\n/, '');
  assert.equal(read.colour, summed.colour); assert.equal(read.light, summed.light); assert.ok(read.head !== summed.head); assert.equal(cut(read.head), cut(summed.head)); assert.equal(read.head.split('texelFetch').length, 2);
  // the shader's own side, to the letter: the corners in their order, the wrap, the run between them, and the sum the picture was made after
  assert.ok(read.head.includes('vec2 i = floor(p), f = p - i; f = f * f * (3.0 - 2.0 * f); vec4 h = texelFetch(uSoftNoise, ivec2(i) & 511, 0); return mix(mix(h.x, h.y, f.x), mix(h.z, h.w, f.x), f.y); }'));
  const sums = summed.head.slice(summed.head.indexOf('float softHash('), summed.head.indexOf('// what is finer than a point')); assert.equal(createHash('sha256').update(sums).digest('hex').slice(0, 16), '5ec24ed5e911243a');
  const src = readFileSync(new URL('./soft-ground.ts', import.meta.url), 'utf8'); assert.match(src, /if \(read\) shader\.uniforms\.uSoftNoise = \{ value: noisePicture\(\) \};/); assert.match(src, /rich \? read \? 'soft-ground\/near, read' : 'soft-ground\/near' : 'soft-ground'/);
});
