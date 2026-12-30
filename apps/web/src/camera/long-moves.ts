// #12203: something that opens or moves for a while is a scene for Broadcast: a drawbridge comes down, a flag goes up. Which things do is told by
// the thing's own looks: a part that turns or slides over LONG s or more once a field is set. What is over sooner (a door, a lid, a vent) is none: the
// camera would come to a thing that has moved already.
type V3 = [number, number, number];

export const LONG = 3;
type Row = { do?: unknown; field?: unknown; over_us?: unknown };
export type LongMove = { field: number; secs: number };
/** The fields of a kind's entry whose set moves a part for long, and for how long. */
export function longMoves(entry: { looks?: { table?: unknown }; state?: Record<string, { n?: number }> }): LongMove[] {
  const by = new Map<number, number>();
  for (const r of (Array.isArray(entry?.looks?.table) ? entry.looks.table : []) as Row[]) {
    const secs = Number(r?.over_us) / 1e6, field = typeof r?.field === 'string' ? entry.state?.[r.field]?.n : undefined;
    if ((r?.do === 'rotate' || r?.do === 'slide') && secs >= LONG && field !== undefined) by.set(field, Math.max(by.get(field) ?? 0, secs));
  }
  return [...by].map(([field, secs]) => ({ field, secs }));
}

/** One thing that moves for long: from world time `at` (us), for `secs`, where it stands (m), and how far it reaches from there. */
export type Moving = { id: string; at: number; secs: number; place: readonly [number, number, number]; reach: number; tall: number };
/** How long after its beginning the camera still goes there, s: while 2 s of it are left to be seen, and within 10 s. */
export const goesUntil = (secs: number): number => Math.min(10, secs - 2);
/** Each is told once, when its moment is shown; the first look tells nothing of what had begun before it. */
export class MovingNow {
  private done = new WeakSet<Moving>(); private looked = false;
  due(all: readonly Moving[], now: number): Moving[] {
    const come = all.filter((m) => m.at <= now && !this.done.has(m)), first = !this.looked; this.looked = true;
    for (const m of come) this.done.add(m);
    return first ? [] : come.filter((m) => now - m.at < 1e6 * goesUntil(m.secs));
  }
}

/** From farther off than this, m, nobody sees who it is. */
const FARTHEST = 28;
/** A place that has both the thing and the Soul in the picture, from the side of the line between them, the Soul's face rather than the back;
 *  null: none is free. `free`: whether a camera can stand there and sees each of the points. */
export function viewOfBoth(m: Pick<Moving, 'place' | 'reach' | 'tall'>, soul: { p: readonly number[]; yaw?: number }, aspect: number, free: (eye: V3, sees: readonly V3[]) => boolean): { eye: V3; target: V3 } | null {
  const head: V3 = [soul.p[0]!, soul.p[1]! + 1.5, soul.p[2]!], mid: V3 = [m.place[0], m.place[1] + Math.min(m.tall / 2, 2.5), m.place[2]], dx = head[0] - mid[0], dz = head[2] - mid[2], gap = Math.hypot(dx, dz);
  const target: V3 = [(mid[0] + head[0]) / 2, (mid[1] + head[1]) / 2, (mid[2] + head[2]) / 2], half = gap / 2 + Math.max(.8, Math.min(m.reach, 6)), across = Math.atan(Math.tan(Math.PI / 8) * aspect);
  const far = Math.max(5, 1.1 * half / Math.tan(across), 1.2 * Math.max(m.tall, 1.8) / 2 / Math.tan(Math.PI / 8)); if (far > FARTHEST) return null; // (an upright phone, and the two far apart)
  const side = Math.atan2(dz, dx) + Math.PI / 2, faces = soul.yaw;
  const all = [0, 1, -1, 2, -2, 3, -3].flatMap((k) => [0, Math.PI].map((turn) => { const a = side + turn + k * Math.PI / 10; return { a, worth: Math.abs(k) - (faces === undefined ? 0 : 2 * (Math.cos(a) * Math.cos(faces) + Math.sin(a) * Math.sin(faces))) }; })).sort((a, b) => a.worth - b.worth);
  for (const { a } of all) for (const up of [.12, .3]) {
    const eye: V3 = [target[0] + far * Math.cos(a) * Math.cos(up), target[1] + far * Math.sin(up), target[2] + far * Math.sin(a) * Math.cos(up)];
    if (free(eye, [head, mid])) return { eye, target };
  }
  return null;
}
