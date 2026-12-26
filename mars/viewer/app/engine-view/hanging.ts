// #11134: a place that hangs goes to and fro with whoever is in it: a swing, a hammock, a porch swing. The part of the thing
// that hangs is the one its entry gives the role `hang` and a pivot, the height it is hung at; its picture
// (apps/web/src/gen-mesh/hanging.ts) and the body in it are turned by the one angle worked out here, in the same frame. A
// listed stand-in (docs/architecture/camera-and-page.md): the world says who is in which place from when to when, not that
// the place moves.
//
// The beat is that of a pendulum as long as the part hangs, by the world's clock, each place with a start of its own; when its
// sitter sat down only says how far it has grown from rest. So two viewers, a replay and a page opened late (which is not told
// when somebody sat down long ago) have the same angle.

type P3 = readonly [number, number, number];
/** Somebody in a hanging place: where the part is hung in the thing's own frame (m), the level line it turns about there, how
 *  far under that they sit (m), where in the beat it began (0 to 1); whether their hands hold what it hangs by; whether it goes
 *  to their sides and not to and fro before them; how far it may go for what stands round it (rad); from when they sit there (0: not known,
 *  long ago), and from when until when they get up out of it, and when that was broken off (`back`: they stay), world µs. */
export type Hangs = { pivot: P3; axis: 'x' | 'z'; under: number; phase: number; held?: true; aside?: true; most?: number; since: number; until?: number; off?: number; back?: number };

/** How far it goes to either side, rad: with the hands at the ropes it is swung, without it only rocks; and how many beats it
 *  takes from rest to that. */
export const SWUNG = 0.42, ROCKED = 0.09; const GROWS = 3;
/** How long it takes to its full way again when getting up is broken off, µs. */
export const STAYS = 1_000_000;
/** How far whoever is in it reaches from under the line it hangs by, m: a sitter's feet before them, their back behind them, half of one
 *  who lies there; and how far to either side of its way something has to be to be clear of it, m. */
const FEET_OUT = 0.6, BACK_OUT = 0.25, LYING = 0.4, CLEAR = 0.45, BESIDE = 0.4, BODY = 0.25;
const ease = (k: number) => { const u = Math.min(1, Math.max(0, k)); return u * u * (3 - 2 * u); };
const finite = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

/** One beat to and fro, s. */
export const hangBeat = (under: number) => 2 * Math.PI * Math.sqrt(under / 9.81);

/** How far a place `under` its pivot may go, rad, when the first thing in its way is `room` m from under the line it hangs by;
 *  `behind`: it is behind whoever sits there, where their feet don't reach. */
export const roomAngle = (under: number, room: number, aside?: boolean, behind?: boolean) => Math.asin(Math.min(1, Math.max(0, (room - (aside ? LYING : behind ? BACK_OUT : FEET_OUT)) / under)));
/** Whether something this far to the side of its way (m, to its nearest) is in it: 1 in it, 0 clear of it, eased between. */
export const inTheWay = (beside: number) => 1 - ease((beside - CLEAR) / BESIDE);

/** The angle of a hanging part about its line, rad, at world time `timeUs`; `most`: as far as it may go now. */
export function hangAngle(h: Hangs, timeUs: number, most = Infinity): number {
  const beat = hangBeat(h.under), t = (timeUs - h.since) / 1e6; if (t <= 0) return 0;
  const rests = (at: number) => h.until === undefined || at <= h.until ? 1 : 1 - ease((at - h.until) / Math.max(1, (h.off ?? h.until) - h.until));
  const left = h.back === undefined || timeUs < h.back ? rests(timeUs) : rests(h.back) + (1 - rests(h.back)) * ease((timeUs - h.back) / STAYS);
  return Math.min(h.held ? SWUNG : ROCKED, h.most ?? Infinity, most) * ease(t / beat / GROWS) * left * Math.sin((timeUs / 1e6 / beat + h.phase) * Math.PI * 2);
}

type Turn = { pivot: readonly number[]; axis: 'x' | 'z'; angle: number };
/** What turns the hanging parts of a drawn thing, by the page's id of it; put here as its picture is made. `turns`: each part
 *  that hangs at a pivot, and its angle; a part not named hangs still. */
export type Hanger = (turns: readonly Turn[]) => void;
export const hangers = new Map<string, { deref(): Hanger | undefined }>();

type Shown = { p: readonly number[]; yaw: number; state?: Readonly<Record<string, unknown>> };
/** As far as `h` may go for the bodies that are about, rad: nobody who stands in its way or walks through it is hit. */
function forBodies(h: Hangs, id: string, me: Shown, all: Readonly<Record<string, Shown>>): number {
  let most = h.held ? SWUNG : ROCKED; const c = Math.cos(me.yaw), n = Math.sin(me.yaw);
  for (const other in all) {
    const o = all[other]; if (other === id || o.state?.seatIn === me.state?.seatIn || o.state?.present === false) continue;
    const x = o.p[0] - me.p[0], z = o.p[2] - me.p[2]; if (Math.abs(x) > 4 || Math.abs(z) > 4 || Math.abs(o.p[1] - me.p[1]) > 2) continue;
    const ahead = x * c + z * n, side = z * c - x * n, [along, beside] = h.aside ? [side, ahead] : [ahead, side];
    const w = inTheWay(Math.abs(beside)); if (w > 0) most += (Math.min(most, roomAngle(h.under, Math.abs(along) - BODY, h.aside, along < 0)) - most) * w;
  }
  return most;
}

/** Turns the parts bodies hang in to where they are at `timeUs`, before the bodies are laid into them; what nobody hangs in any
 *  more is brought to rest. Each frame, with everybody in it. */
export class Hanging {
  private was = new Set<string>();
  update(bodies: Readonly<Record<string, Shown>>, timeUs: number): void {
    let now: Map<string, Turn[]> | undefined;
    for (const id in bodies) {
      const s = bodies[id].state, h = s?.hangs as Hangs | null | undefined;
      if (!h || typeof s!.seatIn !== 'string' || !finite(h.since) || !finite(h.phase) || !finite(h.under) || h.under <= 0 || !Array.isArray(h.pivot) || !h.pivot.every(finite)) continue;
      const list = (now ??= new Map()).get(s!.seatIn) ?? []; now.set(s!.seatIn, list);
      list.push({ pivot: h.pivot, axis: h.axis, angle: hangAngle(h, timeUs, forBodies(h, id, bodies[id], bodies)) });
    }
    if (now) for (const [id, turns] of now) hangers.get(id)?.deref()?.(turns);
    for (const id of this.was) if (!now?.has(id)) { hangers.get(id)?.deref()?.([]); this.was.delete(id); }
    if (now) for (const id of now.keys()) this.was.add(id);
  }
}
