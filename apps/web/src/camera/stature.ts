// #11381: how high a body's head and chest are now, by its posture. Every part of Broadcast's camera asks here: a Soul that
// sits or lies was framed as if it stood, its head at the bottom edge of the picture. Plain numbers, no page, no three.js.
import type { Vec3 } from './planner/subject.ts';

/** Over the point where a body is (the floor under it, seated too), metres. `head`: the top of its head; `size`: what a picture of it
 *  is measured by; `long`: how far it reaches to each side of that point along `along` (a unit vector over the ground: x, z), when it lies. */
export type Stature = { head: number; size: number; long: number; along: readonly [number, number] };
export const STANDS: Stature = { head: 1.75, size: 1.75, long: 0, along: [1, 0] };
/** A seat's own height where nobody says it, and over the seat: a sitting body, one curled up asleep, a lying one. */
const SEAT = 0.45, OVER = { sits: 0.9, curled: 0.85, lies: 0.3 }, LONG = 0.9;
/** A low body is shown with the ground round it: its picture is measured as if it were this tall. */
const LEAST = 1.2;
/** Metres a second a head goes at most as its body sits down, lies down or gets up. */
const PACE = 0.9;

const LIES = /^(lie|nap|stargaze|pushups|situps)$/, NO_SEAT = /swim|tread/;
type Posed = { activity?: unknown; yaw?: number; state?: Readonly<Record<string, unknown>> | null };

/** From what the world and the drawn figure say of its posture, never from its kind. (`sleep`: asleep on the ground, sitting;
 *  in a bed it lies, on a chair it sits.) */
export function stature(e: Posed | null | undefined): Stature {
  const act = typeof e?.activity === 'string' ? e.activity.replace(/^mars:/, '') : '', base = e?.state?.baseActivity, h = e?.state?.seatHeight, seat = typeof h === 'number' && h >= 0 && h <= 1.2 ? h : null;
  const low = (head: number, lies = false): Stature => ({ head, size: Math.max(LEAST, head), long: lies ? LONG : 0, along: lies && typeof e?.yaw === 'number' ? [Math.cos(e.yaw), Math.sin(e.yaw)] : [1, 0] });
  if (LIES.test(act)) return low((seat ?? 0) + OVER.lies, true);
  if (act === 'sleep') return low(OVER.curled);
  if (act === 'sit-ground' || base === 'sit-ground') return low(OVER.sits);
  if (act === 'sit' || (base === 'sit' && !NO_SEAT.test(act))) return low((seat ?? SEAT) + OVER.sits);
  return STANDS;
}

/** A subject's height as a share of a standing body's, for a low one; 1 for every other. */
export const low = (height: number): number => Math.min(1, height / STANDS.head);
/** Where a body in a room is looked for, over its feet: standing, and at a thing it uses, where it mostly sits. */
export const SOUGHT = { stands: [1.5, 1.15], sits: [1.2, 0.95] };
/** A height that belongs to a standing body 1.75 m tall (its chest at 1.2 m, say), on this one. */
export const on = (s: Stature | undefined, height: number): number => (s ? (height * s.head) / STANDS.head : height);
/** Its two ends over the ground, when it lies, else the point where it is. */
export const ends = (s: Stature | undefined, p: readonly number[]): Vec3[] => (s && s.long > 0.05 ? [1, -1].map((k): Vec3 => [p[0] + k * s.long * s.along[0], p[1], p[2] + k * s.long * s.along[1]]) : [[p[0], p[1], p[2]]]);

/** The statures of the Souls filmed, frame by frame: a body that sits down, lies down or gets up does so over a while. */
export class Statures {
  private readonly now = new Map<string, { s: Stature; t: number }>();
  of(id: string, e: Posed | null | undefined, t: number): Stature {
    const want = stature(e), was = this.now.get(id), dt = was ? t - was.t : Infinity;
    if (was && dt === 0) return was.s;
    let s = want;
    if (was && dt > 0 && dt < 0.5 && (was.s.head !== want.head || was.s.long !== want.long || was.s.size !== want.size)) {
      const go = (a: number, b: number) => a + Math.max(-PACE * dt, Math.min(PACE * dt, b - a));
      s = { head: go(was.s.head, want.head), size: go(was.s.size, want.size), long: go(was.s.long, want.long), along: want.long ? want.along : was.s.along };
    }
    if (this.now.size > 200) for (const [k, v] of this.now) if (t - v.t > 1) this.now.delete(k);
    this.now.set(id, { s, t });
    return s;
  }
}
