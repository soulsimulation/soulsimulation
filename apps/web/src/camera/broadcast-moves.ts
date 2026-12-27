// #5765 (after C21, part B): Broadcast's pans and gentle zooms, on top of the planner's pose (`?broadcast=new` only;
// Follow never runs this). Three moves, at most one a shot:
// - a pan: on the cut that opens a scene beat (not its high wide), the camera starts on the member farthest to one
//   side and turns slowly to the planner's own framing of the whole scene, carrying the eye across the group;
// - a pull-out: the same cut, when the group gives no pan: the lens opens from a little closer to the planner's own,
//   revealing the place round the scene;
// - a push-in: during a Soul's shot (a Soul beat, or a member closer), when that Soul starts speaking or acting, the
//   lens closes gently, stops before it would crop the Soul, and opens again if the Soul moves out of it.
// Why they are safe: none moves the eye. The planner keeps its place (never inside something solid, never under the
// ground); a pan only turns the camera where it stands and a zoom only changes the lens. A pan and a pull-out begin
// on a cut the planner makes anyway, and every other frame changes the view by a small, steady step: no new cuts.
// A move starts only when its subject is in the picture, and a push-in gives way before the Soul leaves it.
// #6507 (bound 3): the programme asks for variety (`want`): after two still shots the next shot opens with a move (a
// push-in from its first frame, on any beat: it starts at the planner's own lens, so it needs no cut), never the move
// type of the shot before, and after two shots at the medium scale a cut to a Soul opens closer (CLOSE).
// #6509: a beat of the programme asks a scale and a movement (`ask`). The lens is set so the shot's first Soul fills
// the share of the frame's height the scale asks (broadcast-sequences.ts `SCALES`, `Lens`, the rundown's measure), never cropping a Soul of the shot
// (a close keeps its Soul's head and chest), and the asked move is made on the cut that opens the beat: a pan across a
// scene, a pull-out (to the wide lens for W), a push-in (into the close for C). A beat that opens with no cut (the same
// framing, another scale) reaches its lens by a gentle zoom from the lens on screen, so nothing jumps.
// Plain logic over plain data: no page, no three.js, no clock of its own (the caller's `t`).
import type { Vec3 } from './planner/subject.ts';

export type MoveKind = 'pan' | 'push-in' | 'pull-out';

export const MOVES = {
  /** The lens a zoom reaches (a push-in) or starts from (a pull-out), as a share of the planner's (0.8: 20% closer). */
  zoom: 0.8,
  /** Seconds a push-in and a pull-out take. */
  push: 4, pull: 5,
  /** A pan's sweep (degrees) must be at least `panMin` to read as a pan and at most `panMax` to stay gentle; it takes
   *  at least `panFor` seconds and turns at most `panSpeed` degrees a second. */
  panMin: 8, panMax: 40, panFor: 7, panSpeed: 5,
  /** A pan or pull-out starts only on a cut within this many seconds of its beat's start. */
  late: 1.5,
  /** #11216: the most the drawn lens changes with no cut, degrees (tall) a second, whatever asks it (`SlowLens`). */
  lens: 8,
  /** A push-in starts at least this long after the last cut, on a cue no older than `cue` seconds. */
  settle: 2, cue: 3,
};
/** #6509: a beat's asked scale and movement (broadcast-programme.ts `Beat`). */
export type Ask = { scale: 'W' | 'M' | 'C'; move: 'still' | MoveKind };
/** #6507: a close opening: the lens a cut to a Soul starts at and closes to (shares of the planner's). */
export const CLOSE = { from: 0.7, to: 0.55 };
/** #6507: a close shot keeps the Soul's head and chest in the picture (its feet may leave it: that is what close is). */
export function headInView(eye: readonly number[], look: readonly number[], fov: number, aspect: number, p: readonly number[]): boolean {
  return onScreen(eye, look, fov, aspect, [p[0], p[1] + 1.75, p[2]], 0.9) && onScreen(eye, look, fov, aspect, [p[0], p[1] + 1.2, p[2]], 0.9);
}
/** #6507 bound 3: what the shot that opens now should be, from the two shots before it: `move` it moves from its first
 *  frame; `not` the move it must not repeat; `close` it opens closer than medium. */
export type Want = { move: boolean; not: string | null; close: boolean };
/** #6507 bound 3: the want from the last two shots (oldest first; `move` 'still' for none, `scale` A/W/M/C or null). */
export function want(prior: readonly { move: string; scale: string | null }[]): Want {
  const last = prior.slice(-2);
  return { move: last.length === 2 && last.every((r) => r.move === 'still'), not: last.at(-1)?.move && last.at(-1)!.move !== 'still' ? last.at(-1)!.move : null,
    close: last.length === 2 && last.every((r) => r.scale === 'M') };
}

/** The planner's pose this frame, as the stage has it. */
export type MovePose = { eye: Vec3; look: Vec3; fov: number; cut: boolean };
export type MoveIn = {
  t: number; pose: MovePose; aspect: number;
  /** The running beat (the same object while it runs), its kind and whether it opens on the scene's high wide. */
  beat: object; kind: 'soul' | 'scene' | 'member'; wide: boolean;
  /** Where the shot's Souls stand (feet): the lead's alone for a Soul's shot, every member's for a scene. */
  souls: readonly (readonly number[])[];
  /** The shot's Soul started speaking or acting this frame (a Soul's shot only). */
  cue: boolean;
  /** #6507: what the programme asks of a shot that opens this frame (bound 3). */
  want?: Want;
  /** #6509: the beat's scale and movement; `souls[0]` is the Soul the scale is measured on. */
  ask?: Ask;
  /** Indoors: the widest lens drawn, degrees tall, whatever a scale, a fit or a move asks. */
  most?: number;
  /** Indoors: the share of the frame's height the shot's first Soul keeps at least, unless a Soul of the shot would be cropped. */
  tall?: number;
};
export type MoveOut = { eye: Vec3; look: Vec3; fov: number; move: MoveKind | null };

export type Running =
  | { kind: 'pan'; from: number; turn: number; for: number }
  | { kind: 'pull-out'; from: number; start: number }
  | { kind: 'push-in'; scale: number; last: number; to: number; close?: true };

export const D = Math.PI / 180;
export const ease = (x: number) => (x <= 0 ? 0 : x >= 1 ? 1 : x * x * (3 - 2 * x));

/** Whether the point `q` is in the picture from `eye` looking at `look`, with a lens of `fov` degrees (vertical). */
export function onScreen(eye: readonly number[], look: readonly number[], fov: number, aspect: number, q: readonly number[], margin = 0.95): boolean {
  return offCentre(eye, look, fov, aspect, q) <= margin;
}
/** How far from the picture's middle the point `q` stands (1: at an edge; Infinity: behind the lens). */
function offCentre(eye: readonly number[], look: readonly number[], fov: number, aspect: number, q: readonly number[]): number {
  let fx = look[0] - eye[0], fy = look[1] - eye[1], fz = look[2] - eye[2];
  const fl = Math.hypot(fx, fy, fz) || 1; fx /= fl; fy /= fl; fz /= fl;
  let rx = -fz, rz = fx; const rl = Math.hypot(rx, rz) || 1; rx /= rl; rz /= rl;
  const ux = -rz * fy, uy = rz * fx - rx * fz, uz = rx * fy;
  const hx = q[0] - eye[0], hy = q[1] - eye[1], hz = q[2] - eye[2];
  const z = hx * fx + hy * fy + hz * fz;
  if (z <= 0.3) return Infinity;
  const half = Math.tan((fov * D) / 2);
  return Math.max(Math.abs((hx * rx + hz * rz) / (z * half * aspect)), Math.abs((hx * ux + hy * uy + hz * uz) / (z * half)));
}

/** A Soul standing at `p` is in the picture: its head and its feet. */
export function soulInView(eye: readonly number[], look: readonly number[], fov: number, aspect: number, p: readonly number[]): boolean {
  return onScreen(eye, look, fov, aspect, [p[0], p[1] + 1.7, p[2]]) && onScreen(eye, look, fov, aspect, [p[0], p[1] + 0.1, p[2]]);
}

/** `look` turned round the vertical through `eye` by `a` radians. */
export function turned(eye: Vec3, look: Vec3, a: number): Vec3 {
  const x = look[0] - eye[0], z = look[2] - eye[2], c = Math.cos(a), s = Math.sin(a);
  return [eye[0] + x * c - z * s, look[1], eye[2] + x * s + z * c];
}

/** The bearing of `p` (at chest height) from `eye`, against the bearing of `look`, in radians (-pi, pi]. */
function bearing(eye: Vec3, look: Vec3, p: readonly number[]): number {
  const a = Math.atan2(p[2] - eye[2], p[0] - eye[0]) - Math.atan2(look[2] - eye[2], look[0] - eye[0]);
  return Math.atan2(Math.sin(a), Math.cos(a));
}

export class Moves {
  protected run: Running | null = null;
  protected beat: object | null = null; protected beatAt = -Infinity;
  protected lastCut = -Infinity; protected cueAt = -Infinity;
  /** Whether this shot (since the last cut) has had its move. */
  protected spent = false;

  /** Broadcast left the planner: nothing carries over. */
  /** #6509: a beat that asks a scale (broadcast-sequences.ts's `Lens`); here none is asked. */
  protected asked(m: MoveIn, _a: Ask): MoveOut { return this.shape(m); }
  reset(): void { this.run = null; this.beat = null; this.spent = false; this.cueAt = -Infinity; this.lens = null; this.zoom = null; this.toward = 0; }
  /** #6509: the lens shown last frame (a share of the planner's; null: none yet) and a change of lens running. */
  protected lens: number | null = null;
  /** `share` (#7010): the zoom starts from the lens at which the shot's first Soul fills this share of the frame, read
   *  each frame, not from a lens fixed when it began. */
  protected zoom: { from: number; at: number; for: number; move: MoveKind; share?: number } | null = null;
  /** #6509: how far the look has turned to the centre of a closer scale (0 to 1), and the last frame's time. */
  protected toward = 0; protected lastT = 0;

  /** The move on screen, or null. */
  get move(): MoveKind | null { return this.run?.kind ?? null; }

  apply(m: MoveIn): MoveOut {
    if (m.ask) return this.asked(m, m.ask);
    const { t, pose } = m;
    if (m.beat !== this.beat) { this.beat = m.beat; this.beatAt = t; this.cueAt = -Infinity; }
    if (pose.cut) { this.lastCut = t; this.run = null; this.spent = false; }
    if (m.cue) this.cueAt = t;
    if (!this.run && !this.spent && m.want && t === this.beatAt && this.opening(m, m.want)) return this.shape(m);
    if (!this.run && !this.spent) this.start(m);
    return this.shape(m);
  }

  /** #6507 bound 3: a shot opening this frame moves from its first frame when asked (a scene's pan or pull-out on a cut,
   *  else a push-in), never as the shot before did, and opens closer when asked; whether a move began. */
  private opening(m: MoveIn, w: Want): boolean {
    const { t, pose } = m;
    if (w.close && pose.cut && m.kind !== 'scene' && w.not !== 'push-in' && m.souls.length === 1 && headInView(pose.eye, pose.look, pose.fov * CLOSE.from, m.aspect, m.souls[0])) {
      this.spent = true; this.run = { kind: 'push-in', scale: CLOSE.from, last: t, to: CLOSE.to, close: true }; return true;
    }
    if (!w.move) return false;
    if (m.kind === 'scene' && pose.cut && !m.wide) { this.start(m, w.not); if (this.run) return true; this.spent = false; }
    if (w.not === 'push-in' || !m.souls.length || !m.souls.every((p) => soulInView(pose.eye, pose.look, pose.fov, m.aspect, p))) return false;
    this.spent = true; this.run = { kind: 'push-in', scale: 1, last: t, to: MOVES.zoom }; return true;
  }

  protected start(m: MoveIn, not: string | null = m.want?.not ?? null): void {
    const { t, pose } = m;
    if (m.kind === 'scene') {
      // on the cut that opens a scene beat; its high wide is the planner's own move down
      if (!pose.cut || m.wide || t - this.beatAt > MOVES.late || m.souls.length < 2) return;
      this.spent = true;
      // the member farthest to one side, from where the camera stands
      let far = 0;
      for (const p of m.souls) { const b = bearing(pose.eye, pose.look, [p[0], p[1] + 1.2, p[2]]); if (Math.abs(b) > Math.abs(far)) far = b; }
      const deg = Math.abs(far) / D;
      if (deg >= MOVES.panMin && deg <= MOVES.panMax && not !== 'pan') {
        // that member must be in the picture where the pan starts
        const p = m.souls.find((s) => Math.abs(bearing(pose.eye, pose.look, [s[0], s[1] + 1.2, s[2]]) - far) < 1e-9)!;
        if (soulInView(pose.eye, turned(pose.eye, pose.look, far), pose.fov, m.aspect, p)) {
          this.run = { kind: 'pan', from: t, turn: far, for: Math.max(MOVES.panFor, deg / MOVES.panSpeed) };
          return;
        }
      }
      // no pan: a pull-out, from the closest lens that keeps every member in the picture (#6507: not after a pull-out)
      if (not === 'pull-out') return;
      for (let k = MOVES.zoom; k <= 0.9 + 1e-9; k += 0.05) {
        if (m.souls.every((p) => soulInView(pose.eye, pose.look, pose.fov * k, m.aspect, p))) { this.run = { kind: 'pull-out', from: t, start: k }; return; }
      }
      return;
    }
    // a Soul's shot: a push-in when it starts speaking or acting, once it has settled after the cut
    if (t - this.cueAt > MOVES.cue || t - this.lastCut < MOVES.settle || m.souls.length !== 1) return;
    if (!soulInView(pose.eye, pose.look, pose.fov, m.aspect, m.souls[0])) return;
    this.spent = true;
    this.run = { kind: 'push-in', scale: 1, last: t, to: MOVES.zoom };
  }

  protected shape(m: MoveIn): MoveOut {
    const { t, pose } = m, r = this.run;
    const eye: Vec3 = [pose.eye[0], pose.eye[1], pose.eye[2]];
    if (!r) return { eye, look: [pose.look[0], pose.look[1], pose.look[2]], fov: pose.fov, move: null };
    if (r.kind === 'pan') {
      const x = (t - r.from) / r.for;
      if (x >= 1) { this.run = null; return { eye, look: [pose.look[0], pose.look[1], pose.look[2]], fov: pose.fov, move: null }; }
      return { eye, look: turned(eye, pose.look, r.turn * (1 - ease(x))), fov: pose.fov, move: 'pan' };
    }
    if (r.kind === 'pull-out') {
      const x = (t - r.from) / MOVES.pull;
      if (x >= 1) { this.run = null; return { eye, look: [pose.look[0], pose.look[1], pose.look[2]], fov: pose.fov, move: null }; }
      return { eye, look: [pose.look[0], pose.look[1], pose.look[2]], fov: pose.fov * (r.start + (1 - r.start) * ease(x)), move: 'pull-out' };
    }
    // push-in: the lens closes at a steady rate while the Soul stays in the picture, stops where the next step would
    // crop it, and opens four times as fast once the Soul is cropped (the planner's own lens frames it whole); it holds
    // until the next cut
    const dt = Math.max(0, Math.min(0.1, t - r.last)), rate = (1 - MOVES.zoom) / MOVES.push;
    r.last = t;
    // (#6507: every Soul of the shot stays in the picture; a close opening goes deeper, to its own `to`)
    const seen = (k: number) => m.souls.length > 0 && m.souls.every((p) => (r.close ? headInView : soulInView)(eye, pose.look, pose.fov * k, m.aspect, p));
    const next = Math.max(r.to, r.scale - rate * dt);
    if (seen(next)) r.scale = next;
    else if (!seen(r.scale)) r.scale = Math.min(1, r.scale + 4 * rate * dt);
    return { eye, look: [pose.look[0], pose.look[1], pose.look[2]], fov: pose.fov * r.scale, move: 'push-in' };
  }
}

/** The highest a body drawn reaches, its hair too (metres). */
const TALLEST = 2.05;
/** #11216: the lens as it is drawn (the last thing done to a planner's frame, WorldBroadcast.ts `sample`). Between two
 *  cuts it goes to the lens asked by at most `MOVES.lens` degrees a second, starting and stopping softly; on a cut, and
 *  after a second not drawn, it is the lens asked, at once (not on a cut to the same picture, from the same place the
 *  same way: only the lens would jump). Broadcast itself goes on from the pose it asked: no shot, place or cut depends
 *  on this. */
export class SlowLens {
  private fov = 0; private speed = 0; private at = -Infinity; private from: Vec3 = [0, 0, 0]; private to: Vec3 = [0, 0, 0]; private turn = [0, 0];
  /** Something else is on screen: the next lens is drawn as asked. */
  reset(): void { this.at = -Infinity; }
  /** The pose asked at `t`, as it is drawn. `cut`: this frame is one. `lead`: where the shot's first Soul stands: where
   *  the narrower lens would crop its head, the look turns to it by as little as keeps it in. */
  draw(t: number, eye: Vec3, look: Vec3, asked: number, cut: boolean, aspect: number, lead?: readonly number[]): { look: Vec3; fov: number } {
    const dt = Math.max(0, Math.min(0.1, t - this.at)), gap = asked - this.fov, most = MOVES.lens;
    if (cut && Math.hypot(eye[0] - this.from[0], eye[1] - this.from[1], eye[2] - this.from[2]) < 0.5 && onScreen(eye, look, 16, 1, this.to, 1)) cut = false;
    if (!(Math.abs(t - this.at) <= 1)) cut = true;
    this.at = t; this.from = eye; this.to = look;
    if (cut) this.speed = 0; else this.speed += Math.max(-4 * most * dt, Math.min(4 * most * dt, Math.max(-most, Math.min(most, gap * 3)) - this.speed));
    const step = this.speed * dt, there = cut || Math.abs(gap) < 0.01 || step * gap >= 0 && Math.abs(step) >= Math.abs(gap);
    this.fov = there ? asked : this.fov + step;
    // (the turn to the head is itself spread over about 0.3 s, but on a cut)
    const bearing = (l: Vec3) => { const x = l[0] - eye[0], y = l[1] - eye[1], z = l[2] - eye[2]; return [Math.atan2(z, x), Math.atan2(y, Math.hypot(x, z)), Math.hypot(x, y, z)]; };
    const a = bearing(look), b = bearing(this.kept(eye, this.lifted(eye, look, asked, aspect, lead), asked, aspect, lead)), soft = cut ? 1 : 1 - Math.exp(-dt / 0.1), yaw = b[0] - a[0];
    this.turn = [Math.atan2(Math.sin(yaw), Math.cos(yaw)), b[1] - a[1]].map((v, i) => this.turn[i] + (v - this.turn[i]) * soft);
    if (Math.hypot(this.turn[0], this.turn[1]) < 1e-4) return { look, fov: this.fov };
    const to = a[0] + this.turn[0], up = a[1] + this.turn[1], flat = Math.cos(up) * a[2];
    return { look: [eye[0] + Math.cos(to) * flat, eye[1] + Math.sin(up) * a[2], eye[2] + Math.sin(to) * flat], fov: this.fov };
  }
  /** `look` lifted by the least that shows the Soul at `lead` as far up as the picture asked does, to `TALLEST` (a head may
   *  stand higher than 1.75 m; where head and feet don't both fit, the head wins). */
  private lifted(eye: Vec3, look: Vec3, asked: number, aspect: number, lead?: readonly number[]): Vec3 {
    if (!lead || this.fov >= asked) return look;
    const x = look[0] - eye[0], y = look[1] - eye[1], z = look[2] - eye[2], flat = Math.hypot(x, z) || 1e-6, tilt = Math.atan2(y, flat);
    const far = ((lead[0] - eye[0]) * x + (lead[2] - eye[2]) * z) / flat, aside = Math.abs((lead[0] - eye[0]) * z - (lead[2] - eye[2]) * x) / flat;
    if (far < 0.3) return look;
    const top = far * Math.tan(Math.min(1.5, tilt + asked * D / 2)), out = aside / (far * Math.tan(asked * D / 2) * aspect);
    const up = Math.atan2(Math.min(lead[1] + TALLEST - eye[1], top) - 5 * Math.max(0, out - 0.9), far) - this.fov * D / 2;
    return up > tilt ? [look[0], eye[1] + Math.tan(up) * flat, look[2]] : look;
  }
  /** `look` turned by the least that keeps the head and chest of the Soul at `lead` in the picture drawn (near an edge in
   *  the picture asked, no further out than there; well out of it there, no turn). */
  private kept(eye: Vec3, look: Vec3, asked: number, aspect: number, lead?: readonly number[]): Vec3 {
    if (!lead || this.fov >= asked) return look;
    const at = (w: number): Vec3 => [look[0] + (lead[0] - look[0]) * w, look[1] + (lead[1] + 1.475 - look[1]) * w, look[2] + (lead[2] - look[2]) * w];
    const off = (l: Vec3, fov: number) => Math.max(...[1.75, 1.2].map((h) => offCentre(eye, l, fov, aspect, [lead[0], lead[1] + h, lead[2]]))), out = off(look, asked), edge = Math.max(0.9, out * Math.max(1, 3 * out - 2));
    if (off(look, this.fov) <= edge) return look;
    let lo = 0, hi = 1;
    for (let i = 0; i < 16; i++) { const w = (lo + hi) / 2; if (off(at(w), this.fov) <= edge) hi = w; else lo = w; }
    return at(hi);
  }
}
