// #10945: where in a room Broadcast films from. A place from which a face shows (turned to the lens within `turn`, in the picture, nobody before it) comes
// before any other. Of these, one a picture was taken from within `again` s (`near` m from it or less, looking the same way within `like`) comes after the
// others, one left less than `just` s ago after all; each time it was used in the last `long` s costs `cost`, and as much again a place about as far off
// (`size` times) as the last. Never where somebody stands, nor in the way of who walks; whoever walks is else filmed as before.
// Interior asks it (`Interior.direct`); only Broadcast's sequences hold one, so Follow never downloads it.
import { OLD, type RoomPlan, type RoomPlans, type Shows, type Spotted } from './interior.ts';
import { DEG } from './planner/shots.ts';
import type { Vec3 } from './planner/subject.ts';
import { inRing } from './space-map/space-map.ts';

export { OtherSides } from './other-side.ts';

export const PLACES = { turn: 75 * DEG, again: 60, just: 20, within: 4, long: 300, most: 40, near: 1, like: 30 * DEG, cost: 1.5, size: 1.4, in: 0.85, wide: 0.3, some: 0.5, by: 5, floor: 1.5, ahead: 4, beside: 1.2, body: 0.9, round: 12 };
const P = PLACES;
const WALKS = /^(walk|jog|run)/;
/** Drawn doing nothing, or at rest on a seat. */
const NOTHING = /^((idle|stand|walk|jog|run|turn).*|sit|lie|lean)$/;
type Use = { eye: Vec3; dx: number; dz: number; far: number; at: number };
type Drawn = Readonly<Record<string, { p?: readonly number[]; yaw?: unknown; activity?: unknown } | undefined>>;

export class UsedPlaces implements Shows {
  private uses: Use[] = []; private now = 0; private lead: readonly number[] = [0, 0, 0]; private drawn: Drawn = {}; private about: (id: string) => boolean = () => false;
  /** This frame: who is drawn, where the shot's first Soul stands, and whom the shot is about. */
  at(now: number, drawn: Drawn, lead: readonly number[], about: (id: string) => boolean): this {
    if (now < this.now) this.uses = this.vain = [];
    this.now = now; this.drawn = drawn; this.lead = lead; this.about = about; return this;
  }
  /** The picture shown this frame, from `eye` toward `look`; one that moves is one place, where it is now. It outlives a leave of the stage. */
  stood(eye: Vec3, look: Vec3): void {
    const x = look[0] - eye[0], z = look[2] - eye[2], l = Math.hypot(x, z) || 1, on = this.uses.at(-1), t = this.now;
    if (on && t - on.at < 1 && Math.hypot(on.eye[0] - eye[0], on.eye[2] - eye[2]) < 0.5 && (on.dx * x + on.dz * z) / l > 0.94) { on.at = t; on.eye = [eye[0], eye[1], eye[2]]; on.dx = x / l; on.dz = z / l; return; }
    this.uses = this.uses.filter((u) => t - u.at < P.long).slice(1 - P.most);
    this.uses.push({ eye: [eye[0], eye[1], eye[2]], dx: x / l, dz: z / l, far: Math.hypot(this.lead[0] - eye[0], this.lead[2] - eye[2]), at: t });
  }
  /** The room filmed last, once `within` pictures in a row were taken in it: then one from outside through a door comes first, face or not. */
  private out: RoomPlan['ring'] | null = null;
  doors(p: RoomPlan): [number, number, number][] {
    const last = this.uses.slice(-P.within); this.out = last.length === P.within && last.every((u) => inRing(p.ring, u.eye[0], u.eye[2])) ? p.ring : null;
    return this.uses.some((u) => this.now - u.at < P.again && inRing(p.ring, u.eye[0], u.eye[2])) ? p.spots.filter((s) => s.kind === 'door').map((s) => [s.x, s.z, 0]) : [];
  }
  /** Places tried in vain (behind a partition the map doesn't know, a face hidden) come last for `long` s, while the first Soul stays about there. */
  private vain: { x: number; z: number; at: number; lead: readonly number[] }[] = [];
  missed(e: Vec3): void { this.vain = [...this.vain.filter((v) => this.now - v.at < P.long).slice(1 - P.most), { x: e[0], z: e[2], at: this.now, lead: this.lead }]; }
  private inVain(e: Vec3): boolean { return this.vain.some((v) => this.now - v.at < P.long && Math.hypot(v.x - e[0], v.z - e[2]) < 0.3 && Math.hypot(v.lead[0] - this.lead[0], v.lead[2] - this.lead[2]) < 0.5); }
  sees(R: RoomPlans, { e, faces }: Spotted, y: number): boolean {
    return !faces?.length || faces.some(([x, z]) => R.line(e, e[0] + (x - e[0]) * 0.85, e[1] + (y + 1.5 - e[1]) * 0.85, e[2] + (z - e[2]) * 0.85));
  }
  rate(s: Spotted, lead: Vec3, lens: number, aspect: number, all: readonly number[]): void {
    const e = s.e, d = Math.hypot(e[0] - lead[0], e[2] - lead[2]) || 1, was = this.uses.at(-1)?.far, faces = this.faces(e, lead, lens, aspect, all);
    const uses = this.uses.filter((u) => Math.hypot(u.eye[0] - e[0], u.eye[2] - e[2]) <= P.near && ((lead[0] - e[0]) * u.dx + (lead[2] - e[2]) * u.dz) / d > Math.cos(P.like));
    const ago = this.now - Math.max(-Infinity, ...uses.map((u) => u.at));
    // (whoever walks is not met from ahead: as a room is filmed without this rule)
    if (this.near().walks) { s.score -= this.beside(e) || this.inWay(e) ? 3 * OLD : 0; return; }
    s.score -= (this.beside(e) ? 6 * OLD : 0) + (this.inVain(e) || this.inWay(e) ? 3 * OLD : 0) + (ago < P.just ? 2 * OLD : ago < P.again ? OLD * 0.4 : 0) + (this.out && !inRing(this.out, e[0], e[2]) ? -OLD * 0.2 : faces.length ? 0 : OLD * 0.8) + P.cost * (uses.length + (was && Math.max(was / d, d / was) < P.size ? 1 : 0)) - P.some * Math.min(1, Math.max(0, faces.length - 1)); s.faces = faces;
  }
  /** Who is drawn near the shot's first Soul, and whether that one walks: gathered once a frame, when a place is looked for. */
  private around: { drawn: Drawn; by: { p: readonly number[]; yaw: number; walks: boolean }[]; walks: boolean } | null = null;
  private near() {
    if (this.around?.drawn === this.drawn) return this.around;
    const by: { p: readonly number[]; yaw: number; walks: boolean }[] = [], [x, , z] = this.lead;
    for (const id in this.drawn) { const b = this.drawn[id], p = b?.p; if (p && Math.hypot(p[0] - x, p[2] - z) < P.round) by.push({ p, yaw: typeof b.yaw === 'number' ? b.yaw : NaN, walks: WALKS.test(String(b.activity)) }); }
    return this.around = { drawn: this.drawn, by, walks: by.some((b) => b.walks && b.p[0] === x && b.p[2] === z) };
  }
  /** Whether somebody stands where the camera would. */
  private beside(e: Vec3): boolean { return this.near().by.some(({ p }) => Math.hypot(p[0] - e[0], p[2] - e[2]) < P.body && e[1] - p[1] > 0 && e[1] - p[1] < 2.5); }
  /** Whether somebody walks towards `e`. */
  private inWay(e: Vec3): boolean {
    return this.near().by.some(({ p, yaw, walks }) => {
      if (!walks) return false;
      const x = e[0] - p[0], z = e[2] - p[2], c = Math.cos(yaw), s = Math.sin(yaw), on = x * c + z * s;
      return on > 0 && on < P.ahead && Math.abs(x * s - z * c) < P.beside && Math.abs(e[1] - p[1]) < 2.5;
    });
  }
  /** The faces (x, z) a camera at `e` that looks at `lead` through `lens` degrees shows, of whoever does something near the shot's first Soul, or is what it is about. */
  private faces(e: Vec3, lead: Vec3, lens: number, aspect: number, all: readonly number[]): [number, number][] {
    const to = Math.atan2(lead[2] - e[2], lead[0] - e[0]), half = Math.atan(Math.tan((lens * DEG) / 2) * aspect * P.in), out: [number, number][] = [], [x, y, z] = this.lead;
    for (const id in this.drawn) {
      const b = this.drawn[id], p = b?.p, a = b?.activity; if (!p || typeof b.yaw !== 'number' || typeof a !== 'string' || a === 'sleep' || Math.hypot(p[0] - x, p[2] - z) > P.by || Math.abs(p[1] - y) > P.floor || (NOTHING.test(a) && !this.about(id))) continue;
      const dx = p[0] - e[0], dz = p[2] - e[2], d = Math.hypot(dx, dz) || 1, way = Math.atan2(dz, dx);
      if (Math.cos(way - to) < Math.cos(half) || Math.cos(way + Math.PI - b.yaw) < Math.cos(P.turn)) continue;
      let free = true;
      for (let i = 0; i < all.length && free; i += 3) { const u = ((all[i] - e[0]) * dx + (all[i + 2] - e[2]) * dz) / (d * d); if (u > 0.05 && u < 1 - 0.25 / d && Math.hypot(e[0] + dx * u - all[i], e[2] + dz * u - all[i + 2]) < P.wide) free = false; }
      if (free) out.push([p[0], p[2]]);
    }
    return out;
  }
}
