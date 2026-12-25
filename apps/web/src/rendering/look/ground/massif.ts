// #9942: a mountain range as a real relief, worked out once by the processor: what stands on the horizon is too far away to
// be walked round, so one view of it from the front is enough, but that view has to know which spur hides which gully and
// where a buttress throws its shadow. So the side is first a height field (metres along the range, metres into it): a slope,
// spurs and gullies that branch downhill, beds of hard and soft rock that make cliffs and benches, cones of rubble under the
// cliffs. Then every column of it is looked at from the front: what is seen at each height, how it slopes, how deep it lies.
// Everything is a generator that hands back control every so often, so a page does it beside its frames.

/** One range: its height (metres) at even steps along it, seen from the front, left to right. */
export type Crest = { heights: Float32Array; /** Metres between two of them. */ step: number; /** Picture rows. */ rows: number; seed: number };
/** What the shadows need of it. */
export type Relief = {
  width: number; rows: number;
  /** Metres from the foot into the range. */
  deep: Float32Array;
  /** The relief itself, for shadows: `long` steps along by `into` steps deep. */
  field: Float32Array; fieldDeep: number; step: number; stepIn: number;
  /** Height of the crest as the relief has it, metres. */
  crest: Float32Array;
};
/** Seen from the front. Row 0 is the foot, the last row the crest; a row is a share of the crest's height in that column. */
export type Side = Relief & {
  /** Slope of the ground there (rise a metre): along the range, and into it. */
  along: Float32Array; into: Float32Array;
  /** 0 to 1: rubble; how open to the sky; which bed (hard ones high). */
  rubble: Float32Array; open: Float32Array; bed: Float32Array;
};

const clamp = (x: number, a = 0, b = 1) => (x < a ? a : x > b ? b : x);
const ease = (a: number, b: number, x: number) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };
function hash(x: number, y: number, s: number): number { let h = (Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(s, 1442695041)) | 0; h = Math.imul(h ^ (h >>> 13), 1274126177); h ^= h >>> 16; h = Math.imul(h, -2048144777); h ^= h >>> 13; return (h & 0xffffff) / 0x1000000; }
export function noise(x: number, y: number, s: number): number {
  const i = Math.floor(x), j = Math.floor(y), f = x - i, g = y - j, u = f * f * (3 - 2 * f), v = g * g * (3 - 2 * g);
  const a = hash(i, j, s), b = hash(i + 1, j, s), c = hash(i, j + 1, s), d = hash(i + 1, j + 1, s);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
/** Sharp crests between round hollows, 0 to 1. */
const COS = Float32Array.from({ length: 1024 }, (_, i) => Math.cos(i / 1024 * Math.PI * 2));
const ridge = (x: number, y: number, s: number) => 1 - Math.abs(2 * noise(x, y, s) - 1);

/** Beds of rock: thick and thin ones, some hard. For a height (metres) the height it is moved to, so that hard beds stand
 *  steep and soft ones lie back, and how hard it is there. */
export type Beds = { at: Float32Array; to: Float32Array; hard: Float32Array; step: number };
export function bedsFor(top: number, seed: number, thin: number): Beds {
  const step = top / 1024, n = 1025, at = new Float32Array(n), to = new Float32Array(n), hard = new Float32Array(n);
  let y = 0, k = 0; const edges: [number, number][] = [];
  while (y < top * 1.02) { const thick = thin * (0.5 + 2.6 * Math.pow(hash(k, 1, seed), 2.2)), h = hash(k, 2, seed); edges.push([y, k % 2 ? 0.55 + 0.45 * h : 0.35 * h]); y += thick * (k % 2 ? 0.9 : 1.15); k++; }
  // a hard bed takes up little of the slope's width, a soft one much: width by softness, then turned round
  let sum = 0, e = 0; const wide = new Float32Array(n);
  for (let i = 0; i < n; i++) { at[i] = i * step; while (e + 1 < edges.length && edges[e + 1][0] <= at[i]) e++; const next = edges[e + 1]?.[0] ?? Infinity, near = ease(0, step * 3, at[i] - edges[e][0]) * ease(0, step * 3, next - at[i]); hard[i] = edges[e][1] * (0.6 + 0.4 * near); sum += 1.3 - 1.22 * edges[e][1]; wide[i] = sum; }
  for (let i = 0, j = 0; i < n; i++) { const want = (i / (n - 1)) * sum; while (j < n - 1 && wide[j] < want) j++; to[i] = at[j]; }
  return { at, to, hard, step };
}

/** From every second place of a grid to all of them, smoothly: a slope must not show the coarser grid's facets. */
function* finer(from: Float32Array, w: number, d: number, W: number, D: number): Generator<void, Float32Array, void> {
  const half = new Float32Array(W * d), out = new Float32Array(W * D);
  const at = (a: number, b: number, c: number, e: number) => (9 * (b + c) - a - e) / 16;
  for (let z = 0; z < d; z++) { const o = z * w; for (let x = 0; x < W; x++) { const i = x >> 1; half[z * W + x] = x & 1 ? at(from[o + Math.max(0, i - 1)], from[o + i], from[o + Math.min(w - 1, i + 1)], from[o + Math.min(w - 1, i + 2)]) : from[o + i]; } if (z % 32 === 31) yield; }
  for (let z = 0; z < D; z++) { const j = z >> 1, a = Math.max(0, j - 1) * W, b = j * W, c = Math.min(d - 1, j + 1) * W, e = Math.min(d - 1, j + 2) * W, o = z * W; if (z & 1) for (let x = 0; x < W; x++) out[o + x] = at(half[a + x], half[b + x], half[c + x], half[e + x]); else for (let x = 0; x < W; x++) out[o + x] = half[b + x]; if (z % 32 === 31) yield; }
  return out;
}
/** Furrows, coarsest first: how many to a height of the range, how deep in shares of it, and the grid that holds them. */
const FURROWS = [[1.7, 0.095, 4], [4.4, 0.034, 2], [10.5, 0.0095, 2], [24, 0.0030, 1]] as const;
/** Metres: a relief is cut no larger than this, or a mountain of 50 km would have gullies of 10. */
const TALLEST = 9000;

/** Works the relief out and looks at it from the front. */
export function* massif({ heights, step, rows, seed }: Crest): Generator<void, Side, void> {
  const W = heights.length; let top = 1; for (const h of heights) top = Math.max(top, h);
  const tall = Math.min(top, TALLEST), unit = 1 / tall; // sizes are shares of the range's height
  // the slope's own line: a smoothed crest, so that a small notch in it is a notch and not a valley. The `shoulder` keeps what is wider: were
  // every column as high as its own place on the crest, each tooth of it would run down to the foot as a fold, like a curtain
  const smooth = new Float32Array(W), shoulder = new Float32Array(W);
  for (const [to, share] of [[smooth, 0.16], [shoulder, 0.06]] as const) { const reach = Math.max(1, Math.round(share * tall / step)); let sum = 0; for (let i = -reach; i <= reach; i++) sum += heights[clamp(i, 0, W - 1)]; for (let x = 0; x < W; x++) { to[x] = sum / (2 * reach + 1); sum += heights[clamp(x + reach + 1, 0, W - 1)] - heights[clamp(x - reach, 0, W - 1)]; } }
  const RUN = 2.05, stepIn = Math.max(step * 1.25, top * RUN / 420), D = Math.ceil(top * RUN * 1.2 / stepIn) + 4;
  const beds = bedsFor(top, seed + 3, tall * 0.085), thin = bedsFor(top, seed + 4, tall * 0.022), read = (t: Float32Array, y: number) => { const p = clamp(y / beds.step, 0, 1023.99), i = p | 0; return t[i] + (t[i + 1] - t[i]) * (p - i); };
  // the slope: flat out on the plain, 20 degrees where rubble lies, then steeper to the rim, then the flat top. A few large
  // buttresses stand out of it; between them the slope lies back. All that is large is worked out on a grid four times as coarse
  let wide = 4, w = Math.ceil(W / wide) + 2, d = Math.ceil(D / wide) + 2, field: Float32Array = new Float32Array(w * d);
  for (let x = 0; x < w; x++) {
    const full = Math.min(W - 1, x * wide), crest = Math.max(heights[full], 0.5), body = Math.max(1, 0.25 * shoulder[full] + 0.75 * smooth[full]), run = RUN * body, X = x * wide * step * unit;
    for (let z = 0; z < d; z++) {
      const Z = z * wide * stepIn * unit, bent = X + 0.22 * (noise(X * 1.7, Z * 1.7, seed + 5) - 0.5) + 0.07 * (noise(X * 5.1, Z * 5.1, seed + 6) - 0.5), s0 = z * wide * stepIn / run - 0.12; // buttresses need room before the foot
      const big = Math.pow(ridge(bent * 0.80, 0.5 + Z * 0.25, seed + 11), 1.2), mid = ridge(bent * 1.9 + 0.5 * big, 3 + Z * 0.5, seed + 12);
      const s = s0 + (0.30 * (big - 0.5) + 0.12 * (mid - 0.5)) * Math.min(1, tall / body) * ease(-0.10, 0.25, s0) * (1 - 0.8 * ease(0.75, 1.05, s0)), t = clamp(s);
      const y = t < 0.42 ? 0.62 * t + 0.24 * t * t : 0.302736 + (t - 0.42) * 0.8216 + 0.62 * (t - 0.42) * (t - 0.42);
      const share = Math.min(1, y / 0.98785); field[z * w + x] = share * (shoulder[full] + (crest - shoulder[full]) * ease(0.62, 1, share));
    }
    if (x % 4 === 3) yield;
  }
  // water, wind and falling rock: furrows that run downhill, each finer set down the sides of the one before, so they branch
  for (let k = 0; k < FURROWS.length; k++) {
    const [often, share, grid] = FURROWS[k], deep = share * tall;
    while (wide > grid) { const W2 = wide === 2 ? W : w * 2 - 3, D2 = wide === 2 ? D : d * 2 - 3; field = yield* finer(field, w, d, W2, D2); w = W2; d = D2; wide /= 2; yield; }
    const next = new Float32Array(field), dx = step * wide, dz = stepIn * wide, long = dx * unit * often, into = dz * unit * often, column = new Float64Array(9), across = new Float64Array(9), back = new Float64Array(9), back2 = new Float64Array(9); // the middles about a place that can reach it: column, place in it, how far behind
    for (let z = 0; z < d; z++) {
      const up = Math.min(d - 1, z + 1) * w, dn = Math.max(0, z - 1) * w, o = z * w, pz = z * into, cz = Math.floor(pz); let held = NaN, some = 0;
      for (let x = 0; x < w; x++) {
        const i = o + x; if (field[i] < 1) continue;
        const gx = (field[o + Math.min(w - 1, x + 1)] - field[o + Math.max(0, x - 1)]) / (2 * dx), gz = (field[up + x] - field[dn + x]) / (2 * dz), g = Math.sqrt(gx * gx + gz * gz), amount = ease(0.10, 0.55, g) * Math.min(1, smooth[Math.min(W - 1, x * wide)] * unit * 1.4) * (0.25 + 1.2 * ease(0.32, 0.72, noise(x * long * 0.24, field[i] * unit * 2.6 * (1 + 0.5 * k), seed + 50 + k))); // not every wall is cut alike, nor from top to bottom: some stand whole
        if (amount <= 0) continue;
        const sx = -gz / g * 870.4, sz = gx / g * 870.4, px = x * long + 1.5 * (noise(x * long * 0.45, field[i] * unit * 3.2 * (1 + k), seed + 60 + k) - 0.5), cx = Math.floor(px); let c = 0, q = 0; // 0.85 waves a cell, in 1024ths
        if (cx !== held) { // the same for every place between two cells' edges
          held = cx; some = 0; for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) { const r = hash(cx + a, cz + b, seed + 40 + k), vz = pz - cz - b - 0.1 - 0.8 * (r * 4096 % 1), v2 = vz * vz; if (1 - v2 * 0.60 <= 0) continue; column[some] = a; across[some] = 0.8 * r; back[some] = vz; back2[some++] = v2; }
        }
        for (let n = 0; n < some; n++) {
          const vx = px - cx - column[n] - 0.1 - across[n], near = 1 - (vx * vx + back2[n]) * 0.60; if (near <= 0) continue;
          const f = near * near * near, j = Math.floor(vx * sx + back[n] * sz); c += f * COS[j & 1023]; q += f * COS[(j + 256) & 1023];
        }
        const size = Math.sqrt(c * c + q * q), wave = size > 1e-6 ? c / size * Math.min(1, size * 2.2) : 0; // 1 on a rib, -1 in a furrow
        next[i] = Math.max(0, field[i] + deep * amount * (wave > 0 ? 0.75 : 1.15) * wave);
      }
      yield;
    }
    field = next;
  }
  const loose = new Float32Array(W * D), leans = new Float32Array(W), swells = new Float32Array(W);
  // beds: hard ones stand as cliffs right round the buttresses, soft ones lie back under them
  for (let x = 0; x < W; x++) {
    const crest = Math.max(heights[x], 0.5), X = x * step * unit, here = 0.8 + 0.25 * noise(X * 1.7, 5.5, seed + 21), swell = swells[x] = 1 + 0.5 * (noise(X * 0.33, 9.5, seed + 26) - 0.5); // beds dip and sag, and are thicker in one place than in another
    const lean = leans[x] = tall * (0.24 * (noise(X * 0.27, 2.5, seed + 22) - 0.5) + 0.06 * (noise(X * 0.95, 7.5, seed + 27) - 0.5) + 0.022 * (noise(X * 2.1, 3.5, seed + 24) - 0.5));
    for (let z = 0; z < D; z++) {
      const i = z * W + x, m = field[i], wear = ease(0.16, 0.42, m / Math.max(shoulder[x], 0.5)) * here * (1 - ease(0.94, 0.995, m / crest)); if (wear <= 0) { field[i] = clamp(m, 0, crest); continue; }
      const tilt = lean + 0.010 * tall * (noise(X * 5, z * stepIn * unit * 5, seed + 23) - 0.5);
      const q = m * swell + tilt, y = m + (read(beds.to, q) - q) / swell * wear, p = y * swell + tilt;
      field[i] = clamp(y + 0.8 * (read(thin.to, p) - p) / swell * wear, 0, crest);
    }
    if (x % 4 === 3) yield;
  }
  // rubble falls from the foot of a cliff and lies at its angle of rest, wider the further down: from the back to the front,
  // each place is at least as high as the one behind it less that slope; how much lies there differs along the range
  const rest = Math.tan(31 * Math.PI / 180) * stepIn, side = Math.tan(31 * Math.PI / 180) * Math.hypot(stepIn, step);
  const heap = new Float32Array(field), down = new Float32Array(W).fill(1), least = new Float32Array(W), next = Math.tan(31 * Math.PI / 180) * step;
  for (let z = D - 2; z >= 0; z--) {
    for (let x = 0, i = (z + 1) * W; x < W; x++, i++) least[x] = Math.max(heap[i] - rest * down[x], x ? heap[i - 1] - side * down[x] : 0, x < W - 1 ? heap[i + 1] - side * down[x] : 0);
    // sideways as well, or a cone would end in a straight edge
    for (let x = 1; x < W; x++) least[x] = Math.max(least[x], least[x - 1] - next * down[x]);
    for (let x = W - 2; x >= 0; x--) least[x] = Math.max(least[x], least[x + 1] - next * down[x]);
    for (let x = 0; x < W; x++) {
      const i = z * W + x, X = x * step * unit, from = least[x];
      const most = 0.05 * smooth[x] * (0.1 + 1.6 * noise(X * 3.1, z * stepIn * unit * 1.2, seed + 31)) * (1 - 0.75 * ease(0.45, 0.85, field[i] / Math.max(1, smooth[x])));
      const h = Math.min(Math.max(field[i], from), field[i] + most), lies = 0.62 + 0.7 * noise(X * 9, z * stepIn * unit * 9, seed + 33); down[x] = lies; // not all rubble lies at one angle
      loose[i] = h - field[i]; heap[i] = h;
    }
    yield;
  }
  // and is rounded where two cones meet
  for (let z = 1; z < D - 1; z++) { if (z % 8 === 0) yield; for (let x = 1; x < W - 1; x++) { const i = z * W + x, much = 0.8 * clamp(loose[i] / (0.006 * tall)); field[i] = heap[i] + much * ((heap[i - 1] + heap[i + 1] + heap[i - W] + heap[i + W]) * 0.17 + (heap[i - W - 1] + heap[i - W + 1] + heap[i + W - 1] + heap[i + W + 1]) * 0.08 - heap[i]); } }
  // the foot runs out on the plain instead of standing on it as a step
  for (let z = 0; z < Math.min(D, 40); z++) for (let x = 0, most = z * stepIn * 0.42; x < W; x++) field[z * W + x] = Math.min(field[z * W + x], most);
  // how open a place is: against the mean of what lies about it, at two sizes
  const open = new Float32Array(W * D);
  for (const [size, weight] of [[0.035, 0.45], [0.13, 0.55]] as const) {
    const rx = Math.max(1, Math.round(size * tall / step)), rz = Math.max(1, Math.round(size * tall / stepIn)), a = new Float32Array(W * D), b = new Float32Array(W * D);
    for (let z = 0; z < D; z++) { let sum = 0; const o = z * W; for (let i = -rx; i <= rx; i++) sum += field[o + clamp(i, 0, W - 1)]; for (let x = 0; x < W; x++) { a[o + x] = sum / (2 * rx + 1); sum += field[o + Math.min(W - 1, x + rx + 1)] - field[o + Math.max(0, x - rx)]; } if (z % 32 === 31) yield; }
    yield;
    for (let x = 0; x < W; x++) { let sum = 0; for (let i = -rz; i <= rz; i++) sum += a[clamp(i, 0, D - 1) * W + x]; for (let z = 0; z < D; z++) { b[z * W + x] = sum / (2 * rz + 1); sum += a[Math.min(D - 1, z + rz + 1) * W + x] - a[Math.max(0, z - rz) * W + x]; } if (x % 64 === 63) yield; }
    for (let i = 0; i < W * D; i++) { open[i] += weight * clamp(0.5 + 1.15 * (field[i] - b[i]) / (size * tall)); if (i % 65536 === 65535) yield; }
    yield;
  }
  // from the front: going into the range, a column shows whatever is higher than all before it
  const n = W * rows, out: Side = { width: W, rows, along: new Float32Array(n), into: new Float32Array(n), deep: new Float32Array(n), rubble: new Float32Array(n), open: new Float32Array(n), bed: new Float32Array(n), field, fieldDeep: D, step, stepIn, crest: new Float32Array(W) };
  // a wall comes from two or three steps into the range, so a furrow would run straight down all of it, like the teeth of a comb. Broken rock
  // stands out and lies back from place to place up the wall as well: metres into the range
  const block = Math.max(0.030 * tall, 5 * step), chip = Math.max(0.011 * tall, 2.5 * step);
  const breaks = (x: number, y: number) => 0.85 * block * (noise(x / block, y / block * 1.3, seed + 71) - 0.5) + 0.60 * chip * (noise(x / chip, y / chip * 1.3, seed + 72) - 0.5);
  for (let x = 0; x < W; x++) {
    let most = 0; for (let z = 0; z < D; z++) most = Math.max(most, field[z * W + x]);
    out.crest[x] = most = Math.max(most, 0.5);
    let z = 0; const l = Math.max(0, x - 1), r = Math.min(W - 1, x + 1), wide = (r - l) * step;
    for (let row = 0; row < rows; row++) {
      const y = (row + 0.5) / rows * most; while (z < D - 1 && field[z * W + x] < y) z++;
      const i = z * W + x, before = z ? field[i - W] : 0, t = field[i] > before ? clamp((y - before) / (field[i] - before)) : 1, o = row * W + x, p = Math.max(0, z - 1) * W;
      const slope = (f: Float32Array, at: number) => (f[at + r] - f[at + l]) / wide;
      out.along[o] = slope(field, p) * (1 - t) + slope(field, z * W) * t;
      out.into[o] = (field[i] - before) / stepIn;
      out.deep[o] = (z - 1 + t) * stepIn;
      out.open[o] = z ? open[i - W] * (1 - t) + open[i] * t : open[i];
      const wall = ease(0.9, 2.2, out.into[o]);
      if (wall > 0) {
        const X = x * step, e = 0.4 * chip, w = breaks(X, y), wx = wall * (breaks(X + e, y) - w) / e, wy = wall * (breaks(X, y + e) - w) / e, was = out.into[o], now = 1 / Math.max(0.08, 1 / was + wy);
        out.along[o] = now * (out.along[o] / was - wx); out.into[o] = now; out.deep[o] += wall * Math.min(w, 0.2 * w); // what lies back is not dark all over
      }
      const steep = Math.hypot(out.along[o], out.into[o]); // no loose stone stays on what is steeper than it lies
      out.rubble[o] = Math.max(ease(0.008 * tall, 0.03 * tall, loose[i]) * (1 - ease(0.68, 1.0, steep)), 1 - ease(0.02, 0.08 + 0.16 * noise(x * step * unit * 2.4, 6.5, seed + 34), y / tall));
      out.bed[o] = (0.62 * read(beds.hard, y * swells[x] + leans[x]) + 0.38 * read(thin.hard, y * swells[x] + leans[x])) * (0.25 + 0.95 * noise(x * step * unit * 1.1, y * unit * 4, seed + 25));
    }
    if (x % 4 === 3) yield;
  }
  return out;
}

/** How much of the sun reaches each place of the side, 0 to 1. `sun`: towards it, along the range (to the right), up, and into
 *  the range (negative: it stands on the viewer's side); one direction for a stretch of columns, for a range goes round the eye. */
export function* sunlit(s: Relief, sun: (x: number) => readonly [number, number, number], out: Uint8Array): Generator<void, void, void> {
  const { width: W, rows, field, fieldDeep: D, step, stepIn } = s;
  for (let x = 0; x < W; x++) {
    const [ax, up, az] = sun(x), flat = Math.hypot(ax, az) || 1e-6, rise = up / flat, dx = ax / flat / step, dz = az / flat / stepIn, soft = Math.tan(1.1 * Math.PI / 180);
    for (let row = 0; row < rows; row++) {
      const o = row * W + x, y = (row + 0.5) / rows * s.crest[x], z0 = s.deep[o] / stepIn; let lit = 1, go = Math.max(step, stepIn) * 1.5;
      if (up <= 0) lit = 0;
      else for (let k = 0; k < 40 && lit > 0; k++) {
        const px = x + dx * go, pz = z0 + dz * go; if (px < 0 || px >= W - 1 || pz < 0 || pz >= D - 1) break;
        const i = px | 0, j = pz | 0, u = px - i, v = pz - j, q = j * W + i, h = (field[q] * (1 - u) + field[q + 1] * u) * (1 - v) + (field[q + W] * (1 - u) + field[q + W + 1] * u) * v;
        const over = (y + rise * go - h) / go; if (over < soft) lit = Math.min(lit, clamp((over + soft) / (2 * soft)));
        go *= 1.16; go += step * 0.5;
      }
      out[o] = Math.round(lit * 255);
    }
    if (x % 16 === 15) yield;
  }
}
