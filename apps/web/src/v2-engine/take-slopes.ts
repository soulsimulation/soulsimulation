// #12076: a place to sit on that slopes away before whoever sits there: their legs lie along it, their feet are where it goes on. Which places do, an
// entry says as it is: one of its forms takes a body on, still seated, from that place to a lower one before it.
import type { BodyPlace, Pedals } from './take-bodies.ts';

/** How far ahead along the slope the feet go, mm: past the longest leg, so that every body's reach as far as they can. */
const LEG = 1000;
/** How far apart the feet are, m. */
const APART = .22;
/** How far the heel is behind the ball of the foot, mm: a level foot on a slope stands on its heel, its ball as much higher. */
const HEEL = 170;
/** The least and the most a way down falls per metre ahead for legs to lie along it: less is a seat like any other, more a drop. */
const LEAST = .15, MOST = 1.75;

/** `places` (an entry's, `bodySlotsOf`) with, on each that slopes away, where the feet go from there, mm ahead of it and up, and how high the
 *  place it goes on to is over its floor: who goes there is drawn as high over their ground point all the way, and arrives without a jump;
 *  and how far up from this place that floor is, under which no foot goes. */
export function waysDown(entry: unknown, places: BodyPlace[]): BodyPlace[] {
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

/** Where both feet of whoever sits there go, m from their ground point (`high`: how far the seat is over it, `y`: how high it is in the world, mm). */
export const feetDown = ([ahead, up, , low]: readonly number[], high: number, y: number): Pedals => {
  const at = (side: number): [number, number, number] => [ahead / 1000, (up + high) / 1000, side * APART / 2]; return { at: [at(-1), at(1)], floor: (y + low) / 1000 };
};
