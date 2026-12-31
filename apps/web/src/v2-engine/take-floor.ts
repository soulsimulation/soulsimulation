// #11278: the floor a sitter's feet rest on, read from the shape a thing is drawn from.

/** Where the feet of whoever sits may stand, mm from the seat's own place: how far ahead, and to either side. */
const AHEAD = [380, 480], ASIDE = 130;
/** Legs reach this far down from the seat, mm: a floor farther down is none, they hang over it. */
const REACH = 600;
/** A floor may lie this much over the seat's own height, mm; the seat is always at least `LEAST` over it: a pose needs a seat over its floor. */
const OVER = 40, LEAST = 20;

type Shape = { kind?: unknown; at?: unknown; size?: unknown; r?: unknown; r2?: unknown; h?: unknown; polygon?: unknown; profile?: unknown; holes?: unknown; round?: unknown; arc?: unknown; scale?: unknown; yaw?: unknown; pitch?: unknown; roll?: unknown; role?: unknown; when?: unknown };
const three = (v: unknown): v is [number, number, number] => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
const num = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
/** What the page rounds an edge by where nothing says it, and the most it lifts the top of a sheet cut to an outline (gen-mesh/kit.mesh.ts), mm. */
const ROUND = 40, LIFT = 30;

/** Whether (x, z) lies inside an outline. */
function inside(outline: unknown, x: number, z: number): boolean {
  if (!Array.isArray(outline)) return false;
  let is = false;
  for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) {
    const [p, q] = [outline[i], outline[j]]; if (!Array.isArray(p) || !Array.isArray(q)) return false;
    if (p[1] > z !== q[1] > z && x < (q[0] - p[0]) * (z - p[1]) / (q[1] - p[1]) + p[0]) is = !is;
  }
  return is;
}

/** #11662: how high what is turned about its middle by an outline is `far` from that middle: a hull's inside, a bowl's. None where it is steeper than
 *  one stands on (a hull's side), or beside it. `drawn`: how much wider for its height it is drawn that way than its outline has it. */
function turnedTop(outline: unknown, far: number, drawn: number): number | undefined {
  if (!Array.isArray(outline)) return undefined;
  let top: number | undefined, steep = false;
  for (let i = 1; i < outline.length; i++) {
    const [p, q] = [outline[i - 1], outline[i]]; if (![p, q].every((k) => Array.isArray(k) && num(k[0]) && num(k[1]))) return undefined;
    const wide = Math.abs(q[0] - p[0]); if (!wide || far < Math.min(p[0], q[0]) || far > Math.max(p[0], q[0])) continue;
    const y = p[1] + (q[1] - p[1]) * (far - p[0]) / (q[0] - p[0]); if (top === undefined || y > top) { top = y; steep = Math.abs(q[1] - p[1]) > wide * drawn; }
  }
  return steep ? undefined : top;
}

/** How high the flat top of `s` is over (x, z); none beside it. Only what is always there, stands upright and does not move by itself. */
function topAt(s: Shape | null, x: number, z: number, round: number): number | undefined {
  if (!s || typeof s !== 'object' || s.role || s.when || s.arc || s.pitch || s.roll || !three(s.at) || (s.scale !== undefined && !three(s.scale))) return undefined;
  const [sx, sy, sz] = three(s.scale) ? s.scale.map((k) => k / 1000) : [1, 1, 1], a = (num(s.yaw) ? s.yaw : 0) / 1000 * Math.PI / 180;
  const dx = x - s.at[0], dz = z - s.at[2], u = (dx * Math.cos(a) - dz * Math.sin(a)) / sx, v = (dx * Math.sin(a) + dz * Math.cos(a)) / sz;
  if ((s.kind === 'box' || s.kind === 'rbox') && three(s.size)) return Math.abs(u) <= s.size[0] / 2 && Math.abs(v) <= s.size[2] / 2 ? s.at[1] + s.size[1] / 2 * sy : undefined;
  if (s.kind === 'cyl' && num(s.r) && num(s.h)) return Math.hypot(u, v) <= (num(s.r2) ? s.r2 : s.r) ? s.at[1] + s.h / 2 * sy : undefined;
  if (s.kind === 'lathe') { const far = Math.hypot(u, v), top = turnedTop(s.profile, far, Math.hypot(dx, dz) / far / sy); return top === undefined ? undefined : s.at[1] + top * sy; }
  // one cut to an outline stands on its place, the others lie about it
  if (s.kind === 'extrude' && num(s.h) && inside(s.polygon, u, v) && !(Array.isArray(s.holes) && s.holes.some((o) => inside(o, u, v)))) { const r = num(s.round) ? s.round : round; return s.at[1] + (s.h + (r > 5 ? Math.min(r, LIFT) : 0)) * sy; }
  return undefined;
}

/** How high over the thing's base (mm) the floor is that both feet of whoever sits at `at` find; none where one of them has none
 *  within reach. `shape`: what the thing is drawn from. */
export function floorUnder(shape: { shapes?: unknown; round?: unknown } | undefined, at: readonly number[], yawMdeg: number): number | undefined {
  const shapes = shape?.shapes, round = num(shape?.round) ? shape.round : ROUND; if (!Array.isArray(shapes)) return undefined;
  const a = yawMdeg / 1000 * Math.PI / 180;
  let floor = Infinity;
  for (const ahead of AHEAD) for (const aside of [-ASIDE, ASIDE]) {
    const x = at[0] + ahead * Math.sin(a) + aside * Math.cos(a), z = at[2] + ahead * Math.cos(a) - aside * Math.sin(a);
    const tops = shapes.flatMap((s) => { const top = topAt(s, x, z, round); return top !== undefined && top <= at[1] + OVER && top >= at[1] - REACH && top > 0 ? [top] : []; });
    if (!tops.length) return undefined;
    floor = Math.min(floor, Math.max(...tops));
  }
  return Math.min(Math.round(floor), at[1] - LEAST);
}
