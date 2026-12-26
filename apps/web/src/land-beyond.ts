// The land beyond a world's own: a ring of low hills round it, so that the edge of the world is a horizon and not a cliff.
// It begins at the edge the world's ground is drawn to, all along it and at its heights: nobody looks through between the two.

/** The ground the world draws, m: `[x0, z0, x1, z1]`. */
type Rect = readonly [number, number, number, number];
export type Beyond = {
  position: number[]; index: number[];
  /** How far out each point is: 0 at the land, 1 at the far end. */
  far: number[];
  /** How far each stands out of the smooth hill there, about -1 to 1; 0 where the land doesn't go on behind. */
  lump: number[];
  /** How far from the middle the ring ends, m, in a direction. */
  outer(angle: number): number;
};

/** Along the land's edge: a point every so many metres, at most so many in all. */
const STEP_M = 4, MOST = 2048;
/** The first strip goes this far in under the land, m: the land's own edge may lie a little beside these points. */
const UNDER_M = 2;

/** `heightAt` is asked on the land only (never past its edge). `under`: how deep below the land the strip goes in under it, m.
 *  `goesOn`: land is seen behind the ring, so that it is made finer and its hills less smooth. */
export function landBeyond([x0, z0, x1, z1]: Rect, heightAt: (x: number, z: number) => number, { base, seed, under, goesOn = false }: { base: number; seed: number; under: number; goesOn?: boolean }): Beyond {
  const SPOKES = goesOn ? 288 : 96, RINGS = goesOn ? 14 : 6;
  const cx = (x0 + x1) / 2, cz = (z0 + z1) / 2, hx = (x1 - x0) / 2, hz = (z1 - z0) / 2, half = Math.max(hx, hz);
  const on = (x: number, z: number) => heightAt(Math.min(Math.max(x, x0), x1 - 1e-3), Math.min(Math.max(z, z0), z1 - 1e-3));
  // the spokes, evenly round; the one nearest to a corner goes through it, so that the ring cuts none off
  const angles = Array.from({ length: SPOKES + 1 }, (_, s) => (s / SPOKES) * Math.PI * 2), corner = Math.atan2(hz, hx);
  for (const a of [corner, Math.PI - corner, Math.PI + corner, Math.PI * 2 - corner]) { const s = Math.round((a / (Math.PI * 2)) * SPOKES); if (s > 0 && s < SPOKES) angles[s] = a; }
  const edge = (a: number) => Math.min(hx / Math.max(1e-9, Math.abs(Math.cos(a))), hz / Math.max(1e-9, Math.abs(Math.sin(a))));
  const position: number[] = [], index: number[] = [], far: number[] = [], lump: number[] = [];
  const put = (x: number, y: number, z: number, f: number, l = 0) => { position.push(x, y, z); far.push(f); lump.push(l); };
  const lumps = (a: number, f: number) => Math.sin(a * 31 + f * 9 + seed) * 0.5 + Math.sin(a * 47 - f * 14 + seed * 0.7) * 0.3 + Math.sin(a * 83 + f * 23 + seed * 1.3) * 0.2;
  for (let r = 0; r <= RINGS; r++) for (const a of angles) {
    const d = edge(a), f = r / RINGS, radius = d + half * (0.02 + 2.18 * f), x = cx + Math.cos(a) * radius, z = cz + Math.sin(a) * radius;
    const bump = Math.sin(a * 7 + seed) * 0.5 + Math.sin(a * 13 + seed * 1.7) * 0.3 + Math.sin(a * 29 + seed * 0.3) * 0.2, l = goesOn ? lumps(a, f) : 0;
    put(x, r === 0 ? on(cx + Math.cos(a) * (d - 1), cz + Math.sin(a) * (d - 1)) : base + Math.max(0, bump) * half * 0.25 * Math.sin(Math.PI * f) * (1 + 0.16 * l) + f * 8, z, f, l);
  }
  const strip = (from: number, to: number, n: number) => { for (let s = 0; s < n; s++) { const a = from + s, b = to + s; index.push(a, a + 1, b, a + 1, b + 1, b); } };
  for (let r = 0; r < RINGS; r++) strip(r * (SPOKES + 1), (r + 1) * (SPOKES + 1), SPOKES);
  // all along the land's edge, from the first spoke on: under the land, at its edge, and on the ring's own first line
  const step = Math.max(STEP_M, (4 * (hx + hz)) / MOST), at: [number, number][] = [];
  const side = (ax: number, az: number, bx: number, bz: number) => { const n = Math.max(1, Math.ceil(Math.hypot(bx - ax, bz - az) / step)); for (let i = 0; i < n; i++) at.push([ax + ((bx - ax) * i) / n, az + ((bz - az) * i) / n]); };
  side(x1, cz, x1, z1); side(x1, z1, x0, z1); side(x0, z1, x0, z0); side(x0, z0, x1, z0); side(x1, z0, x1, cz); at.push([x1, cz]);
  const first = far.length, n = at.length;
  for (const [ex, ez] of at) { const x = Math.min(Math.max(ex, x0 + UNDER_M), x1 - UNDER_M), z = Math.min(Math.max(ez, z0 + UNDER_M), z1 - UNDER_M); put(x, on(x, z) - under, z, 0); }
  for (const [x, z] of at) put(x, on(x, z), z, 0);
  let s = 0;
  at.forEach(([x, z], i) => {
    const a = i === n - 1 ? Math.PI * 2 : (Math.atan2(z - cz, x - cx) + Math.PI * 2) % (Math.PI * 2);
    while (s < SPOKES - 1 && a > angles[s + 1]) s++;
    const t = (a - angles[s]) / (angles[s + 1] - angles[s]), p = (k: number) => position[s * 3 + k] + (position[s * 3 + 3 + k] - position[s * 3 + k]) * t;
    put(p(0), p(1), p(2), 0);
  });
  strip(first, first + n, n - 1); strip(first + n, first + 2 * n, n - 1);
  return { position, index, far, lump, outer: (a) => edge(a) + half * 2.2 };
}
