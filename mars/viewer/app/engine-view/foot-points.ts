// Feet on given points while somebody sits: the pedals of what they drive (#10414), and the slope that goes on before them (#12076). Read by the bridge
// (where, and when) and by the drawing (recorded-games.ts `pedallingFeet`).

/** Where the two feet go, m from the body's ground point: how far ahead, how high, how far to the right. */
type FootPoints = { at: [[number, number, number], [number, number, number]]; of?: [number, number]; floor?: number };
/** #12076: what a place that slopes away says: where the feet go, mm ahead of it and up; how high the place it goes on to is over its floor, and how far up
 *  from this place that floor is, mm at its kind's own size. */
export type Down = [ahead: number, up: number, high: number, floor: number];
type Place = { row: number[]; posture: string; feet?: number; down?: Down };

/** How long a foot takes to its point, and off it, s. */
export const FEET_ON = .4;
/** How far ahead along the slope the feet go, mm: past the longest leg, so that every body's reach as far as they can. */
const LEG = 1000;
/** How far apart the feet are, m. */
const APART = .22;
/** How far the heel is behind the ball of the foot, mm: a level foot on a slope stands on its heel, its ball as much higher. */
const HEEL = 170;
/** The least and the most a way down falls per metre ahead for legs to lie along it: less is a seat like any other, more a drop. */
const LEAST = .15, MOST = 1.75;

/** #12076: `places` (an entry's body places) with `down` on each that slopes away before whoever sits there. Which do, the entry says as it is: one of its forms takes a
 *  body on, still seated, from that place to a lower one before it. */
export function waysDown<P extends Place>(entry: unknown, places: P[]): P[] {
  type Step = { step?: unknown; slot?: unknown }; const e = entry as { slots?: object; forms?: Record<string, { steps?: Step[] }> } | null, names = Object.keys(e?.slots ?? {});
  const seat = (s?: Step) => s?.step === 'sit' ? places.find((p) => p.posture === 'sit' && names[p.row[0] - 1] === s.slot) : undefined;
  for (const { steps } of Object.values(e?.forms ?? {})) if (Array.isArray(steps)) steps.forEach((s, i) => {
    const [from, to] = [seat(steps[i - 1]), seat(s)]; if (!from || !to || from === to) return;
    const [x, y, z] = [1, 2, 3].map((k) => to.row[k] - from.row[k]), a = from.row[4] / 180_000 * Math.PI, ahead = x * Math.sin(a) + z * Math.cos(a), falls = -y / ahead;
    if (ahead <= 0 || Math.abs(x * Math.cos(a) - z * Math.sin(a)) > ahead / 2 || falls < LEAST || falls > MOST) return;
    const far = LEG / Math.hypot(1, falls), high = to.row[2] - (to.feet ?? 0); from.down = [far, HEEL * falls - far * falls, high, y - high];
  });
  return places;
}

/** `seat` (`height`: mm over the body's ground point) as it is drawn: at most `most` high, from a raised ground point if the place is higher (#6812). #12076: one that
 *  slopes away as high as the place it goes on to, so that whoever goes there arrives without a jump, and with where the feet go; `k`: how many times as large as its
 *  kind the thing is, `y`: how high the place is in the world, mm. Who lies there or rides is drawn as they are. */
export function seated<S extends { height: number; lie?: unknown; ride?: unknown; pedals?: FootPoints }>(seat: S, most: number, down: Down | undefined, k: number, y: number): S {
  if (seat.lie || seat.ride) return seat;
  const height = Math.min(seat.height, most, down ? down[2] * k : most); if (!down) return height < seat.height ? { ...seat, height } : seat;
  const at = (side: number): [number, number, number] => [down[0] / 1000, (down[1] + height) / 1000, side * APART / 2];
  return { ...seat, height, pedals: { at: [at(-1), at(1)], floor: (y + down[3] * k) / 1000 } };
}

/** When the feet of whoever sits at `points` go there (`since`) and come off (`until`), world µs, by the move `m` into the seat or out of it: to pedals once they have
 *  sat down (its `land`), off them as they begin to get up, still in the seat until that move's contact. #12076: along a slope as soon as they are in the place, and
 *  off it just before they are in the next one, for they go there without getting up; who is stopped on the way down keeps them there. */
export function feetTimes<P extends FootPoints>(points: P, m: { kind: string; start: number; contact: number; land: number; cut?: number } | null | undefined, t: number): (P & { since: number; until?: number }) | null {
  const lies = !points.of, goes = !!m && t < m.land;
  if (goes && m.cut === undefined && (m.kind === 'rise' || lies && t < m.contact)) return { ...points, since: 0, until: m.kind === 'rise' ? m.start : m.contact - FEET_ON * 1e6 };
  if (goes && m.kind !== 'rise' && !lies) return null;
  return { ...points, since: !m ? 0 : lies ? m.cut === undefined ? m.contact : 0 : m.cut ?? m.land };
}
