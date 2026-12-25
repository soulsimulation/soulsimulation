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
const DEG = Math.PI / 180, STEP_DEG = 0.25;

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

/** `body`: how high the range stands at a bearing, metres, without its peaks and notches. `mean`: the height its crest has on average. */
export function reliefOf(r: Rising, body: (bearing: number) => number, mean: number): Relief {
  const columns = Math.max(8, Math.ceil((r.to - r.from) / STEP_DEG)) + 1, rows = r.front ? 6 : 10, along = ((r.to - r.from) * DEG * r.d) / (columns - 1);
  const DEEP = r.front ? 14 : 28, wide = r.h * (r.front ? 5 : 3.6), into = wide / (DEEP - 1), size = Math.max(1100, r.h * 1.35);   // `size`: metres from one great spur to the next
  const H = new Float32Array(columns * DEEP), R = new Float32Array(columns * DEEP), eye = r.h * 0.2;   // looked at from a little above the plain
  const cut = Math.min(0.9, 0.36 + r.rough * 1.1);
  for (let c = 0; c < columns; c++) {
    const tall = body(r.from + ((r.to - r.from) * c) / (columns - 1)), X = (c * along) / size;
    for (let k = 0; k < DEEP; k++) {
      const s = k / (DEEP - 1), Z = (k * into) / size, bend = 1.5 * (noise(X * 0.7, Z * 0.9, r.seed + 5) - 0.5), x = X + bend, z = Z - 0.5 * bend;
      // great spurs run down towards the eye, lesser ones branch off them, and with every size smaller the cuts are finer
      const great = crested(x, z * 0.5, r.seed + 11), less = crested(x * 2.3 + great * 0.5, z * 1.5, r.seed + 12), fine = crested(x * 5.3 + less * 0.4, z * 3.7, r.seed + 13), least = crested(x * 10.7, z * 7.3, r.seed + 14);
      const ridge = 0.34 * great * great + 0.36 * less * less * (0.35 + 0.65 * great) + 0.20 * fine * (0.35 + 0.65 * less) + 0.08 * least;
      const t = Math.max(0, Math.min(1, (s + 0.42 * (great - 0.5) * ease(0, 0.2, s) + 0.14 * (less - 0.5) * ease(0, 0.3, s)) / 0.78)), rise = 0.35 * t + 0.65 * t * t * (1.6 - 0.6 * t);   // where a spur is, the slope begins nearer; it grows steeper upward
      R[c * DEEP + k] = ridge; H[c * DEEP + k] = k ? tall * rise * (1 - cut + cut * 1.7 * ridge) : 0;
    }
  }
  const seen = new Float32Array(DEEP), crest = new Float32Array(columns); let sum = 0;
  const look = (c: number, k: number) => { const far = 1 + (k * into) / r.d; return (H[c * DEEP + k] - eye) / far + eye; };
  for (let c = 0; c < columns; c++) { let top = 0; for (let k = 1; k < DEEP; k++) top = Math.max(top, look(c, k)); crest[c] = top; sum += top; }
  const grow = sum > 0 ? (mean * columns) / sum : 1;   // as high as the world says
  const n = columns * rows, out: Relief = { columns, rows, up: new Float32Array(n), along: new Float32Array(n), into: new Float32Array(n), deep: new Float32Array(n), high: new Float32Array(n), ridge: new Float32Array(n) };
  for (let c = 0; c < columns; c++) {
    const left = Math.max(0, c - 1), right = Math.min(columns - 1, c + 1), o = c * DEEP;
    for (let k = 0; k < DEEP; k++) seen[k] = k ? look(c, k) : 0;
    const slopes = (k: number): [number, number] => { const a = Math.max(0, k - 1), b = Math.min(DEEP - 1, k + 1); return [(grow * (H[right * DEEP + k] - H[left * DEEP + k])) / ((right - left) * along), (grow * (H[o + b] - H[o + a])) / ((b - a) * into)]; };
    for (let j = 0, k = 1; j < rows; j++) {
      const want = (crest[c] * j) / (rows - 1); while (k < DEEP - 1 && seen[k] < want) k++;   // the first ground that reaches so high is what the eye meets
      const t = seen[k] > seen[k - 1] ? Math.max(0, Math.min(1, (want - seen[k - 1]) / (seen[k] - seen[k - 1]))) : 1, a = slopes(k - 1), b = slopes(k), i = c * rows + j, m = (p: number, q: number) => p + (q - p) * t;
      out.up[i] = want * grow; out.along[i] = m(a[0], b[0]); out.into[i] = m(a[1], b[1]); out.deep[i] = (k - 1 + t) / (DEEP - 1);
      out.high[i] = (m(H[o + k - 1], H[o + k]) * grow) / r.h; out.ridge[i] = m(R[o + k - 1], R[o + k]);
    }
  }
  return out;
}
