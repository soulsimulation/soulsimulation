import type { WorldSample } from '../../../../apps/web/src/v2-engine/takes.ts';
import { postureKind, SIT_DOWN, STAND_UP, type PostureChange } from './posture-transition.ts';

/** The same seat clips and durations, retargeted from their attained fraction. */
export function seatTransition(c: PostureChange | undefined, activity: string, base?: string): { activity: 'sit-down' | 'stand-up'; since: number; end: number; fraction: number } | null {
  return seatPlan(c, activity, base, 0);
}

/** P5d D1b: of the seat clip's travel (0 standing, 1 seated), the share drawn while the world glides the body between its
 *  stand point and its seat; the rest is settling into (or leaning out of) the seat. */
const TRAVEL = 0.8;
/** #7742: how long a rise leans out of its seat after its contact (s), the clip's own time for its travel. A longer step
 *  off is drawn upright for the rest of it, and walked (#7746, take-gestures.ts `glideOf`). */
export const RISE_LEAN = TRAVEL * STAND_UP;
/** #11713: how late in a sit's glide its travel comes: 1 lowers the body evenly on the way, so beside the seat it was half seated and
 *  then slid onto it. By this the hips are still nearly as high as they stood at a chair's front edge, and come down over it no faster
 *  than one sits down (1.7 m/s at most; 2 let them drop). Both ends stay the world's own. */
const ONTO = 1.7;
const clamp01 = (x: number) => Math.max(0, Math.min(1, x));

function seatPlan(c: PostureChange | undefined, activity: string, base: string | undefined, offset: number): ReturnType<typeof seatTransition> {
  if (!c || c.age - offset < 0) return null;
  const age = c.age - offset;
  const from = postureKind(c.from, c.fromBase), to = postureKind(activity, base);
  if (from === to || !['stand', 'seat'].includes(from) || !['stand', 'seat'].includes(to)) return null;
  let start = from === 'seat' ? 1 : 0;
  if (c.before) {
    // Keep recorded ages immutable; the preceding change is sampled at this boundary.
    const origin = seatPlan(c.before, c.before.to, c.fromBase, c.age);
    if (origin) start = origin.fraction;
  }
  const entering = to === 'seat', duration = entering ? SIT_DOWN : STAND_UP;
  if (c.timing) {
    // P5d D1b: played over the world's record, not from the contact. A sit travels 0 .. 0.8 over [S, C], late (`ONTO`), and settles
    // 0.8 .. 1 over [C, E]; a rise leans 1 .. 0.8 in the seat over [S, C] and travels 0.8 .. 0 over [C, L]. A record
    // with no time in the seat (a sit cut before contact, gliding back) travels from where the clip had got to.
    // #7742: a rise's travel out of the seat (0.8 .. 0) takes at most the clip's own time for it: a longer step off (a
    // boat's, at walking pace, #6951) is drawn upright for the rest, never bent forward at seat height while the world
    // holds the body upright off its seat.
    const { start: s, contact: k } = c.timing, l = entering ? c.timing.land : Math.min(c.timing.land, k + RISE_LEAN);
    let q: number;
    if (entering) {
      const at = Math.max(start, TRAVEL);
      q = age < k && k > s ? start + (at - start) * clamp01((age - s) / (k - s)) ** ONTO : at + (1 - at) * (l > k ? clamp01((age - k) / (l - k)) : 1);
    } else {
      const at = k > s ? Math.min(start, TRAVEL) : start;
      q = age < k && k > s ? start + (at - start) * clamp01((age - s) / (k - s)) : at * (1 - (l > k ? clamp01((age - k) / (l - k)) : 1));
    }
    return { activity: entering ? 'sit-down' : 'stand-up', since: (entering ? q : 1 - q) * duration, end: Math.max(0, l), fraction: q };
  }
  const since = (entering ? start : 1 - start) * duration + age;
  return { activity: entering ? 'sit-down' : 'stand-up', since, end: (entering ? 1 - start : start) * duration,
    fraction: Math.max(0, Math.min(1, entering ? since / duration : 1 - since / duration)) };
}

/** #11264: a lying place a body goes into, and out of, over its edge (humans.ts `overTheEdge`): `up` m over the ground it stands on beside it, and
 *  `off` m from there. Higher than the least there is an edge at, no higher than one sits down on from the ground, and near: a boat's berth
 *  has a door, and is drawn as before. A place climbed into has its top hold for the ground (#11367). */
export const overAnEdge = (up: number, off: number): boolean => up > 0.15 && up < 1.1 && off <= 1.2;

type Climbs = { kind: string; climbed?: { drawn: readonly { from: number; to: number; p: WorldSample['p'] }[] } };
/** #11367: a body between a climb's top hold and the lying place it leads to is where it is drawn getting in or out: in the place, or on the hold.
 *  The world says where a body is every 0.2 s or so: from the first moment of such a while to its last it is there, and before and after where it was. */
export function offTheLine(samples: WorldSample[], moves: readonly Climbs[] | undefined): WorldSample[] {
  const ways = moves?.flatMap((m) => m.climbed?.drawn ?? []).filter((x) => x.from < x.to); if (!ways?.length) return samples;
  const at = (t: number): WorldSample | null => { // where the world has it, between two of its words
    const i = samples.findIndex((s) => s.at > t), a = samples[i - 1], b = samples[i]; if (!a || !b || b.seat) return null;
    if (a.seat) return moves!.some((m) => m.kind === 'rise' && m.climbed?.drawn.some((w) => w.from <= t && t <= w.to)) ? { ...b, at: t } : null; // (out of the place from the contact on, whenever the next word comes)
    const k = (t - a.at) / (b.at - a.at); return { ...a, at: t, p: a.p.map((v, n) => v + (b.p[n] - v) * k) as WorldSample['p'] };
  };
  const there = (s: WorldSample): WorldSample => { const w = s.seat ? undefined : ways.find((x) => x.from <= s.at && s.at < x.to); return w ? { ...s, p: [...w.p] } : s; };
  const ends = [...new Set(ways.flatMap((w) => [w.from - 1, w.from, w.to - 1, w.to]))].filter((t) => !samples.some((s) => s.at === t)).map(at).filter((s) => s !== null);
  return [...samples, ...ends].sort((a, b) => a.at - b.at).map(there);
}
