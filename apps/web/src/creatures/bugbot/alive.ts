// What a bugbot does with itself while it stands: it looks about and tilts its head, looks up now and then, feels with its
// antennae, leans from legs to legs and sometimes shakes its shell. All of it follows from the time and the body's number,
// nothing is kept between two pictures: the same moment always looks the same. The feet are not here, walk.ts holds them.
import { clamp, smooth } from './math.ts';
import { ANTENNA_BONES } from './rig.ts';

export const chance = (seed: number, a: number, b = 0) => { let h = Math.imul(seed | 0, 0x9e3779b1) ^ Math.imul(a | 0, 0x85ebca77) ^ Math.imul(b | 0, 0xc2b2ae35); h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d); h = Math.imul(h ^ (h >>> 12), 0x297a2d39); return ((h ^ (h >>> 15)) >>> 0) / 4294967296; };

/** Metres and radians in the body's own space at size 1; a pitch below 0 looks up. */
export type Alive = { head: [number, number, number]; /** x, y, z, then yaw, pitch, roll. */ body: [number, number, number, number, number, number]; /** Each joint of the left feeler, then of the right: ahead, and to the left. */ feelers: number[] };

/** How far a sprung thing has come `x` seconds after it was let go, 0 to about 1: `w` how fast, `d` how much it swings past. */
const come = (x: number, w: number, d: number) => { if (x <= 0) return 0; const q = w * Math.sqrt(1 - d * d), e = Math.exp(-d * w * x); return 1 - e * (Math.cos(q * x) + d * w / q * Math.sin(q * x)); };
/** A thing that rests at one aim, then goes to the next: about one every `every` seconds, never quite in time. */
function rests(seed: number, own: number, t: number, every: number, aim: (k: number) => number[], w: number, d: number): number[] {
  const phase = t / every + chance(seed, own) * 64, begin = (k: number) => (k + 0.56 * chance(seed, own + 1, k)) * every, now = Math.floor(phase), past = phase * every;
  const out = aim(now - 4); let from = out.slice();
  for (let k = now - 3; k <= now; k++) { const to = aim(k), u = come(past - begin(k), w, d); to.forEach((v, i) => { out[i] += (v - from[i]) * u; }); from = to; }
  return out;
}

/** One look of the head: where to, how tilted. One in five goes up, and is held through the next. */
function look(seed: number, k: number): number[] {
  const up = (n: number) => chance(seed, 201, n) < 0.2, a = up(k - 1) && !up(k) ? k - 1 : k, side = chance(seed, 202, a) * 2 - 1;
  if (up(a)) return [0.28 * side, -0.58 - 0.16 * chance(seed, 203, a), 0.14 * (chance(seed, 204, k) * 2 - 1)];
  const tilt = chance(seed, 205, k) < 0.42 ? (chance(seed, 206, k) < 0.5 ? -1 : 1) * (0.16 + 0.16 * chance(seed, 207, k)) : 0;
  return [0.52 * Math.sign(side) * Math.pow(Math.abs(side), 0.7), 0.13 * (chance(seed, 203, k) * 2 - 1) + 0.03, tilt];
}
const head = (seed: number, t: number) => rests(seed, 210, t, 2.3, (k) => look(seed, k), 9, 0.72);

export function alive(seed: number, t: number): Alive {
  const h = head(seed, t), before = head(seed, t - 0.09), slow = head(seed, t - 0.22), wave = (n: number) => chance(seed, n) * 2 * Math.PI;
  // The weight goes over to one side and to the front or the back, and stays there a while.
  const [x, z] = rests(seed, 220, t, 4.6, (k) => { const s = chance(seed, 221, k) * 2 - 1; return [0.011 * Math.sign(s) * (0.35 + 0.65 * Math.abs(s)), 0.009 * (chance(seed, 222, k) * 2 - 1)]; }, 4.2, 0.8);
  // A shake of the shell: dry and short, at most one in some ten seconds.
  const turn = t / 11 + chance(seed, 230) * 64, k = Math.floor(turn), s = (turn - k) * 11 - 1 - 7.5 * chance(seed, 231, k), long = 0.85, on = chance(seed, 232, k) < 0.7 && s > 0 && s < long;
  const swell = on ? smooth(0, 0.16, s) * smooth(long, 0.25, s) : 0, shake = swell * Math.sin(2 * Math.PI * 5.2 * s), late = swell * Math.sin(2 * Math.PI * 5.2 * s - 1.1);
  const breath = Math.sin(t * (1.5 + 0.3 * chance(seed, 240)) + wave(241)), up = clamp(-h[1] / 0.65);
  const feelers: number[] = [];
  for (const side of [0, 1]) {
    const sign = side ? -1 : 1, f1 = 1.1 + 0.35 * chance(seed, 250 + side), f2 = 0.7 + 0.3 * chance(seed, 252 + side);
    const feel = (v: number) => rests(seed, 260 + side * 10, v, 1.7, (n) => { const a = chance(seed, 262 + side * 10, n), b = chance(seed, 263 + side * 10, n); return [a < 0.45 ? 0.02 : 0.05 + 0.10 * a, (b * 2 - 1) * 0.10, a > 0.72 ? 1 : 0]; }, 8, 0.45);
    for (let n = 0; n < ANTENNA_BONES; n++) {
      // Each joint does what the one before it did, a little later: a feeler bends, it is not turned as a stick.
      const v = t - 0.075 * n, [ahead, out, taps] = feel(v), reach = 0.7 + 0.22 * n;
      const tap = taps * 0.045 * n / 3 * Math.sin(2 * Math.PI * 2.6 * v + wave(254 + side)), drag = h[0] - (n < 2 ? before[0] : slow[0]), nod = h[1] - (n < 2 ? before[1] : slow[1]);
      feelers.push(clamp(reach * ahead + 0.030 * Math.sin(f1 * v + wave(256 + side)) + tap - 0.16 * nod * reach - 0.05 * up, -0.4, 0.4),
        clamp(reach * out + sign * 0.02 + 0.026 * Math.sin(f2 * v + wave(258 + side)) - 0.16 * drag * reach + 0.06 * late * reach, -0.4, 0.4));
    }
  }
  return {
    // however long it looks at one thing, its head is never quite still
    head: [h[0] + 0.022 * Math.sin(0.9 * t + wave(242)), h[1] + 0.016 * Math.sin(1.3 * t + wave(243)), h[2] - 0.045 * late],
    body: [x, -0.0035 * Math.abs(x) / 0.011 + 0.0012 * breath + 0.003 * up, z + 0.004 * shake * 0.5, 0.13 * slow[0] + 0.012 * shake, 0.10 * slow[1] + 1.6 * z + 0.004 * breath, -2.4 * x + 0.055 * shake + 0.08 * slow[2]],
    feelers,
  };
}
