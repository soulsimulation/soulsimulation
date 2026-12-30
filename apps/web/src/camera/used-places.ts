// #10945: where in a room Broadcast films from. A place from which a face shows (turned to the lens within `turn`, in the picture, nobody before it) comes
// before any other. Of these, one a picture was taken from in the last `long` s (`near` m from it or less, looking the same way within `like`) comes after the
// others, one left less than `just` s ago after all; until `long` s are over it costs up to `old` of `OLD`, the less the longer ago, so of those used the one
// longest ago comes first (#12125); a place beside it (within `about` of the room's width, 3 m at the most) that shows much the same costs up to `alike`; each time it was used in that time costs `cost`, and as much again a place about as far off (`size` times) as the last. While somebody there speaks a place that does not show that face costs `voice` of `OLD` (#12126). Never where somebody stands; while somebody walks about in it only the pictures used count, and those only in a room of `roomy` m² or more; there a place more than `wall` m from every wall costs `midst` of `OLD`: they would come through the lens.
// Interior asks it (`Interior.direct`); only Broadcast's sequences hold one, so Follow never downloads it.
import type { RoomPlan, RoomPlans, Shows, Spotted } from './interior.ts';
import { OLD, toEdge } from './interior-numbers.ts';
import { DEG } from './planner/shots.ts';
import type { Vec3 } from './planner/subject.ts';
import { inRing } from './space-map/space-map.ts';

export { OtherSides } from './other-side.ts';

/** (`again`: how long a room counts as just filmed, so that its doors are looked from too.) */
export const PLACES = { turn: 75 * DEG, again: 60, just: 20, within: 4, long: 300, most: 40, near: 1, few: 8, like: 30 * DEG, cost: 1.5, size: 1.4, old: 0.5, about: 0.2, alike: 0.3, voice: 0.5, roomy: 60, wall: 1, midst: 1.5, in: 0.85, wide: 0.3, some: 0.5, by: 5, floor: 1.5, body: 0.9, round: 12 };
const P = PLACES;
const WALKS = /^(walk|jog|run)/;
/** Drawn doing nothing, or at rest on a seat. */
const NOTHING = /^((idle|stand|walk|jog|run|turn).*|sit|lie|lean)$/;
type Use = { eye: Vec3; dx: number; dz: number; far: number; at: number; lead: readonly number[]; from: Vec3 };
type Drawn = Readonly<Record<string, { p?: readonly number[]; yaw?: unknown; activity?: unknown } | undefined>>;

export class UsedPlaces implements Shows {
  private uses: Use[] = []; private now = 0; private lead: readonly number[] = [0, 0, 0]; private drawn: Drawn = {}; private everybody: Drawn = {}; private about: (id: string) => boolean = () => false; private says: (id: string) => boolean = () => false;
  /** This frame: who may be in the picture, where the shot's first Soul stands, whom the shot is about, and everybody drawn (a scene stayed on holds only its own). */
  at(now: number, drawn: Drawn, lead: readonly number[], about: (id: string) => boolean, everybody: Drawn = drawn, says: (id: string) => boolean = () => false): this {
    if (now < this.now) this.uses = this.vain = [];
    this.now = now; this.everybody = everybody; this.drawn = drawn; this.lead = lead; this.about = about; this.says = says; return this;
  }
  /** The picture shown this frame, from `eye` toward `look`; one that moves is one place, where it is now. It outlives a leave of the stage. */
  stood(eye: Vec3, look: Vec3): void {
    const x = look[0] - eye[0], z = look[2] - eye[2], l = Math.hypot(x, z) || 1, on = this.uses.at(-1), t = this.now;
    if (on && t - on.at < 1 && Math.hypot(on.eye[0] - eye[0], on.eye[2] - eye[2]) < 0.5 && (on.dx * x + on.dz * z) / l > 0.94) { on.at = t; on.eye = [eye[0], eye[1], eye[2]]; on.dx = x / l; on.dz = z / l; return; }
    this.uses = this.uses.filter((u) => t - u.at < P.long).slice(1 - P.most);
    this.uses.push({ eye: [eye[0], eye[1], eye[2]], dx: x / l, dz: z / l, far: Math.hypot(this.lead[0] - eye[0], this.lead[2] - eye[2]), at: t, lead: this.lead, from: [eye[0], eye[1], eye[2]] });
  }
  /** In the open: where whoever stands (or sits) at `lead` was filmed from in the last `long` s, the last `few` places (of a picture that moved its start and its end), but not where the camera is now: the
   *  planner takes none of them for its next picture (#12125: the same best place each time it came back to somebody). */
  left(lead: readonly number[], eye: readonly number[], t: number): Vec3[] {
    const out: Vec3[] = [], off = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[2] - b[2]);
    for (let k = this.uses.length - 1; k >= 0 && out.length < P.few; k--) { const u = this.uses[k]; if (t - u.at < P.long && t - u.at > 1 && off(u.lead, lead) < P.near) for (const p of [u.from, u.eye]) if (off(p, eye) > 2 * P.near && !out.some((e) => off(e, p) < P.near)) out.push(p); }
    return out;
  }
  /** The room filmed last, once `within` pictures in a row were taken in it: then one from outside through a door that shows a face comes first. */
  private out: RoomPlan['ring'] | null = null;
  /** Whether somebody walks in the room a place is looked for in. */
  private walked = false; private aside = 0; private ring: RoomPlan['ring'] | null = null;
  doors(p: RoomPlan): [number, number, number][] {
    this.aside = Math.min(3, P.about * Math.sqrt(p.area));
    this.walked = this.near().by.some((b) => b.walks && Math.abs(b.p[1] - p.y0) < P.floor && inRing(p.ring, b.p[0], b.p[2]));
    if (this.walked) { this.out = null; this.ring = p.area < P.roomy ? null : p.ring; return []; }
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
    // (and a place beside it, from which the picture is much the same: about as far off, the same way)
    let like = Infinity; for (const u of this.uses) if (Math.hypot(u.eye[0] - e[0], u.eye[2] - e[2]) <= this.aside && ((lead[0] - e[0]) * u.dx + (lead[2] - e[2]) * u.dz) / d > Math.cos(P.like) && Math.max(u.far / d, d / u.far) < P.size) like = Math.min(like, this.now - u.at);
    const back = (ago < P.just ? 2 * OLD : ago < P.long ? OLD * P.old * (1 - ago / P.long) : 0) + (like < P.long ? OLD * P.alike * (1 - like / P.long) : 0) + P.cost * uses.length, mute = this.mute ? OLD * P.voice : 0;
    // (somebody who walks about in the room comes by every place in it: filmed as without this rule, from its edges; in a large one not in the same picture again, #12125)
    if (this.walked) { if (this.ring && this.uses.length) s.score -= Math.min(back, OLD) + mute + (toEdge(this.ring, e[0], e[2]).d > P.wall ? OLD * P.midst : 0); return; }
    s.score -= (this.beside(e) ? 6 * OLD : 0) + (this.inVain(e) ? 3 * OLD : 0) + back + mute + (!faces.length ? OLD * (this.hides ? 1.1 : 0.8) : this.out && !inRing(this.out, e[0], e[2]) ? -OLD * 0.2 : 0) + (was && Math.max(was / d, d / was) < P.size ? P.cost : 0) - P.some * Math.min(1, Math.max(0, faces.length - 1)); s.faces = faces;
    // (a back over somebody's face counts as a Soul that fills the picture: after every other place, however few of those hold)
    if (!faces.length && this.hides) s.share = Math.max(s.share, 1);
  }
  /** Who is drawn near the shot's first Soul: gathered once a frame, when a place is looked for. */
  private around: { drawn: Drawn; by: { p: readonly number[]; walks: boolean }[] } | null = null;
  private near() {
    if (this.around?.drawn === this.everybody) return this.around;
    const by: { p: readonly number[]; walks: boolean }[] = [], [x, , z] = this.lead;
    for (const id in this.everybody) { const b = this.everybody[id], p = b?.p; if (p && Math.hypot(p[0] - x, p[2] - z) < P.round) by.push({ p, walks: WALKS.test(String(b.activity)) }); }
    return this.around = { drawn: this.everybody, by };
  }
  /** Whether somebody stands where the camera would. */
  private beside(e: Vec3): boolean { return this.near().by.some(({ p }) => Math.hypot(p[0] - e[0], p[2] - e[2]) < P.body && e[1] - p[1] > 0 && e[1] - p[1] < 2.5); }
  /** Whether somebody stands before a face that is turned to the camera last asked about: a back over it, the worst of the places without a face. */
  private hides = false;
  /** #12126: whether somebody there speaks whose face it does not show. */
  private mute = false;
  /** The faces (x, z) a camera at `e` that looks at `lead` through `lens` degrees shows, of whoever does something near the shot's first Soul, or is what it is about. */
  private faces(e: Vec3, lead: Vec3, lens: number, aspect: number, all: readonly number[]): [number, number][] {
    const to = Math.atan2(lead[2] - e[2], lead[0] - e[0]), half = Math.atan(Math.tan((lens * DEG) / 2) * aspect * P.in), out: [number, number][] = [], [x, y, z] = this.lead; this.hides = this.mute = false; let voices = 0, heard = 0;
    for (const id in this.drawn) {
      const b = this.drawn[id], p = b?.p, a = b?.activity; if (!p || typeof b.yaw !== 'number' || typeof a !== 'string' || a === 'sleep' || Math.hypot(p[0] - x, p[2] - z) > P.by || Math.abs(p[1] - y) > P.floor || (NOTHING.test(a) && !this.about(id))) continue;
      const speaks = this.says(id); if (speaks) voices++; const dx = p[0] - e[0], dz = p[2] - e[2], d = Math.hypot(dx, dz) || 1, way = Math.atan2(dz, dx);
      if (Math.cos(way - to) < Math.cos(half) || Math.cos(way + Math.PI - b.yaw) < Math.cos(P.turn)) continue;
      let free = true;
      for (let i = 0; i < all.length && free; i += 3) { const u = ((all[i] - e[0]) * dx + (all[i + 2] - e[2]) * dz) / (d * d); if (u > 0.05 && u < 1 - 0.25 / d && Math.hypot(e[0] + dx * u - all[i], e[2] + dz * u - all[i + 2]) < P.wide) free = false; }
      if (free) { out.push([p[0], p[2]]); if (speaks) heard++; } else this.hides = true;
    }
    this.mute = heard < voices;
    return out;
  }
}
