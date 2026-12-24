import type * as THREE from 'three';

type Program = { getUniforms(): unknown; isReady?(): boolean };
const NOT_YET = new Error('look: this program is not ready');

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
  private open: THREE.Object3D | null = null; private inside = false; private turn = 0;
  private undo: (() => void) | null = null;
  private readonly asked = new WeakMap<Program, number>();
  /** What has been drawn since `start`: once somebody has seen it, it is never left out again, whatever program it needs next. */
  private shown = new WeakSet<THREE.Object3D>();
  /** Behind the cover (null) every draw may be left out, for nobody sees it. Afterwards only a thing that was never drawn, and wears one of these. */
  only: Set<THREE.Material> | null = null;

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
      if (!this.open || scene !== this.open || this.only && (!this.only.has(material) || this.shown.has(object))) { draw.call(renderer, camera, scene, geometry, material, object, group); return; }
      this.inside = true;
      try { draw.call(renderer, camera, scene, geometry, material, object, group); this.shown.add(object); } catch (e) { if (e !== NOT_YET) throw e; this.missed++; } finally { this.inside = false; }
    };
    renderer.renderBufferDirect = patient;
    this.undo = () => { if (renderer.renderBufferDirect === patient) renderer.renderBufferDirect = draw; if (Object.hasOwn(programs, 'push')) delete (programs as { push?: unknown }).push; for (const back of [...mine.values()]) back(); };
    return true;
  }
  /** Asked once a turn: the answer goes through to the driver. */
  private ready(p: Program): boolean {
    if (this.asked.get(p) === this.turn) return false;
    if (p.isReady!()) return true;
    this.asked.set(p, this.turn); return false;
  }
  get on() { return !!this.undo; }
  /** Until `end`, the draws of this scene wait for nothing. */
  begin(scene: THREE.Object3D) { if (this.undo) this.open = scene; }
  end() { this.open = null; }
  /** How many draws were left out since it was last asked; the next turn asks for their programs again. */
  count(): number { const n = this.missed; this.missed = 0; this.turn++; return n; }
  stop() { this.open = null; this.only = null; this.missed = 0; this.shown = new WeakSet(); this.undo?.(); this.undo = null; }
}
