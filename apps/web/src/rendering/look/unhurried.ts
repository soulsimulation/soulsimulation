import type * as THREE from 'three';

type Program = { getUniforms(): unknown; isReady?(): boolean };
const NOT_YET = new Error('look: this program is not ready');
/** What the first draws with new programs may take of one frame: behind the cover, and when somebody is looking; ms. */
const MOST_MS = 100, LEAST_MS = 8, KEPT_MS = 5000;

/** Draws that wait for no program. three asks for a program in the draw that needs it, and then holds the page until it is
 *  linked: one after another, seconds of it on a first visit. In a turn (`begin` to `end`) a draw whose program is not ready is left
 *  out instead: the driver links all of them beside the page, and `missed` says how many draws were left out. It is the draw itself
 *  that asks, so it asks for the very program it will use: for this target, these lights and this shadow.
 *
 *  three's `renderBufferDirect` calls `getUniforms` on the program before it touches any state of the canvas, and that call is the
 *  one that holds the page: a program that is not ready throws there, and the draw is over. Everything outside a turn is three's own. */
export class Unhurried {
  /** Draws left out since the last `count()`. */
  private missed = 0;
  private open: THREE.Object3D | null = null; private inside = false; private turn = 0; private kept = false; private lacks = false; private spent = 0;
  private undo: (() => void) | null = null;
  private readonly asked = new WeakMap<Program, number>();
  /** What has been drawn since `start`: once somebody has seen it, it is never left out again, whatever program it needs next. */
  private shown = new WeakSet<THREE.Object3D>();
  /** Behind the cover (null) every draw may be left out, for nobody sees it. Afterwards only a thing that was never drawn, and wears one of these. */
  private only: Set<THREE.Material> | null = null; private seenFrom = 0; private told = false;
  /** The cover goes: from now on only things in these materials may be left out. */
  watched(only: Set<THREE.Material>) { this.only = only; this.seenFrom = performance.now(); }

  /** False: this renderer cannot tell whether a program is ready, and everything stays three's own. */
  start(renderer: THREE.WebGLRenderer): boolean {
    if (this.undo) return true;
    const programs = renderer.info?.programs as unknown as Program[] | null | undefined, draw = renderer.renderBufferDirect;
    if (!Array.isArray(programs) || typeof draw !== 'function' || !renderer.extensions?.has('KHR_parallel_shader_compile')) return false;
    const mine = new Map<Program, () => void>(), push = programs.push;
    const watch = (p: Program) => {
      const own = p.getUniforms; if (mine.has(p) || typeof p.isReady !== 'function' || typeof own !== 'function') return;
      const back = () => { p.getUniforms = own; mine.delete(p); };
      p.getUniforms = () => { if (this.inside && !this.ready(p)) throw NOT_YET; back(); return own.call(p); };
      mine.set(p, back);
    };
    programs.forEach(watch); programs.push = (...more) => { more.forEach(watch); return push.apply(programs, more); };
    const patient: typeof draw = (camera, scene, geometry, material, object, group) => {
      // another scene, or none: something drawn once and kept, as the map of a shadow
      if (!this.open || scene !== this.open || this.only && (!this.only.has(material) || this.shown.has(object))) { draw.call(renderer, camera, scene, geometry, material, object, group); if (this.open && scene === this.open) this.shown.add(object); return; }
      this.inside = true; const first = this.firsts, from = performance.now();
      try { draw.call(renderer, camera, scene, geometry, material, object, group); if (!this.kept) this.shown.add(object); if (this.firsts !== first) this.spent += performance.now() - from; } catch (e) { if (e !== NOT_YET) throw e; this.missed++; } finally { this.inside = false; }
    };
    renderer.renderBufferDirect = patient;
    this.undo = () => { if (renderer.renderBufferDirect === patient) renderer.renderBufferDirect = draw; if (Object.hasOwn(programs, 'push')) delete (programs as { push?: unknown }).push; for (const back of [...mine.values()]) back(); };
    return true;
  }
  /** Asked once a turn: the answer goes through to the driver. The first draw with a program costs time too, for the driver finishes
   *  it then: once such draws have taken `MOST_MS` of a frame, the others wait for the next one. */
  private firsts = 0;
  private ready(p: Program): boolean {
    if (this.asked.get(p) === this.turn) return false;
    if (this.spent < (this.seenFrom ? LEAST_MS : MOST_MS) && p.isReady!()) { this.firsts++; return true; }
    this.asked.set(p, this.turn); return false;
  }
  get on() { return !!this.undo; }
  /** Until `end`, the draws of this scene wait for nothing. */
  begin(scene: THREE.Object3D) { if (this.undo) this.open = scene; }
  end() { this.open = null; }
  /** A draw of this scene into something that is kept: whatever has no program is left out of it. False: something was, so it counts for
   *  nothing and is made again. That ends `KEPT_MS` after the cover went: then it waits for what it lacks, once, and is whole. */
  whole(scene: THREE.Object3D, draw: () => void): boolean {
    if (!this.undo || this.seenFrom && performance.now() - this.seenFrom > KEPT_MS) {
      if (this.undo && !this.told && this.lacks) { this.told = true; console.warn(`look: a picture of the scene still had no program for all of it ${KEPT_MS / 1000} s after the page showed it, and waits for them now`); }
      draw(); this.lacks = false; return true;
    }
    const { open, only, missed } = this; this.open = scene; this.only = null; this.missed = 0; this.kept = true;
    try { draw(); return !(this.lacks = this.missed > 0); } finally { this.open = open; this.only = only; this.missed = missed; this.kept = false; }
  }
  /** How many draws were left out since it was last asked; the next turn asks for their programs again. */
  count(): number { const n = this.missed; this.missed = 0; this.turn++; this.spent = 0; return n; }
  stop() { this.open = this.only = null; this.missed = this.seenFrom = 0; this.lacks = false; this.shown = new WeakSet(); this.undo?.(); this.undo = null; }
}
