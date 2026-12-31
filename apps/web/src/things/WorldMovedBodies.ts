// #10179: draws the things the world itself moves (v2-engine/moved-bodies.ts). One whose kind names a look is drawn by that
// look's own code (creatures/looks.ts), loaded the first time a world has such a body; until it is there, for a look this
// page does not know, and for one that fails, a plain shape of the kind's size stands in, so where it is can always be
// seen. Presentation only: where a body is comes from the world, and nothing here moves one.
import * as THREE from 'three';
import type { Ground, Look } from '../creatures/looks.ts';
import type { MovedBody } from '../v2-engine/moved-bodies.ts';
import type { WorldEntityLayer } from '../world/WorldEntityLayer.ts';
import { loadAlone } from '../start/quietly.ts';

type Creature = ReturnType<Look['make']>;
/** What the page gives such a body beside its place: a file of its own, fetched with the first one. */
export type Page = Pick<typeof import('./moved-looks.ts'), 'loadLook' | 'laidGround' | 'mirrorAt'>;
/** What is read of the page's scenery (WorldEntityLayer.ts): `shadowRevision` counts what changed in it. */
export type Scenery = Pick<WorldEntityLayer, 'groundAt' | 'readGround' | 'shadowRevision'>;

/** Farther from the eye than this, m, a body is a speck and is not drawn. */
const FAR = 150;
/** The picture's time went on by more than this between two frames, ms (or back): the feet are set down anew. */
const JUMP = 1_000;
/** What is laid on the ground is read again at most this often while the scenery changes, ms of the viewer's time. */
const LAID_AGAIN = 2_000;
/** A look that did not load is asked for again after so long, ms of the viewer's time. */
const LOOK_AGAIN = 30_000;
/** How far the ground may be from where it was last read, m, for a body to be in the picture. */
const UNEVEN = 1;
/** One without a walk that was put this much over the ground, m, is on something: a table, a roof. The world's own measure. */
const UP = 0.25;

type Drawn = { root: THREE.Group; look: string | null; size: string; stand: THREE.Object3D | null; creature: Creature | null; seen: boolean; ask: number; floor: boolean; placed: boolean; ground: Ground; /** How far over the world's height it is drawn, m, and when and at what height that was read. */ off: number; offAt: number; offY: number };

export class WorldMovedBodies {
  readonly group = new THREE.Group();
  private readonly drawn = new Map<string, Drawn>();
  private readonly looks = new Map<string, Promise<Look | null>>();
  private readonly body = new THREE.SphereGeometry(0.5, 20, 14);
  private readonly material = new Map<number, THREE.MeshStandardMaterial>();
  private readonly ball = new THREE.Sphere();
  private readonly eye = new THREE.Vector3();
  private readonly view = new THREE.Frustum();
  private readonly projected = new THREE.Matrix4();
  private readonly load: () => Promise<Page>;
  private page: Promise<Page> | null = null;
  private given: Page | null = null;
  private laid: Ground | null = null;
  private laidFor = NaN;
  private laidAt = -Infinity;
  private scenery: Scenery | null = null;
  private last = NaN;
  private now = 0;
  private gone = false;

  constructor(load: () => Promise<Page> = () => loadAlone(() => import('./moved-looks.ts'))) { this.group.name = 'moved-bodies'; this.load = load; }

  /** Draws `bodies` as they are at world time `t`, ms. `now`: the viewer's time, ms. */
  update(bodies: readonly MovedBody[], t: number, see: { camera: THREE.Camera; scenery: Scenery | null }, now = performance.now()): void {
    if (!bodies.length && !this.drawn.size) return;
    this.scenery = see.scenery;
    this.readLaid(now);
    this.eye.setFromMatrixPosition(see.camera.matrixWorld);
    this.view.setFromProjectionMatrix(this.projected.multiplyMatrices(see.camera.projectionMatrix, see.camera.matrixWorldInverse));
    const step = t - this.last, jumped = !(step >= 0 && step < JUMP), here = new Set<string>();
    this.last = t; this.now = now;
    for (const b of bodies) {
      here.add(b.id);
      const s = b.at(t), size = b.size_mm.join(), x = s.x / 1000, z = s.z / 1000;
      let d = this.drawn.get(b.id);
      if (d && (d.look !== b.look || d.size !== size)) { this.drop(b.id, d); d = undefined; }
      if (!d) this.drawn.set(b.id, d = this.begin(b, size));
      if (d.floor !== !!b.floor) { d.floor = !!b.floor; d.seen = false; d.offAt = -Infinity; }
      if (d.placed !== !!b.placed) { d.placed = !!b.placed; d.seen = false; d.offAt = -Infinity; }
      if (now >= d.ask) this.dress(d, b);
      const tall = Math.max(...b.size_mm) / 1000;
      // In the picture or not by where it is drawn: the world's height may be metres off that (a sand patch lying high over
      // the flat, a thing put into a hill). By how much is read now and then, not in every frame for all of them.
      const near = this.ball.center.set(x, s.y / 1000, z).distanceTo(this.eye) < FAR;
      if (near && (jumped || now - d.offAt >= LAID_AGAIN || Math.abs(s.y / 1000 - d.offY) > UP)) { d.offAt = now; d.offY = s.y / 1000; d.off = d.ground(x, z, d.offY) - d.offY; }
      this.ball.center.y += d.off + tall / 2; this.ball.radius = tall + UNEVEN;
      const visible = near && this.view.intersectsSphere(this.ball);
      d.root.visible = visible;
      if (!visible) { d.seen = false; continue; }
      if (d.creature) {
        const state = jumped || !d.seen ? { ...s, fresh: true } : s;
        try { d.creature.step(state, jumped ? 0 : step / 1000, b.at); } catch (e) { this.fail(d, b, e); }
      }
      if (d.stand) { d.stand.position.set(x, d.ground(x, z, s.y / 1000), z); d.stand.rotation.y = s.heading / 1000 * THREE.MathUtils.DEG2RAD; }
      d.seen = true;
    }
    for (const [id, d] of this.drawn) if (!here.has(id)) this.drop(id, d);
  }

  /** The height of the ground the page draws at x, z, m, with what is laid on it; `y` where it knows none. */
  private readonly ground: Ground = (x, z, y) => this.laid?.(x, z, y) ?? this.scenery?.groundAt(x, z) ?? y;

  private readLaid(now: number): void {
    const { given, scenery } = this;
    if (!scenery) { this.laid = null; this.laidFor = NaN; return; }
    if (!given || this.laidFor === scenery.shadowRevision || now - this.laidAt < LAID_AGAIN) return;
    this.laidFor = scenery.shadowRevision; this.laidAt = now;
    this.laid = scenery.readGround(given.laidGround);
  }

  private begin(b: MovedBody, size: string): Drawn {
    // On a floor of its own the world's height, as for a Soul's feet: the page knows only the terrain, under it or over it.
    // Asked at each call, by the body and by its feet, so both follow when it is put on another.
    const ground: Ground = (x, z, y) => { if (d.floor) return y; const on = this.ground(x, z, y); return d.placed && y - on > UP ? y : on; };
    const root = new THREE.Group(), d: Drawn = { root, look: b.look, size, stand: this.standIn(b), creature: null, seen: false, ask: b.look ? 0 : Infinity, floor: !!b.floor, placed: !!b.placed, ground, off: 0, offAt: -Infinity, offY: 0 };
    root.name = `moved:${b.kind}`; root.add(d.stand!); this.group.add(root);
    return d;
  }

  /** Puts its look in place of the plain shape once that is here. One that did not load is asked for again later. */
  private dress(d: Drawn, b: MovedBody): void {
    d.ask = Infinity;
    void this.lookOf(b.look!).catch(() => { d.ask = this.now + LOOK_AGAIN; return null; }).then(async (look) => {
      if (!look || this.drawn.get(b.id) !== d) return;
      const creature = look.make(b.seed, { ground: d.ground, mirror: this.given?.mirrorAt });
      await creature.ready;
      if (this.drawn.get(b.id) !== d) { creature.dispose(); return; }
      d.creature = creature; d.seen = false; d.root.add(creature.object);
      if (d.stand) { d.root.remove(d.stand); d.stand = null; }
    }).catch((e) => this.fail(d, b, e));
  }

  private lookOf(name: string): Promise<Look | null> {
    let look = this.looks.get(name);
    if (!look) {
      const page = this.page ??= this.load().then((page) => (this.given = page), (e) => { this.page = null; throw e; });
      this.looks.set(name, look = page.then((page) => page.loadLook(name)).catch((e) => {
        this.looks.delete(name);
        if (!this.gone) console.warn(`the look ${name} did not load, and is asked for again:`, e);
        throw e;
      }));
    }
    return look;
  }

  /** A look that fails never takes the page with it: the body is drawn plain from then on. */
  private fail(d: Drawn, b: MovedBody, e: unknown): void {
    if (this.gone) return;
    console.warn(`a body the world moves is drawn plain: its look ${b.look} failed`, e);
    if (d.creature) { d.root.remove(d.creature.object); try { d.creature.dispose(); } catch { /* it failed already */ } d.creature = null; }
    if (!d.stand) d.root.add(d.stand = this.standIn(b));
  }

  /** The plain shape: a body of the kind's size and a head at its front, so the way it faces can be seen. */
  private standIn(b: MovedBody): THREE.Object3D {
    const [w, h, l] = b.size_mm.map((v) => v / 1000), g = new THREE.Group(), hue = b.seed % 12;
    let m = this.material.get(hue);
    if (!m) this.material.set(hue, m = new THREE.MeshStandardMaterial({ color: new THREE.Color().setHSL(hue / 12, 0.35, 0.5), roughness: 0.8 }));
    const part = (sx: number, sy: number, sz: number, y: number, z: number) => {
      const o = new THREE.Mesh(this.body, m);
      o.scale.set(sx, sy, sz); o.position.set(0, y, z); o.castShadow = true; g.add(o);
    };
    part(w, h * 0.8, l * 0.75, h * 0.4, -l * 0.125);
    part(w * 0.5, h * 0.6, l * 0.35, h * 0.7, l * 0.325);
    return g;
  }

  private drop(id: string, d: Drawn): void {
    this.drawn.delete(id); this.group.remove(d.root);
    try { d.creature?.dispose(); } catch { /* gone either way */ }
  }

  dispose(): void {
    this.gone = true;
    for (const [id, d] of [...this.drawn]) this.drop(id, d);
    this.body.dispose();
    for (const m of this.material.values()) m.dispose();
    this.material.clear();
  }
}
