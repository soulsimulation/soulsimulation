import * as THREE from 'three';
import {turn, UP} from '../../../mars/viewer/app/engine-view/rig.ts';
/** #9194: a Soul that walks past somebody closer than their two bodies are wide turns its shoulder: the narrow side of its
 *  upper body goes toward the nearest one, and its arms come in. A light brush gives a light turn, the closest squeeze the
 *  whole one. Read from the drawn places and the bodies' sizes alone: the world's own mark of a squeeze (its walk's
 *  `F_SHOULDER`) is in no copy, and ends before the two are clear of each other.
 *  Render-time only, like WorldIdleLife: applied after the rig is posed, undone right after the draw. The feet, the place and
 *  the pace stay the world's, and the one passed is not turned by it. */
export type ShoulderSoul = {id: string; root: THREE.Object3D | null; p: readonly [number, number, number]; yaw: number; activity: string;
  /** Its size class, as its body's catalogue row gives it; absent: standard. */
  size?: string;
  /** Its upper body or a hand belongs to something else now: a load carried with others, a held hand, a touched place, a seat. */
  owned?: boolean;
  /** A thing is in a hand: the arms stay as that thing needs them. */
  holding?: boolean;
  /** Wholly outside the view this frame. */
  offscreen?: boolean};

/** Each size class's radius, m (the world's `replica::kinds::sizes`; WorldShoulderTurn.test.ts holds the two alike). */
export const BODY_RADIUS: Readonly<Record<string, number>> = {small: .2, standard: .28, medium: .39, large: .5, giant: 1.3};
const radiusOf = (s: ShoulderSoul) => BODY_RADIUS[s.size ?? 'standard'] ?? BODY_RADIUS.standard;
/** The whole turn (rad) of the upper body, and the share of the two radii at which it is reached: the world's last squeeze. */
export const SHOULDER_TURN = 1.1, FULL_AT = .3;
/** Seconds of the ease: 95 % of a change is drawn a quarter of a second after it. */
const EASE = .25 / 3;
/** A new nearest one is turned to once it is this much nearer (m): between two alike, the body keeps to one. */
const KEEP = .05;
/** Bodies further apart in height than this (m) are on different floors. */
const FLOOR = .75;
const WALKING = /^(walk|run|jog)/;
/** The world lets a body through a squeeze by inches, slower than the page draws as a walk. So one that came walking is
 *  still on its way while it gets this far (m) within this long (s); one that has stopped turns back. */
const INCH = .02, INCHING = 1.5;

/** How far to turn, from 0 at the sum of the two radii or more to 1 at `FULL_AT` of it. */
export const squeezeOf = (distance: number, radii: number) => Math.max(0, Math.min(1, (1 - distance / radii) / (1 - FULL_AT)));

type Bones = {abdomen?: THREE.Object3D; torso?: THREE.Object3D; head?: THREE.Object3D; arms: [THREE.Object3D, THREE.Object3D, THREE.Object3D][]};
type Drawn = {turn: number; arms: number; by: string | null};

export class WorldShoulderTurn {
  private bones = new WeakMap<THREE.Object3D, Bones>();
  private drawn = new Map<string, Drawn>();
  /** Who is on its way: where it last got to, and how long it may still stand there. */
  private going = new Map<string, {x: number; z: number; left: number}>();
  private saved: {o: THREE.Object3D; q: THREE.Quaternion}[] = [];
  private readonly from = new THREE.Vector3(); private readonly to = new THREE.Vector3(); private readonly axis = new THREE.Vector3(); private readonly dir = new THREE.Vector3();
  private find(root: THREE.Object3D): Bones {
    let b = this.bones.get(root); if (b) return b;
    const by = new Map<string, THREE.Object3D>();
    root.traverse(o => {if ((o as THREE.Bone).isBone && !by.has(o.name)) by.set(o.name, o);});
    b = {abdomen: by.get('Abdomen'), torso: by.get('Torso'), head: by.get('Head'), arms: []};
    for (const k of ['L', 'R']) {const u = by.get('UpperArm' + k), l = by.get('LowerArm' + k), h = by.get('Wrist' + k); if (u && l && h) b.arms.push([u, l, h]);}
    this.bones.set(root, b); return b;
  }
  private yaw(o: THREE.Object3D | undefined, angle: number) {if (!o) return; this.saved.push({o, q: o.quaternion.clone()}); turn(o, UP, -angle);}
  /** Points a bone (from its joint to the next) along `dir`, by weight `k`. */
  private aim(bone: THREE.Object3D, next: THREE.Object3D, k: number) {
    const from = bone.getWorldPosition(this.from), to = next.getWorldPosition(this.to).sub(from); if (to.lengthSq() < 1e-8) return;
    to.normalize(); const axis = this.axis.crossVectors(to, this.dir), s = axis.length(); if (s < 1e-5) return;
    this.saved.push({o: bone, q: bone.quaternion.clone()}); turn(bone, axis.divideScalar(s), Math.atan2(s, to.dot(this.dir)) * k);
  }
  private onItsWay(s: ShoulderSoul, dt: number): boolean {
    const g = this.going.get(s.id), x = s.p[0], z = s.p[2];
    if (WALKING.test(s.activity) || (g && Math.hypot(x - g.x, z - g.z) >= INCH)) {this.going.set(s.id, {x, z, left: INCHING}); return true;}
    if (!g) return false;
    if ((g.left -= dt) > 0) return true;
    this.going.delete(s.id); return false;
  }
  /** Call once per frame after people are posed (and after idle life), before the draw. */
  apply(souls: readonly ShoulderSoul[], dt: number) {
    // Bodies by the square they stand in, a square as wide as the widest pair here: only the nine around a walker are read.
    let widest = 0; const walkers = new Set<ShoulderSoul>();
    for (const s of souls) {widest = Math.max(widest, radiusOf(s)); if (this.onItsWay(s, dt) && s.root && !s.offscreen && !s.owned) walkers.add(s);}
    const squares = new Map<string, ShoulderSoul[]>(), cell = 2 * widest;
    if (walkers.size) for (const s of souls) {
      const k = `${Math.floor(s.p[0] / cell)},${Math.floor(s.p[2] / cell)}`, in_ = squares.get(k);
      if (in_) in_.push(s); else squares.set(k, [s]);
    }
    const ease = 1 - Math.exp(-Math.max(0, Math.min(.1, dt)) / EASE);
    for (const s of souls) {
      const was = this.drawn.get(s.id), walks = walkers.has(s);
      if (!s.root || s.offscreen || (!walks && !was)) {this.drawn.delete(s.id); continue;}
      let near: ShoulderSoul | null = null, least = Infinity, depth = 0;
      if (walks) {
        const x = Math.floor(s.p[0] / cell), z = Math.floor(s.p[2] / cell);
        for (let i = x - 1; i <= x + 1; i++) for (let j = z - 1; j <= z + 1; j++) for (const o of squares.get(`${i},${j}`) ?? []) {
          if (o.id === s.id || Math.abs(o.p[1] - s.p[1]) >= FLOOR) continue;
          const d = Math.hypot(o.p[0] - s.p[0], o.p[2] - s.p[2]), k = squeezeOf(d, radiusOf(s) + radiusOf(o)), far = d - (o.id === was?.by ? KEEP : 0);
          if (k > 0 && far < least) {near = o; least = far; depth = k;}
        }
      }
      // The chest goes toward the one passed: most when it is right beside, none while it is straight ahead or behind.
      const side = near ? Math.sin(Math.atan2(near.p[2] - s.p[2], near.p[0] - s.p[0]) - s.yaw) : 0;
      const now: Drawn = {turn: (was?.turn ?? 0) + (SHOULDER_TURN * depth * side - (was?.turn ?? 0)) * ease,
        arms: (was?.arms ?? 0) + ((s.holding || s.owned ? 0 : depth) - (was?.arms ?? 0)) * ease, by: near?.id ?? null};
      if (!near && Math.abs(now.turn) < 1e-3 && now.arms < 1e-3) {this.drawn.delete(s.id); continue;}
      this.drawn.set(s.id, now);
      const b = this.find(s.root); if (!b.torso) continue;
      if (b.abdomen) {this.yaw(b.abdomen, now.turn * .4); this.yaw(b.torso, now.turn * .6);} else this.yaw(b.torso, now.turn);
      this.yaw(b.head, -now.turn * .8);  // it looks where it walks
      // the arms hang close: the upper arm straight down, the lower a little forward over the body
      const faces = s.yaw + now.turn;
      for (const [upper, lower, wrist] of b.arms) {
        this.dir.set(0, -1, 0); this.aim(upper, lower, .8 * now.arms);
        this.dir.set(.35 * Math.cos(faces), -1, .35 * Math.sin(faces)).normalize(); this.aim(lower, wrist, .8 * now.arms);
      }
    }
  }
  look(souls: readonly ShoulderSoul[], dt: number) {
    const w = globalThis as unknown as {__look?: unknown[]}; const l = (w.__look ??= []);
    for (const s of souls) for (const o of souls) if (o.id !== s.id && l.length < 3000) {
      const d = Math.hypot(o.p[0] - s.p[0], o.p[2] - s.p[2]); if (d > .6) continue;
      const b = s.root ? this.find(s.root) : null, a = b?.arms, e = (i: number) => a?.[i]?.[0].getWorldPosition(new THREE.Vector3()), u = e(0), v = e(1);
      l.push([Math.round(performance.now()), s.id.slice(-4), +d.toFixed(2), +s.yaw.toFixed(2), s.activity, s.size ?? '-', s.owned ? 'OWNED' : '', s.offscreen ? 'OFF' : '', s.root ? !!b?.torso : 'NOROOT', +dt.toFixed(3), JSON.stringify(this.drawn.get(s.id) ?? null), u && v ? Math.round(Math.atan2(u.z - v.z, u.x - v.x) * 57.3) : null, JSON.stringify((s as unknown as {dbg?: unknown}).dbg ?? null)]);
    }
  }
  /** Undo this frame's turns (call right after the draw, before idle life's restore). */
  restore() {for (let i = this.saved.length - 1; i >= 0; i--) {const {o, q} = this.saved[i]; o.quaternion.copy(q);} this.saved.length = 0;}
  forget(ids: ReadonlySet<string>) {for (const m of [this.drawn, this.going]) for (const id of m.keys()) if (!ids.has(id)) m.delete(id);}
}
