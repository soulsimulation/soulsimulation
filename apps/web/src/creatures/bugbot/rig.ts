// The bugbot's bones: where they stand, how the legs reach a foot, and (walk.ts) how they move.
// Metres, +Y up, facing +Z; +X is the body's own left. The root is the ground point under the body.
import { add, clamp, cross, dot, euler, frame, len, mad, mul, sub, times, undo, unit, type V } from './math.ts';

export type Leg = { id: string; side: number; hip: V; foot: V; long: number; lean: number };
/** One leg: where it leaves the body, where its foot stands, and its own small differences (a made thing, not a copy). */
export const LEGS: Leg[] = [
  { id: 'front-left', side: 1, hip: [0.041, 0.150, 0.046], foot: [0.104, 0, 0.150], long: 1.00, lean: 0.10 },
  { id: 'middle-left', side: 1, hip: [0.052, 0.147, -0.008], foot: [0.172, 0, -0.004], long: 1.03, lean: 0.02 },
  { id: 'back-left', side: 1, hip: [0.040, 0.150, -0.058], foot: [0.112, 0, -0.142], long: 1.02, lean: -0.06 },
  { id: 'front-right', side: -1, hip: [-0.041, 0.150, 0.045], foot: [-0.100, 0, 0.153], long: 1.01, lean: 0.08 },
  { id: 'middle-right', side: -1, hip: [-0.052, 0.147, -0.010], foot: [-0.170, 0, -0.012], long: 0.99, lean: 0.04 },
  { id: 'back-right', side: -1, hip: [-0.040, 0.150, -0.057], foot: [-0.117, 0, -0.138], long: 1.00, lean: -0.05 },
];
export const FEMUR = 0.076, TIBIA = 0.112, TARSUS = 0.054;
export const HEAD = [0, 0.262, 0.117];
export const BODY = [0, 0.185, -0.01];
export const ANTENNA_BONES = 4;

/** The clay foot curls up at its end; its lowest point lies this far above the bone's end. */
export const SOLE = 0.0026;
/** The three frames of a leg from its hip to a foot point, x along each segment and y on its outer (upper) side.
 *  The foot segment keeps its slant; the upper two bend at a knee that stays up. */
export function reach(leg: Leg, hip: V, foot: V, toe = 0) {
  const flat = unit([foot[0] - hip[0], 0, foot[2] - hip[2]]), up = [0, 1, 0];
  const slant = 0.20 + toe, L1 = FEMUR * leg.long, L2 = TIBIA * leg.long, L3 = TARSUS * leg.long;
  const down = unit(add(mul(flat, Math.sin(slant)), mul(up, -Math.cos(slant))));
  const tip = mad(foot, up, -SOLE), ankle = mad(tip, down, -L3);
  const d = sub(ankle, hip), D = clamp(len(d), Math.abs(L1 - L2) + 1e-4, L1 + L2 - 1e-4), dir = unit(d);
  const a = (L1 * L1 - L2 * L2 + D * D) / (2 * D), h = Math.sqrt(Math.max(0, L1 * L1 - a * a));
  const side = unit(cross(up, flat)), lift = unit(add(cross(dir, side), mul(side, leg.lean * leg.side)));
  const rise = unit(sub(lift, mul(dir, dot(lift, dir)))), sign = rise[1] < 0 ? -1 : 1;
  const knee = add(mad(hip, dir, a), mul(rise, h * sign));
  const bone = (from: V, to: V) => { const x = unit(sub(to, from)), z = unit(cross(x, mad(up, flat, 0.9))), y = cross(z, x); return frame(from, x, y, z); };
  return { femur: bone(hip, knee), tibia: bone(knee, ankle), tarsus: bone(ankle, tip), knee, ankle, stretch: len(d) / (L1 + L2) };
}

/** Bone list, parents first. Each has its frame in the standing pose, in the model's space. */
export type Bone = { name: string; parent: number; bind: V };
export function bones(antenna: (side: number, t: number) => V): Bone[] {
  const out: Bone[] = [
    { name: 'root', parent: -1, bind: euler(0, 0, 0) },
    { name: 'body', parent: 0, bind: frame(BODY, [1, 0, 0], [0, 1, 0], [0, 0, 1]) },
    { name: 'head', parent: 1, bind: frame(HEAD, [1, 0, 0], [0, 1, 0], [0, 0, 1]) },
  ];
  for (const side of [1, -1]) {
    let parent = 2;
    for (let k = 0; k < ANTENNA_BONES; k++) {
      const p = antenna(side, k / ANTENNA_BONES);
      out.push({ name: `antenna-${side > 0 ? 'left' : 'right'}-${k + 1}`, parent, bind: frame(p, [1, 0, 0], [0, 1, 0], [0, 0, 1]) });
      parent = out.length - 1;
    }
  }
  for (const leg of LEGS) {
    const r = reach(leg, leg.hip, leg.foot);
    let parent = 1;
    for (const part of ['femur', 'tibia', 'tarsus'] as const) { out.push({ name: `${leg.id}-${part}`, parent, bind: r[part] }); parent = out.length - 1; }
  }
  return out;
}
/** Frames relative to each bone's parent. */
export const local = (list: Bone[], world: V[]) => list.map((b, i) => (b.parent < 0 ? world[i] : times(undo(world[b.parent]), world[i])));
