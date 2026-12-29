// #11801: the openings of one standing house that its creator changed: a door made wider, a window put in, one closed.
// The plan makes a house's openings (building-layout.ts); a house may say what is otherwise on it alone, as its param
// `openings`, a list in its own frame (metres, x and z from its middle, as its solids are):
//   { of: [x, z], floor: 0, shut: true }                                       the opening the plan has there, closed
//   { of: [x, z], floor: 0, width: 1.45, height: 2.4 }                         the opening the plan has there, changed
//   { kind: 'window', at: [x, z], floor: 0, width: 1, height: 1.25, sill: .9 } one more, in the wall that runs there
// What has no room is left as it was: an opening keeps END from its wall's ends, CORNER from the corners of the house,
// where the downpipes hang, and GAP from its neighbours, and stays under the storey's ceiling. A house that says nothing is as its plan makes it.
import { FLOOR0, SLAB } from './building-plan.ts';
import type { LOpening, LWall, Layout } from './building-layout.ts';
import type { Vec2 } from './types.ts';

/** How far an opening keeps from its wall's ends (beyond half the wall's thickness) and from another opening, and how
 *  near an opening's middle, or a wall's middle line, a spot names it, metres. */
export const END = 0.1, CORNER = 0.36, GAP = 0.1, NEAR = 0.3;
const MOST = 64, LEAST = 0.3;

type Change = { of?: unknown; shut?: unknown; kind?: unknown; at?: unknown; floor?: unknown; width?: unknown; height?: unknown; sill?: unknown };
const num = (v: unknown): number | undefined => (typeof v === 'number' && Number.isFinite(v) ? v : undefined);
const point = (v: unknown): Vec2 | undefined => (Array.isArray(v) && v.length === 2 && v.every((x) => num(x) !== undefined) ? [v[0], v[1]] : undefined);

/** Where `p` stands along `w`, from its a-end, and how far from its middle line. */
function onWall(w: LWall, p: Vec2): { s: number; off: number; len: number } {
  const ux = w.b[0] - w.a[0], uz = w.b[1] - w.a[1], len = Math.hypot(ux, uz) || 1, dx = p[0] - w.a[0], dz = p[1] - w.a[1];
  return { s: (dx * ux + dz * uz) / len, off: Math.abs(dx * uz - dz * ux) / len, len };
}
const along = (w: LWall, s: number): Vec2 => { const len = Math.hypot(w.b[0] - w.a[0], w.b[1] - w.a[1]) || 1; return [w.a[0] + ((w.b[0] - w.a[0]) * s) / len, w.a[1] + ((w.b[1] - w.a[1]) * s) / len]; };

function fits(L: Layout, all: LOpening[], o: LOpening): boolean {
  const w = L.walls[o.wall]; if (!w) return false;
  const len = Math.hypot(w.b[0] - w.a[0], w.b[1] - w.a[1]), end = w.thick / 2 + END - 1e-6, half = o.width / 2;
  // an outside wall's two ends at the house's corners, from its middle; a round tower has none
  const [mid, corner] = w.axis === 'x' ? [o.at[0], L.W / 2] : [o.at[1], L.D / 2];
  if (w.exterior && w.axis !== 'r' && !L.round && Math.abs(mid) + half > corner - CORNER + 1e-6) return false;
  return o.width >= LEAST && o.height >= LEAST && o.sill >= 0 && o.s - half >= end && o.s + half <= len - end
    && FLOOR0 + o.floor * L.fh + o.sill + o.height <= w.y1 - 0.05 && o.sill + o.height <= L.fh - SLAB
    && all.every((x) => x === o || x.id === o.id || x.wall !== o.wall || Math.abs(x.s - o.s) >= (x.width + o.width) / 2 + GAP - 1e-6);
}

/** The openings of `L` with the changes `list` says; `L`'s own when it says none that can be made. `toPlan`: a point of
 *  the house's frame in the plan's. `bare`: whether a door's leaf is a thing of its own. */
export function changedOpenings(L: Layout, list: unknown, toPlan: (p: Vec2) => Vec2, bare: (o: LOpening) => boolean): LOpening[] {
  if (!Array.isArray(list)) return L.openings;
  let out = L.openings;
  for (const c of list.slice(0, MOST) as Change[]) {
    if (!c || typeof c !== 'object') continue;
    const at = point(c.at), here = at && toPlan(at), floor = num(c.floor) ?? 0;
    if (c.of !== undefined) {
      const p = point(c.of), q = p && toPlan(p); if (!q) continue;
      const far = (x: LOpening) => Math.hypot(x.at[0] - q[0], x.at[1] - q[1]);
      const own = L.openings.filter((x) => x.wall >= 0 && x.floor === floor && far(x) <= NEAR).sort((a, b) => far(a) - far(b))[0];
      const o = own && out.find((x) => x.id === own.id); if (!o) continue;
      if (c.shut === true) { out = out.filter((x) => x !== o); continue; }
      const w = L.walls[o.wall], s = here ? onWall(w, here).s : o.s;
      const next: LOpening = { ...o, s, at: here ? along(w, s) : o.at, width: num(c.width) ?? o.width, height: num(c.height) ?? o.height, sill: o.kind === 'window' ? num(c.sill) ?? o.sill : 0 };
      if (fits(L, out, next)) out = out.map((x) => (x === o ? next : x));
      continue;
    }
    if (!here || (c.kind !== 'window' && c.kind !== 'door')) continue;
    const wall = L.walls.map((w, i) => ({ w, i, ...onWall(w, here) })).filter((x) => x.w.floor === floor && x.off <= NEAR && x.s >= 0 && x.s <= x.len).sort((a, b) => a.off - b.off)[0];
    if (!wall) continue;
    const { w, i, s } = wall, door = c.kind === 'door', mm = (v: number) => Math.round(v * 1000);
    const next: LOpening = {
      id: `${c.kind}-at-${mm(at![0])}-${mm(at![1])}-${floor}`, kind: c.kind, floor, wall: i, wallId: w.id, s, at: along(w, s), width: num(c.width) ?? 0, height: num(c.height) ?? 0, sill: door ? 0 : num(c.sill) ?? 0, exterior: w.exterior,
      ...(door ? { from: w.neg ?? w.pos ?? 'outside', to: w.neg && w.pos ? w.pos : 'outside' } : {}),
    };
    if (door && bare(next)) next.leaf = false;
    if (fits(L, out, next) && !out.some((x) => x.id === next.id)) out = [...out, next];
  }
  return out;
}
