// #9942: the arithmetic of the far land, without a picture library: numbers in, plain arrays out. It takes about a second in
// all, so a worker does it (far-land.worker.ts); where none can start, the page does the same a little a frame.
import { massif, noise, type Crest, type Relief } from './massif.ts';

export const DEG = Math.PI / 180, ease = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
/** The land one walks on, half its sides in metres: the plain rises from 100 m outside its edge on and does so wholly 1,000 m farther out.
 *  Round a small land it begins no nearer to the middle than LOW, and is whole at RISES. */
export type Walked = readonly [number, number];
export const LOW = 1250, CLEAR = 100; const RISES = 2300;
const outside = (x: number, z: number, away: number, [hx, hz]: Walked, over: number, small: number) => Math.min(ease(LOW, small, away), ease(CLEAR, CLEAR + over, Math.hypot(Math.max(Math.abs(x) - hx, 0), Math.max(Math.abs(z) - hz, 0))));
/** Half the sides of the land that a ring of land about (cx, cz) leaves open: of all that lies in one direction, its rim is the nearest. */
export function walkedOf(points: Iterable<readonly [number, number]>, cx: number, cz: number): [number, number] {
  const rim = new Map<number, [number, number, number]>(); for (const [px, pz] of points) { const x = px - cx, z = pz - cz, away = Math.hypot(x, z), at = Math.round(Math.atan2(x, z) / DEG * 2); if (away < (rim.get(at)?.[2] ?? Infinity)) rim.set(at, [x, z, away]); }
  let hx = 0, hz = 0; for (const [x, z] of rim.values()) { hx = Math.max(hx, Math.abs(x)); hz = Math.max(hz, Math.abs(z)); } return [hx, hz];
}
/** Height of the plain over its level, metres: nothing where one walks, then low rises and dunes, broader and higher the farther
 *  off. The first of them stand where the ring of land about the world still is: without them that would end in a ruled line. */
export function risesAt(x: number, z: number, away: number, land: Walked = [0, 0]): number {
  const near = outside(x, z, away, land, 1000, RISES), far = ease(8000, 24000, away); if (near <= 0) return 0;
  const broad = noise(x / 3300 + 7, z / 3300, 71), some = noise(x / 1150, z / 1150, 72), small = noise(x / 430, z / 430, 73), dune = 1 - Math.abs(2 * noise(x / 760 + z / 2100, z / 900, 76) - 1);
  return near * (30 * ease(0.42, 0.95, broad) * ease(1800, 5000, away) + 12 * ease(0.30, 0.85, some) + 3.5 * small + 6 * dune * dune) + far * (85 * ease(0.45, 0.95, noise(x / 9500, z / 9500, 74)) + 30 * noise(x / 4100, z / 4100, 75));
}
/** One range as the page's picture has it: bearings in degrees, left to right, and the crest over them. */
export type Range = { from: number; to: number; away: number; layer: number; crest: Float32Array };
export const BIN = 0.3;
export const crestAt = (r: Range, degrees: number) => { const at = ((degrees - r.from) % 360 + 360) % 360 / BIN, i = Math.floor(at); return i >= r.crest.length - 1 ? 0 : r.crest[i] + (r.crest[i + 1] - r.crest[i]) * (at - i); };

/** At a range's foot what has come down from it lies as a long slope, here more and there less: metres it climbs there. */
export function footOf(ranges: readonly Range[]): (bearing: number, away: number) => number {
  return (b, away) => { let y = 0; for (const r of ranges) if (away > r.away * 0.6) y = Math.max(y, crestAt(r, b / DEG) * (0.012 + 0.022 * noise(b / DEG * 0.6, r.layer, 81) + 0.006 * noise(b / DEG * 2.6, r.layer, 82)) * Math.pow(ease(r.away * 0.6, r.away, away), 2)); return y; };
}
export type PlainAsk = { cx: number; cz: number; level: number; /** Metres from the middle to where it begins. */ inner: number; ranges: readonly Range[]; sectors: number; land: Walked };
export type Plain = { position: Float32Array; normal: Float32Array; index: Uint32Array };
/** The plain as a wheel about the world's middle. */
export function* plainShape({ cx, cz, level, inner, ranges, sectors, land }: PlainAsk): Generator<void, Plain, void> {
  const radii: number[] = []; for (let r = inner; r < LOW; r *= 1.16) radii.push(r);
  for (let r = Math.max(LOW, inner); r < 62000; r *= r < 9000 ? 1.03 : 1.05) radii.push(r); radii.push(66000);
  const n = radii.length, position = new Float32Array(sectors * n * 3), normal = new Float32Array(sectors * n * 3), index = new Uint32Array(sectors * (n - 1) * 6), foot = footOf(ranges);
  const high = (x: number, z: number, r: number, b: number) => risesAt(x, z, r, land) + foot(b, r) - 0.4 * (1 - outside(x, z, r, land, 200, LOW + 200)) - 160 * ease(52000, 66000, r);
  for (let s = 0; s < sectors; s++) {
    const b = s / sectors * Math.PI * 2, dx = Math.sin(b), dz = -Math.cos(b);
    for (let k = 0; k < n; k++) {
      const r = radii[k], x = dx * r, z = dz * r, o = (s * n + k) * 3, e = Math.max(30, r * 0.02), y = high(x, z, r, b);
      position[o] = cx + x; position[o + 1] = level + y; position[o + 2] = cz + z;
      const out = (high(x + dx * e, z + dz * e, r + e, b) - y) / e, turn = e / r, side = (high(Math.sin(b + turn) * r, -Math.cos(b + turn) * r, r, b + turn) - y) / e, l = Math.hypot(out, side, 1);
      normal[o] = (-out * dx + side * dz) / l; normal[o + 1] = 1 / l; normal[o + 2] = (-out * dz - side * dx) / l;
    }
    if (s % 4 === 3) yield;
  }
  let i = 0; for (let k = 0; k < n - 1; k++) { for (let s = 0; s < sectors; s++) { const a = s * n + k, b = ((s + 1) % sectors) * n + k; index[i++] = a; index[i++] = b; index[i++] = a + 1; index[i++] = b; index[i++] = b + 1; index[i++] = a + 1; } if (k % 16 === 15) yield; }
  return { position, normal, index };
}
/** What is left of a range's side once it is packed: two pictures of four bytes a place, and what the shadows need. */
export type Bare = { relief: Relief; picture: Uint8Array; light: Uint8Array };
/** Works a range out and packs what is seen of it. */
export function* bareSide(crest: Crest): Generator<void, Bare, void> {
  const side = yield* massif(crest), { width, rows, crest: top, deep, field, fieldDeep, step, stepIn } = side, n = width * rows, picture = new Uint8Array(n * 4), light = new Uint8Array(n * 4);
  for (let i = 0; i < n; i++) {
    const l = Math.hypot(side.along[i], side.into[i], 1), o = i * 4;
    picture[o] = Math.round((-side.along[i] / l * 0.5 + 0.5) * 255); picture[o + 1] = Math.round(255 / l); picture[o + 2] = Math.round(side.open[i] * 255); picture[o + 3] = Math.round(side.rubble[i] * 255);
    light[o] = 255; light[o + 1] = Math.round(side.bed[i] * 255); light[o + 3] = 255; if (i % 16384 === 16383) yield;
  }
  return { relief: { width, rows, crest: top, deep, field, fieldDeep, step, stepIn }, picture, light };
}

export type FarAsk = { plain: PlainAsk } | { side: Crest };
export type FarOf<A extends FarAsk> = A extends { plain: PlainAsk } ? Plain : Bare;
export function farShape<A extends FarAsk>(ask: A): Generator<void, FarOf<A>, void> { return ('plain' in ask ? plainShape(ask.plain) : bareSide(ask.side)) as Generator<void, FarOf<A>, void>; }
/** The arrays of an answer, to be handed over instead of copied. */
export function farBuffers(of: Plain | Bare): ArrayBufferLike[] { return ('position' in of ? [of.position, of.normal, of.index] : [of.picture, of.light, of.relief.deep, of.relief.field, of.relief.crest]).map((a) => a.buffer); }
