// A climb along a line of holds (#7373, #7453), as the take carries it: the world's record of the line and of when each
// limb takes a hold or lets go (a move record's field 11, source/move-record.ts), its line moved into the world frame,
// so the page draws each hand and foot on the hold the world names (mars/viewer/app/engine-view/hold-line-pose.ts). Pure.

import type { HoldLineRec } from './source/source.ts';
import type { HoldLineTake } from '../../../../mars/viewer/app/engine-view/hold-line-pose.ts';
import { holdFacing, RAMP, SWING } from '../../../../mars/viewer/app/engine-view/hold-line-pose.ts';
import { commonMove } from '../../../../mars/viewer/app/engine-view/own-drawings.ts';

/** One climb of a body: its record's start (world µs), its line in world mm (foot to top, then the place or the point at
 *  the foot), and its contacts. `ladder`: up or down a ladder link (#5563), not into or out of a place. */
export type HoldClimb = { start: number; line: [number, number, number][]; contacts: HoldLineRec['contacts']; ladder?: true; /** #11367: which way it goes, where the record of its feet stops short of the place */ up?: boolean; /** #11400: when it was given up on its way up, world µs, and the way it faces, from where it stood to the place (radians): from then on it goes down, still facing that way */ turned?: { at: number; faces: number } };

/** Whether a move is the climb of a ladder link (`sim::links` `Kind::move_name`). */
export const isLadderClimb = (move: string): boolean => commonMove(move) === 'climb';

/** A node's world transform: µm, unit quaternion [w, x, y, z]. */
type Mat = { p: readonly number[]; q: readonly number[] };

/** Vector `v` turned by unit quaternion `q` ([w, x, y, z]). */
function turn(q: readonly number[], v: readonly number[]): number[] {
  const [w, x, y, z] = q, [a, b, c] = v;
  const tx = 2 * (y * c - z * b), ty = 2 * (z * a - x * c), tz = 2 * (x * b - y * a);
  return [a + w * tx + (y * tz - z * ty), b + w * ty + (z * tx - x * tz), c + w * tz + (x * ty - y * tx)];
}

/** A move record's line of holds in the world frame (mm), or null when the copy cannot place its node. */
export function holdClimbFrom(start: number, h: HoldLineRec, world: (id: string) => Mat | null, ladder = false): HoldClimb | null {
  const w = world(h.on);
  if (!w) return null;
  const line = h.line.map((p) => { const v = turn(w.q, p); return [(w.p[0] + v[0]) / 1000, (w.p[1] + v[1]) / 1000, (w.p[2] + v[2]) / 1000] as [number, number, number]; });
  return { start, line, contacts: h.contacts, ...(ladder ? { ladder: true } : {}) };
}

/** Adds a climb, or (the same move's record again: at contact, cut, or ended) replaces it with the newer. */
export function recordHoldClimb(climbs: HoldClimb[], c: HoldClimb): void {
  const i = climbs.findIndex((x) => x.start === c.start);
  if (i >= 0) climbs[i] = c; else { climbs.push(c); climbs.sort((a, b) => a.start - b.start); }
}

const TICK = 50_000;
/** #11367: the climb into (`out` null) or out of (`out`: when the body begins to leave it, world µs) the place its line ends at, only as far as its feet are on holds: the highest hold they take, world
 *  mm, when they leave it for the place or come to it from there, world µs, and the climb without what lies beyond. A body gets into and out of a
 *  lying place from there as it does from the ground beside a bed. Null when its feet take no hold. */
export function toTopHold(c: HoldClimb, out: number | null): { at: number; top: [number, number, number]; climb: HoldClimb } | null {
  const place = c.line.length - 1, feet = c.contacts.filter((x) => /(^|[:-])(leg|foot)/.test(x.limb) && x.hold !== undefined && x.hold !== place).sort((a, b) => a.at - b.at);
  if (!feet.length) return null;
  const highest = Math.max(...feet.map((x) => x.hold!)), top = c.line[highest];
  let at = feet.at(-1)!.at;
  if (out !== null) { // the record has the feet on the top hold from the climb's start: they come by it on the way to the next
    const next = feet.find((x) => x.hold !== feet[0].hold), far = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]), over = far(c.line[place], top);
    at = Math.round(out + ((next?.at ?? lastAt(c)) - out) * over / (over + (next ? far(top, c.line[next.hold!]) : 0)));
  }
  at = Math.ceil(at / TICK) * TICK; // (a take's own time: what is drawn changes hands there)
  const last = new Map<string, HoldClimb['contacts'][number]>();
  for (const x of [...c.contacts].sort((a, b) => a.at - b.at)) if (x.at <= at) last.set(x.limb, x);
  const contacts = out === null ? [...c.contacts.filter((x) => x.at <= at).map((x) => ({ ...x, at: Math.min(x.at, at - 1) })), ...[...last.values()].filter((x) => /(^|[:-])hand/.test(x.limb) && x.hold !== undefined).map((x) => ({ at: at - 1, limb: x.limb }))]
    : [...[...last.values()].map((x) => ({ ...x, at, ...(x.hold === place ? { hold: highest } : {}) })), ...c.contacts.filter((x) => x.at > at)];
  return { at, top, climb: { ...c, contacts, up: out === null } };
}

/** The world's pace along a line of holds, mm/µs, a glide at its fastest (1.5 times its mean): `v2/crates/sim/src/slots/holds.rs` HOLD_RATE, `up_time`. */
const HOLD_PACE = 0.7 / 1000 / 1.5;
const eased = (u: number) => u * u * (3 - 2 * u);
/** The u at which `eased` is `d`. */
const easedAt = (d: number): number => 0.5 - Math.sin(Math.asin(1 - 2 * Math.min(1, Math.max(0, d))) / 3);
/** #11400: a climb into a place that the world ended at `cut` (world µs), before the feet were in it. Its record keeps the holds as they were planned; the world
 *  glides the body back through the holds below it to `from` (where it stood as it began, mm), over as long as it had climbed or as its pace along them has it
 *  (`Slots::glide_back`). So no hold planned for later is taken, and each limb goes back by the holds it came by, as the body passes them again. `again`: when that is, of where it was at t. Null when it was in the place by then. */
export function givenUp(c: HoldClimb, cut: number, from: readonly number[]): { climb: HoldClimb; again: (t: number) => number } | null {
  const foot = (x: { limb: string }) => /(^|[:-])(leg|foot)/.test(x.limb), way = [from], seen = new Set<number>(), all = [...c.contacts].sort((a, b) => a.at - b.at), feet = all.filter((x) => foot(x) && x.hold !== undefined);
  for (const x of feet) if (!seen.has(x.hold!)) { seen.add(x.hold!); way.push(c.line[x.hold!]); }
  const last = feet.at(-1); if (!last || last.hold !== c.line.length - 1 || cut >= last.at || cut <= c.start) return null;
  const whole = way.reduce((sum, p, i) => sum + (i ? Math.hypot(...p.map((v, k) => v - way[i - 1][k])) : 0), 0), far = (t: number) => whole * eased(Math.min(1, Math.max(0, (t - c.start) / (last.at - c.start)))), gone = far(cut);
  const takes = Math.max(cut - c.start, Math.ceil(gone / HOLD_PACE / TICK) * TICK), end = cut + takes, again = (t: number) => Math.round(gone > 0 ? cut + takes * easedAt(1 - far(t) / gone) : end);
  const kept = all.filter((x) => x.at <= cut), contacts = [...kept], first = kept.find(foot);
  for (const limb of new Set(kept.map((x) => x.limb))) { const mine = kept.filter((x) => x.limb === limb), swing = foot(mine[0]) ? SWING.foot : SWING.hand;
    // (a limb swings before a contact on the way up, and so after that place on the way back; the foot that came onto the holds first is the last to step off them, with the hands)
    mine.forEach((x, i) => { const was = mine[i - 1], at = i ? again(x.at - Math.min(swing * 1e6, (x.at - was.at) * 0.8)) : x === first || !foot(x) ? end : again(x.at); contacts.push({ at, limb, ...(was?.hold === undefined ? {} : { hold: was.hold }) }); }); }
  return { climb: { ...c, contacts: contacts.sort((a, b) => a.at - b.at), turned: { at: cut, faces: Math.atan2(c.line[last.hold][2] - from[2], c.line[last.hold][0] - from[0]) } }, again };
}

/** Who has come down a line of holds stands as they climbed, facing it, until they walk off: when, world µs, and which way. Not
 *  one that turned back up on the way: the newer climb is what they do. */
export function standsAfter(climbs: readonly HoldClimb[] | undefined): { at: number; held: number; stays: true; climbs?: number }[] {
  return (climbs ?? []).flatMap((c, i, all) => { if (i + 1 < all.length && all[i + 1].start <= lastAt(c)) return []; if (c.turned) return [{ at: Math.ceil(c.start / TICK) * TICK, held: c.turned.faces, stays: true as const, climbs: lastAt(c) }]; const line = holdLineAt([c], lastAt(c)), way = line && !onLineAt([c], lastAt(c))?.up ? holdFacing(line) : null; return way === null ? [] : [{ at: Math.ceil(lastAt(c) / TICK) * TICK, held: way, stays: true as const }]; });
}

/** When its first and its last contact are, world µs: the body is on the line between them. */
const firstAt = (c: HoldClimb) => c.contacts.reduce((m, x) => Math.min(m, x.at), Infinity);
const lastAt = (c: HoldClimb) => c.contacts.reduce((m, x) => Math.max(m, x.at), c.start);

/** The body's climbs of ladder links as the world gives them: from when to when, and the way each faces (foot to landing,
 *  radians, atan2(dz, dx); null when its line rises straight up). */
export function ladderClimbs(climbs: readonly HoldClimb[] | undefined): { from: number; off: number; facing: number | null }[] {
  return (climbs ?? []).flatMap((c, i, all) => {
    if (!c.ladder || !c.contacts.length) return [];
    const a = c.line[0], b = c.line[c.line.length - 1], dx = b[0] - a[0], dz = b[2] - a[2];
    // A pause has no later contacts until a new record resumes or cuts the climb.
    // A newer record also supersedes the predicted end of the preceding one.
    const off = Math.min(keeps(c) ? Infinity : lastAt(c), all[i + 1]?.start ?? Infinity);
    return { from: firstAt(c), off, facing: Math.hypot(dx, dz) < 150 ? null : Math.atan2(dz, dx) };
  });
}

/** Whether the body is still on the line after the climb's last contact: a hand holds a hold (it stands at the top, holding
 *  on), or a foot is on one that is not the line's end (held up part-way, #5563). */
function keeps(c: HoldClimb): boolean {
  const now = new Map<string, number | undefined>();
  for (const x of [...c.contacts].sort((a, b) => a.at - b.at)) now.set(x.limb, x.hold);
  return [...now].some(([limb, hold]) => hold !== undefined && (/(^|[:-])hand/.test(limb) || (c.ladder && hold !== c.line.length - 1)));
}

/** The climb the page draws at world µs t, as the take carries it (metres), or null: from RAMP before its first contact
 *  to RAMP after its last, or, while a hand still holds at the top, until the body's next climb. */
export function holdLineAt(climbs: readonly HoldClimb[] | undefined, t: number): HoldLineTake | null {
  if (!climbs?.length) return null;
  const ramp = RAMP * 1e6;
  let i = -1;
  while (i + 1 < climbs.length && Math.min(climbs[i + 1].start, firstAt(climbs[i + 1])) - ramp <= t) i++;
  const c = climbs[i];
  if (!c) return null;
  const from = firstAt(c), to = lastAt(c), keep = keeps(c);
  if (!Number.isFinite(from) || !keep && t > to + ramp) return null;
  return { from, to, keep, line: c.line.map((p) => [p[0] / 1000, p[1] / 1000, p[2] / 1000]),
    contacts: c.contacts.map((x) => [x.at, x.limb, x.hold ?? null]) };
}

/** Whether the body is on the line's holds at world µs t (between its climb's first and last contact): the drawing
 *  climbs. `up`: whether it climbs toward the place (the legs' last
 *  hold is the line's last point). */
export function climbingAt(climbs: readonly HoldClimb[] | undefined, t: number): { up: boolean } | null {
  if (!climbs?.length) return null;
  let c: HoldClimb | undefined;
  for (const x of climbs) if (x.start <= t) c = x;
  if (!c || t < firstAt(c) || t > lastAt(c)) return null;
  const legs = c.contacts.filter((x) => /(^|[:-])(leg|foot)/.test(x.limb));
  return { up: c.turned !== undefined ? t < c.turned.at : c.up ?? legs.at(-1)?.hold === c.line.length - 1 };
}

/** Whether the body is on a line it climbed at world µs t (#8013): on its holds ([`climbingAt`]), or up it after its
 *  last contact with a hand still holding (a body standing at the top holding on). What the page calls what it does
 *  there is the climb's word, never the posture of the place the line leads to. */
export function onLineAt(climbs: readonly HoldClimb[] | undefined, t: number): { up: boolean } | null {
  const now = climbingAt(climbs, t);
  if (now) return now;
  const held = holdLineAt(climbs, t);
  return held?.keep && t > held.to ? { up: true } : null;
}
