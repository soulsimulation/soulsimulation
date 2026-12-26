// #10774: the relief of a mountain range that is only ever seen from far away. It is worked out once, when the world is built: a
// field of heights (along the range, and into it), then every column of it looked at from the front. What comes out is one sheet
// from the foot to the crest that says at each place how the ground slopes there and how far behind the foot it lies, so that
// the light of the hour falls on ridges and valleys, and a farther ridge stands in more air than the one before it.

/** A range as the panorama gives it: bearings, distance and height in metres, how much it is cut. */
export type Rising = { from: number; to: number; d: number; h: number; rough: number; seed: number; front?: boolean };
export type Relief = {
  /** Columns from the first bearing to the last, rows from the foot to the crest; everything below is column by column. */
  columns: number; rows: number;
  /** Metres up, as seen from the front at the range's distance. */
  up: Float32Array;
  /** Rise a metre: along the range (with the bearing), and into it. */
  along: Float32Array; into: Float32Array;
  /** 0 the foot, 1 as deep in as the range goes; true height above the plain as a share of the range's; 0 in a gully, 1 on a ridge. */
  deep: Float32Array; high: Float32Array; ridge: Float32Array;
};
/** Ranges less cut than this are walls: they have no valleys to show. */
export const WALL = 0.1;
const DEG = Math.PI / 180;

/** Places of a lattice in a shuffled order, and a value for each: looked up, not worked out, as a range asks a hundred thousand times. */
const ORDER = new Uint8Array(512), VALUE = new Float32Array(256);
for (let i = 0; i < 256; i++) ORDER[i] = i;
for (let i = 255, h = 0x2545f491; i >= 0; i--) { h = (Math.imul(h, 1664525) + 1013904223) | 0; const j = (h >>> 8) % (i + 1), t = ORDER[i]; ORDER[i] = ORDER[j]; ORDER[j] = t; VALUE[i] = (h >>> 0) / 4294967296; }
ORDER.copyWithin(256, 0, 256);
/** Smooth noise, 0 to 1. */
function noise(x: number, y: number, s: number): number {
  const i = Math.floor(x), j = Math.floor(y), f = x - i, g = y - j, u = f * f * (3 - 2 * f), v = g * g * (3 - 2 * g), p = ORDER[ORDER[s & 255] + (i & 255)], q = ORDER[ORDER[s & 255] + ((i + 1) & 255)], m = (j + (s >> 8)) & 255, n = (m + 1) & 255;
  const a = VALUE[ORDER[p + m]], b = VALUE[ORDER[q + m]], c = VALUE[ORDER[p + n]], d = VALUE[ORDER[q + n]];
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
/** Sharp crests between round hollows, 0 to 1. */
const crested = (x: number, y: number, s: number) => 1 - Math.abs(2 * noise(x, y, s) - 1);
const ease = (a: number, b: number, x: number) => { const t = Math.max(0, Math.min(1, (x - a) / (b - a))); return t * t * (3 - 2 * t); };

/** `line`: the crest that the world's page draws, metres at even steps from the first bearing to the last. It stays as it is, on every
 *  device the same mountains; the relief is what lies under it. */
export function reliefOf(r: Rising, line: Float32Array): Relief {
  const columns = line.length, rows = r.front ? 6 : 10, along = ((r.to - r.from) * DEG * r.d) / (columns - 1);
  const DEEP = r.front ? 14 : 28, wide = r.h * (r.front ? 5 : 3.6), into = wide / (DEEP - 1), size = Math.max(1100, r.h * 1.35);   // `size`: metres from one great spur to the next
  const H = new Float32Array(columns * DEEP), R = new Float32Array(columns * DEEP), S = new Float32Array(columns * DEEP), crest = new Float32Array(columns), eye = r.h * 0.2;   // looked at from a little above the plain
  const cut = Math.min(0.9, 0.36 + r.rough * 1.1);
  // the mountains' bodies follow the crest without its teeth: each of those would run down to the foot as a fold, like a curtain
  const reach = Math.min(columns, Math.max(1, Math.round((r.h * 0.45) / along))), body = new Float32Array(columns); let sum = 0;
  for (let c = -reach; c < columns; c++) { if (c + reach < columns) sum += line[c + reach]; if (c > reach) sum -= line[c - reach - 1]; if (c >= 0) body[c] = sum / (Math.min(columns - 1, c + reach) - Math.max(0, c - reach) + 1); }
  for (let c = 0; c < columns; c++) {
    const tall = body[c], X = (c * along) / size;
    for (let k = 0; k < DEEP; k++) {
      const s = k / (DEEP - 1), Z = (k * into) / size, bend = 1.5 * (noise(X * 0.7, Z * 0.9, r.seed + 5) - 0.5), x = X + bend, z = Z - 0.5 * bend;
      // great spurs run down towards the eye, lesser ones branch off them, and with every size smaller the cuts are finer
      const great = crested(x, z * 0.5, r.seed + 11), less = crested(x * 2.3 + great * 0.5, z * 1.5, r.seed + 12), fine = crested(x * 5.3 + less * 0.4, z * 3.7, r.seed + 13), least = crested(x * 10.7, z * 7.3, r.seed + 14);
      const ridge = 0.34 * great * great + 0.36 * less * less * (0.35 + 0.65 * great) + 0.20 * fine * (0.35 + 0.65 * less) + 0.08 * least;
      const t = Math.max(0, Math.min(1, (s + 0.42 * (great - 0.5) * ease(0, 0.2, s) + 0.14 * (less - 0.5) * ease(0, 0.3, s)) / 0.78)), rise = 0.35 * t + 0.65 * t * t * (1.6 - 0.6 * t);   // where a spur is, the slope begins nearer; it grows steeper upward
      const o = c * DEEP + k, y = k ? tall * rise * (1 - cut + cut * 1.7 * ridge) : 0; R[o] = ridge; H[o] = y;
      if (k) crest[c] = Math.max(crest[c], S[o] = (y - eye) / (1 + (k * into) / r.d) + eye);   // S: how high it stands in the picture
    }
  }
  let has = 0, wants = 0; for (let c = 0; c < columns; c++) { has += crest[c]; wants += line[c]; }
  const grow = has > 0 ? wants / has : 1, rest = line.map((y, c) => y - crest[c] * grow);   // `rest`: what each column is short of the crest it has to meet, or over it
  const n = columns * rows, out: Relief = { columns, rows, up: new Float32Array(n), along: new Float32Array(n), into: new Float32Array(n), deep: new Float32Array(n), high: new Float32Array(n), ridge: new Float32Array(n) };
  for (let c = 0; c < columns; c++) {
    const o = c * DEEP, left = Math.max(0, c - 1) * DEEP, right = Math.min(columns - 1, c + 1) * DEEP, wide2 = ((right - left) / DEEP) * along, across = grow / wide2, tooth = (rest[right / DEEP] - rest[left / DEEP]) / wide2;
    for (let j = 0, k = 1; j < rows; j++) {
      const want = (crest[c] * j) / (rows - 1); while (k < DEEP - 1 && S[o + k] < want) k++;   // the first ground that reaches so high is what the eye meets
      const p = k - 1, low = S[o + p], t = S[o + k] > low ? Math.max(0, Math.min(1, (want - low) / (S[o + k] - low))) : 1, u = 1 - t, i = c * rows + j, f = j / (rows - 1), a = Math.max(0, p - 1), b = Math.min(DEEP - 1, k + 1);
      out.up[i] = line[c] * f; out.deep[i] = (p + t) / (DEEP - 1); out.high[i] = ((H[o + p] * u + H[o + k] * t) * grow) / r.h; out.ridge[i] = R[o + p] * u + R[o + k] * t;
      out.along[i] = across * ((H[right + p] - H[left + p]) * u + (H[right + k] - H[left + k]) * t) + tooth * f * f;   // the crest's teeth end within the upper slope
      out.into[i] = (grow / into) * (((H[o + k] - H[o + a]) / (k - a)) * u + ((H[o + b] - H[o + p]) / (b - p)) * t);
    }
  }
  return out;
}
