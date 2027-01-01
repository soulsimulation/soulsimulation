// Stair flights and treads — Mars assembly model v1, approximate (spec §7, §10,
// §28 "Incomplete floor/stairs"). A flight module (catalog `stair-flight-N`)
// is two stringers: its foot stands on a floor (ground or a supported deck),
// its top edge hooks onto an installed, supported joist or beam whose top is
// 0–0.25 m below the flight's top. Treads are separate parts installed one by
// one (`install_tread`, index 1 = bottom). The flight becomes a walkable stair
// link only when every tread is in AND a supported landing surface exists at
// the top (contributor.ts); otherwise its link is emitted with usable = false
// and a reason such as "treads 3, 7 missing" or "no landing at top".
import { pointInObb, rot2, type Vec2, type Vec3 } from '../../../../../packages/protocol/src/math.ts';
import type { Entity, Pose, WorldState } from '../catalog/types.ts';
import type { Link, Surface } from '../../../../../packages/protocol/src/spatial.ts';
import { def } from '../catalog/catalog.ts';
import { supportProblems } from './deck.ts';
import { levelFor } from './access.ts';

export const LANDING_TOL = 0.08; // m: landing surface height vs flight top (adjustable feet / shims)
const APPROACH_OUT = 0.45; // m: link endpoints beyond the foot and past the top edge

export const isStairFlight = (e?: Entity) => !!e && def(e.def).category === 'stair' && !!def(e.def).stair;

export type StairGeom = { dir: Vec2; perp: Vec2; foot: Vec2; top: Vec2; c: Vec2; run: number; rise: number; width: number; treads: number; going: number; riser: number; baseY: number; topY: number; yaw: number };

export function stairGeom(defId: string, pose: Pose): StairGeom {
  const d = def(defId);
  const [run, rise, width] = d.size;
  const treads = d.stair!.treads;
  const dir = rot2([1, 0], pose.yaw), perp = rot2([0, 1], pose.yaw);
  const c: Vec2 = [pose.p[0], pose.p[2]];
  return {
    dir, perp, c, run, rise, width, treads, yaw: pose.yaw,
    foot: [c[0] - dir[0] * run / 2, c[1] - dir[1] * run / 2],
    top: [c[0] + dir[0] * run / 2, c[1] + dir[1] * run / 2],
    going: run / treads, riser: rise / (treads + 1), baseY: pose.p[1], topY: pose.p[1] + rise,
  };
}
const along = (g: StairGeom, s: number, y: number): Vec3 => [g.c[0] + g.dir[0] * s, y, g.c[1] + g.dir[1] * s];

export function missingTreads(w: WorldState, st: Entity): number[] {
  const g = def(st.def).stair!.treads;
  const have = new Set((st.connections ?? []).filter((c) => /^tread-\d+$/.test(c.socket) && w.entities[c.to]?.phase === 'installed').map((c) => Number(c.socket.slice(6))));
  const out: number[] = [];
  for (let i = 1; i <= g; i++) if (!have.has(i)) out.push(i);
  return out;
}

/** "treads 3, 7 missing" / "treads 1–10 missing" / "tread 4 missing". */
export function treadsPhrase(ix: number[]): string {
  const parts: string[] = [];
  for (let i = 0; i < ix.length; ) {
    let j = i;
    while (j + 1 < ix.length && ix[j + 1] === ix[j] + 1) j++;
    parts.push(j - i >= 2 ? `${ix[i]}–${ix[j]}` : j === i ? `${ix[i]}` : `${ix[i]}, ${ix[j]}`);
    i = j + 1;
  }
  return `${ix.length === 1 ? 'tread' : 'treads'} ${parts.join(', ')} missing`;
}

/** The navigation link for an installed flight, given the walkable surfaces that currently exist. */
export function stairLink(w: WorldState, st: Entity, surfaces: Surface[]): Link {
  const g = stairGeom(st.def, st.pose);
  const from: Vec2 = [g.foot[0] - g.dir[0] * APPROACH_OUT, g.foot[1] - g.dir[1] * APPROACH_OUT];
  const to: Vec2 = [g.top[0] + g.dir[0] * APPROACH_OUT, g.top[1] + g.dir[1] * APPROACH_OUT];
  const landing = surfaces.find((s) => Math.abs(s.y - g.topY) <= LANDING_TOL && pointInObb(to, s.obb, -0.05) && pointInObb(g.top.map((v, i) => v + g.dir[i] * 0.1) as Vec2, s.obb));
  const bottom = surfaces.find((s) => Math.abs(s.y - g.baseY) <= LANDING_TOL && pointInObb(from, s.obb));
  const reasons: string[] = [];
  const miss = missingTreads(w, st);
  if (miss.length) reasons.push(treadsPhrase(miss));
  const sp = supportProblems(w, st);
  if (sp.length) reasons.push(`top not supported (${sp.join('; ')})`);
  if (!landing) reasons.push('no landing at top');
  if (!bottom) reasons.push('no floor at the foot');
  const landY = landing?.y ?? g.topY;
  const path: Vec3[] = [[from[0], g.baseY, from[1]], along(g, -g.run / 2, g.baseY)];
  for (let i = 1; i <= g.treads; i++) path.push(along(g, -g.run / 2 + (i - 0.5) * g.going, g.baseY + i * g.riser));
  path.push(along(g, g.run / 2, landY), [to[0], landY, to[1]]);
  return {
    id: st.id,
    kind: 'stairs',
    from: { level: bottom?.level ?? levelFor(g.baseY), p: from, y: g.baseY },
    to: { level: landing?.level ?? levelFor(g.topY), p: to, y: landY },
    width: g.width,
    heading: g.yaw,
    path,
    usable: reasons.length === 0,
    reason: reasons.length ? reasons.join('; ') : undefined,
  };
}
