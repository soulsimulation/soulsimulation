// #11278: the floor a sitter's feet rest on, read from the shape a thing is drawn from.

/** Where the feet of whoever sits may stand, mm from the seat's own place: how far ahead, and to either side. */
const AHEAD = [380, 480], ASIDE = 130;
/** Legs reach this far down from the seat, mm: a floor farther down is none, they hang over it. */
const REACH = 600;
/** A floor may lie this much over the seat's own height, mm; the seat is always at least `LEAST` over it: a pose needs a seat over its floor. */
const OVER = 40, LEAST = 20;

type Shape = { kind?: unknown; at?: unknown; size?: unknown; r?: unknown; h?: unknown; scale?: unknown; yaw?: unknown; pitch?: unknown; roll?: unknown; role?: unknown };
const three = (v: unknown): v is [number, number, number] => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);

/** How high the flat top of `s` is over (x, z); none beside it. Only what stands upright and does not move by itself. */
function topAt(s: Shape | null, x: number, z: number): number | undefined {
  if (!s || typeof s !== 'object' || s.role || s.pitch || s.roll || !three(s.at) || (s.scale !== undefined && !three(s.scale))) return undefined;
  const [sx, sy, sz] = three(s.scale) ? s.scale.map((k) => k / 1000) : [1, 1, 1], a = (typeof s.yaw === 'number' ? s.yaw : 0) / 1000 * Math.PI / 180;
  const dx = x - s.at[0], dz = z - s.at[2], u = (dx * Math.cos(a) - dz * Math.sin(a)) / sx, v = (dx * Math.sin(a) + dz * Math.cos(a)) / sz;
  const high = s.kind === 'box' && three(s.size) ? (Math.abs(u) <= s.size[0] / 2 && Math.abs(v) <= s.size[2] / 2 ? s.size[1] : undefined)
    : s.kind === 'cyl' && typeof s.r === 'number' && typeof s.h === 'number' ? (Math.hypot(u, v) <= s.r ? s.h : undefined) : undefined;
  return high === undefined ? undefined : s.at[1] + high / 2 * sy;
}

/** How high over the thing's base (mm) the floor is that both feet of whoever sits at `at` find; none where one of them has none
 *  within reach. */
export function floorUnder(shapes: unknown, at: readonly number[], yawMdeg: number): number | undefined {
  if (!Array.isArray(shapes)) return undefined;
  const a = yawMdeg / 1000 * Math.PI / 180;
  let floor = Infinity;
  for (const ahead of AHEAD) for (const aside of [-ASIDE, ASIDE]) {
    const x = at[0] + ahead * Math.sin(a) + aside * Math.cos(a), z = at[2] + ahead * Math.cos(a) - aside * Math.sin(a);
    const tops = shapes.flatMap((s) => { const top = topAt(s, x, z); return top !== undefined && top <= at[1] + OVER && top >= at[1] - REACH && top > 0 ? [top] : []; });
    if (!tops.length) return undefined;
    floor = Math.min(floor, Math.max(...tops));
  }
  return Math.min(Math.round(floor), at[1] - LEAST);
}
