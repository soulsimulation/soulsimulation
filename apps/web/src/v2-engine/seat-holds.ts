// #12300: where whoever sits in a place holds on: a merry-go-round's pole, a see-saw's handle, a swing's ropes. The entry says
// it: two `contact` points, one to each side of the sitter's middle as they face out of that place, over the seat and within
// an arm of it, each on something round that its shape draws and a hand closes round. No kind is named. What is rowed has its
// hands' points on its levers (people/levers.ts) and is left to them.
import { roundAt, type Round } from '../things/round-thing.ts';

type Point = { role?: unknown; at_mm?: unknown; plays?: unknown };
type Shape = { role?: unknown; at?: unknown };
type Holds = { /** the middle between the two, mm in the thing's own frame */ holds: number[]; /** the left hand's and the right's */ rounds: [Round, Round] };
/** How far before the seat's middle and to its side a hold may be, mm; and how near a lever's middle a point is that lever's. */
const AHEAD = 750, ASIDE = 500, HIGH = 1000, ON_LEVER = 60;
const spot = (v: unknown): v is number[] => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);

/** The two holds of the place at `at` (mm) that faces `yawMdeg` from the thing's front; null where its entry names none. */
export function seatHolds(entry: unknown, at: readonly number[], yawMdeg: number): Holds | null {
  const e = entry as { points?: Record<string, Point>; looks?: { shape?: { shapes?: unknown } } }, shapes = e.looks?.shape?.shapes;
  if (!Array.isArray(shapes) || !e.points) return null;
  const a = yawMdeg / 180_000 * Math.PI, c = Math.cos(a), n = Math.sin(a), left: number[][] = [], right: number[][] = [];
  for (const p of Object.values(e.points)) {
    if (p?.role !== 'contact' || p.plays || !spot(p.at_mm)) continue;
    const x = p.at_mm[0] - at[0], z = p.at_mm[2] - at[2], up = p.at_mm[1] - at[1], ahead = x * n + z * c, aside = x * c - z * n;
    if (up <= 0 || up > HIGH || ahead < 0 || ahead > AHEAD || Math.abs(aside) > ASIDE || Math.abs(aside) < 1) continue;
    if (shapes.some((s: Shape | null) => s?.role === 'lever' && spot(s.at) && Math.hypot(...s.at.map((v, i) => v - (p.at_mm as number[])[i])) <= ON_LEVER)) continue;
    (aside > 0 ? left : right).push(p.at_mm);
  }
  if (left.length !== 1 || right.length !== 1) return null;
  const on = [roundAt(shapes, left[0]), roundAt(shapes, right[0])];
  return on[0] && on[1] ? { holds: left[0].map((v, i) => (v + right[0][i]) / 2), rounds: [on[0], on[1]] } : null;
}
