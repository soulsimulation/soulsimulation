// #10945: several who are at something in a room are also shown from another side. Only Broadcast does so, so this comes with Broadcast's part of the
// page and is handed to the rooms of its own camera (`Interior.sides`); Follow neither has it nor downloads it.
import type { Direct, RoomPlan, RoomPlans, Side, Sides } from './interior.ts';
import { INTERIOR, lensFor, spanLens, toEdge, VOICE } from './interior-numbers.ts';
import { DEG } from './planner/shots.ts';
import type { Vec3 } from './planner/subject.ts';
import { inRing } from './space-map/space-map.ts';

/** Another side is looked for once the picture has stood `after` s, or `soon` s, once, when the Soul counts as covered or things nearer than it take
 *  more than `much` of the picture (`before`: asked along `rows` by `columns` of it, up to `reach` of the way). The other side is `apart` or more
 *  round them; of `tries` places, `step` m from each other, that show the lead the one with the most faces (`faces`) and the least before it (`cost`
 *  for a whole picture of it); one with more than `much` in the nearer `half` of the way, and no less than now, is none, and the camera stays. A
 *  new lead in the picture already is not cut to for a place less than `like` round them and less than `size` times as far or as near: that would
 *  be the same picture again. #12126: after `voice` s already where less than `back` of the face of whoever speaks shows, and then only to a side that shows `more` of the faces, that one's
 *  too; so with two who talk by turns not at each sentence. */
export const OTHER = { after: 20, soon: 8, voice: 5, more: 0.25, back: 0.4, much: 0.12, apart: 60 * DEG, faces: 1.5, cost: 8, tries: 8, step: 1.5, reach: 0.8, half: 0.5, rows: [-0.7, 0, 0.7], columns: [-0.9, -0.6, -0.3, 0, 0.3, 0.6, 0.9], like: 30 * DEG, size: 1.4 };
const O = OTHER, D = INTERIOR.direct;

/** Of `faces` (flat x, z, yaw, weight; feet at `y`) the share a camera at `e` sees from three-quarter front on, one in profile a half, one hidden not at all; each counts by its weight. */
function facesSeen(P: RoomPlans, e: Vec3, y: number, faces: readonly number[]): number {
  let n = 0, all = 0;
  for (let k = 0; k < faces.length; k += 4) {
    all += faces[k + 3];
    const x = faces[k], z = faces[k + 1], u = Math.max(0.1, 1 - 0.3 / (Math.hypot(x - e[0], z - e[2]) || 1)), on = Math.max(0, Math.min(1, 0.5 + 0.8 * Math.cos(Math.atan2(e[2] - z, e[0] - x) - faces[k + 2])));
    if (on && P.line(e, e[0] + (x - e[0]) * u, e[1] + (y + 1.5 - e[1]) * u, e[2] + (z - e[2]) * u)) n += on * faces[k + 3];
  }
  return n / all;
}
/** The lens for `bodies` from `e`, the lead filling `fill`. */
const glass = (e: Vec3, bodies: readonly Vec3[], fill: number, aspect: number) => Math.min(D.fov, Math.max(lensFor(Math.hypot(e[0] - bodies[0][0], e[2] - bodies[0][2]), fill, D.fov), spanLens(e, bodies, aspect)));
/** How much of the picture from `e` to `b` (feet) through a lens of `lens` degrees things of room `p` take that stand within `reach` of the way. */
export function before(P: RoomPlans, p: RoomPlan, e: Vec3, b: Vec3, lens: number, aspect: number, reach = O.reach): number {
  const d = Math.hypot(b[0] - e[0], b[2] - e[2]), turn = Math.atan2(b[2] - e[2], b[0] - e[0]), tilt = Math.atan2(b[1] + 1.2 - e[1], d), half = Math.tan((lens * DEG) / 2);
  let hit = 0;
  for (const v of O.rows) for (const h of O.columns) {
    const a = turn + Math.atan(h * half * aspect), c = Math.tan(tilt + Math.atan(v * half)), ca = Math.cos(a), sa = Math.sin(a);
    for (let r = d * reach; r > 0.2; r -= 0.2) {
      const x = e[0] + ca * r, y = e[1] + c * r, z = e[2] + sa * r;
      if (y < p.y0 + 0.1 || y > p.y1 - 0.1 || !inRing(p.ring, x, z) || toEdge(p.ring, x, z).d < 0.15) continue;
      if (!P.line(e, x, y, z)) hit++;
      break;
    }
  }
  return hit / (O.rows.length * O.columns.length);
}

export class OtherSides implements Sides {
  /** How much of the picture things near the lens take (null: not asked yet), and when another side was last looked for. */
  private beforeIt: number | null = null; private near: number | null = null; private asked = -Infinity;
  /** `jumped`: another of them is filmed now; the wait between two sides goes on. */
  reset(jumped: boolean): void { this.beforeIt = this.near = null; if (!jumped) this.asked = -Infinity; }
  due(P: RoomPlans, p: RoomPlan, d: Direct, e: Vec3, fill: number, hidden: boolean, may: boolean, t: number): Side | null {
    const { stood, faces } = d, lead = d.bodies[0], aspect = d.aspect ?? 1.78; if (stood === undefined || !faces?.length) return null;
    if (stood < 1) this.beforeIt = this.near = null;
    const much = this.beforeIt, near = this.near, lens = () => Math.min(d.lens ?? D.fov, glass(e, d.bodies, fill, aspect));
    if (much === null || near === null) {
      if (stood >= O.voice && P.spent === 0) { if (much === null) this.beforeIt = before(P, p, e, lead, lens(), aspect); else this.near = before(P, p, e, lead, lens(), aspect, O.half); }
      return null;
    }
    // (#12126: whoever's line is on the screen has been seen from behind for some seconds)
    let says = -1; for (let k = 0; k < faces.length; k += 4) if (faces[k + 3] >= VOICE.now) says = k;
    const face = says < 0 ? [] : faces.slice(says, says + 4), behind = says >= 0 && stood >= O.voice && may && t - this.asked >= O.after && facesSeen(P, e, lead[1], face) < O.back, mine = behind ? facesSeen(P, e, lead[1], faces) : 0;
    if (!behind && (stood < (hidden || much > O.much ? O.soon : O.after) || !may || t - this.asked < O.after)) return null;
    let x = 0, z = 0; const n = faces.length / 4; for (let k = 0; k < faces.length; k += 4) { x += faces[k] / n; z += faces[k + 1] / n; }
    const from = Math.atan2(e[2] - z, e[0] - x);
    return {
      round: (ax, az) => Math.cos(Math.atan2(az - z, ax - x) - from) <= Math.cos(O.apart),
      *pick(list, to, bodies, tall, shape) {
        const tried: Vec3[] = []; let best: Vec3 | null = null, top = -Infinity;
        for (const { e: at, share, score } of list) {
          // (one a Soul fills is no other side; each place looked from is `step` from the last ones)
          if (share || tried.length >= O.tries) break;
          if (tried.some((f) => Math.hypot(f[0] - at[0], f[2] - at[2]) < O.step)) continue;
          tried.push(at);
          while (P.spent + D.lead > P.most) yield;
          // (a covered place only in exchange for another: from a clear one it would be left again as hidden)
          if (!P.open(p, at, to, undefined, !hidden)) continue;
          while (P.spent + O.rows.length * O.columns.length + n > P.most) yield;
          const lens = glass(at, bodies, tall, shape), m = before(P, p, at, to, lens, shape), seen = facesSeen(P, at, to[1], faces), worth = score + O.faces * seen * (behind ? 4 : 1) - O.cost * m;
          if (worth <= top || behind && (seen < mine + O.more || facesSeen(P, at, to[1], face) < O.back)) continue;
          // (refused only for what stands in the nearer half: in a room full of things every side has some farther off)
          if (m > O.much) { while (P.spent + O.rows.length * O.columns.length > P.most) yield; const h = before(P, p, at, to, lens, shape, O.half); if (h > O.much && h >= near) continue; }
          top = worth; best = at;
        }
        return best;
      },
    };
  }
  looked(t: number, found: boolean): void { this.asked = t; if (found) this.beforeIt = this.near = null; }
  likes(P: RoomPlans, p: RoomPlan, was: Vec3, to: Vec3, c: readonly number[]): boolean {
    const a = Math.hypot(was[0] - c[0], was[2] - c[2]), b = Math.hypot(to[0] - c[0], to[2] - c[2]), turn = Math.cos(Math.atan2(was[2] - c[2], was[0] - c[0]) - Math.atan2(to[2] - c[2], to[0] - c[0]));
    return a > D.large.near && turn > Math.cos(O.like) && Math.max(a / b, b / a) < O.size && P.open(p, was, [c[0], c[1], c[2]]);
  }
}
