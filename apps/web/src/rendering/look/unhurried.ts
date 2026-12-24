import type * as THREE from 'three';

type Program = { getUniforms(): unknown; isReady?(): boolean };
const NOT_YET = new Error('look: this program is not ready');
/** The driver finishes a program in its first draw, and whoever asks it anything afterwards waits for that. So a frame begins only a few:
 *  twice as many as the last one when that was over within `EASY_MS`, half as many when it took over `HARD_MS`; and none while the
 *  graphics process is still busy with what it was given last, for then that would be waited for too; after `BEHIND_MS` of that they are
 *  begun all the same from then on, and it is said once. */
const BEGIN = 4, ASKS = 2, COVERED = Infinity, EASY_MS = 60, HARD_MS = 400, KEPT_MS = 5000, BEHIND_MS = 5000;

export type When = 'after' | 'soon' | 'first';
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
  private open: THREE.Object3D | null = null; private inside = false; private turn = 0; private kept = false;
  /** Since when a kept picture has lacked something, turn after turn (0: none does), and whether one did in this turn. */
  private lackedSince = 0; private lacked = false;
  private undo: (() => void) | null = null;
  private readonly asked = new WeakMap<Program, number>();
  /** What has been drawn since `start`: once somebody has seen it, it is never left out again, whatever program it needs next. */
  private shown = new WeakSet<THREE.Object3D>(); private worn = new WeakSet<THREE.Material>();
  /** Behind the cover (null) every draw may be left out, for nobody sees it. Afterwards only a thing that was never drawn, and wears one of these or is one of `things`. */
  private only: Set<THREE.Material> | null = null; private things = new WeakSet<THREE.Object3D>(); private seenFrom = 0; private told = false; private slow = false;
  /** The cover goes: from now on only things in these materials may be left out, and these things whatever they wear. The graphics process
   *  has all of the first picture to do now, which is more than of any other: nothing is begun before that is over. */
  watched(only: Set<THREE.Material>, things = new WeakSet<THREE.Object3D>()) { this.only = only; this.things = things; this.seenFrom = this.moved = performance.now(); this.most = 1; this.mark(true); }
  private saw(object: THREE.Object3D, material: THREE.Material) { this.shown.add(object); this.worn.add(material); }
  /** Has a picture shown something in this material? */
  wore(material: THREE.Material) { return this.worn.has(material); }
  /** Has a picture shown this thing? */
  showed(object: THREE.Object3D) { return this.shown.has(object); }
  /** The graphics process still has work: what is asked now, it does later. */
  get busy() { return this.behind(); }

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
    programs.forEach(watch); programs.push = (...more) => { this.asks += more.length; more.forEach(watch); return push.apply(programs, more); };
    const patient: typeof draw = (camera, scene, geometry, material, object, group) => {
      // a picture three makes in the middle of a draw (a material's surroundings, turned into three's own form): left out, it would leave that render open for good, or be kept unfinished
      if (this.inside) { this.inside = false; try { draw.call(renderer, camera, scene, geometry, material, object, group); } finally { this.inside = true; } return; }
      const ours = !!scene && (this.kept || scene === this.open); // another scene, or none: something drawn once and kept, as the map of a shadow
      // none of it is there: nothing is missing in the picture, and nothing is asked for
      if (ours && (object as THREE.InstancedMesh).isInstancedMesh && !(object as THREE.InstancedMesh).count) return;
      if (!ours || this.only && (this.shown.has(object) || !this.only.has(material) && !this.things.has(object))) { draw.call(renderer, camera, scene, geometry, material, object, group); if (ours) this.saw(object, material); return; }
      // a few new programs a turn, for whatever else the page asks of the graphics process waits behind them
      if (this.asks >= (this.seenFrom ? ASKS : COVERED)) { this.missed++; return; }
      this.inside = true;
      try { draw.call(renderer, camera, scene, geometry, material, object, group); if (!this.kept) this.saw(object, material); } catch (e) { if (e !== NOT_YET) throw e; this.missed++; } finally { this.inside = false; }
    };
    renderer.renderBufferDirect = patient;
    const gl = renderer.getContext() as WebGL2RenderingContext; let last: WebGLSync | null = null;
    let since = 0; const busy = () => !!last && gl.getSyncParameter(last, gl.SYNC_STATUS) === gl.UNSIGNALED;
    this.behind = () => {
      if (this.slow || !busy()) return false; if (performance.now() - since < BEHIND_MS) return true;
      this.slow = true; console.warn(`look: the graphics process was behind for ${BEHIND_MS / 1000} s, the page draws all the same`); return false;
    };
    // seen, a frame that began something is waited for itself, not the one before it
    this.mark = (anew) => { const was = busy(); if (this.slow || was && !anew) return; if (last) gl.deleteSync(last); last = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); if (!was) since = performance.now(); gl.flush(); };
    this.undo = () => { if (last) gl.deleteSync(last); last = null; if (renderer.renderBufferDirect === patient) renderer.renderBufferDirect = draw; if (Object.hasOwn(programs, 'push')) delete (programs as { push?: unknown }).push; for (const back of [...mine.values()]) back(); };
    return true;
  }
  /** Asked once a turn: the answer goes through to the driver. */
  private begun = 0; private most = BEGIN; private counted = 0; private late: boolean | null = null; private asks = 0; private moved = 0;
  private behind = () => false; private mark = (_anew: boolean) => {};
  private ready(p: Program): boolean {
    if (this.asked.get(p) === this.turn) return false;
    if (this.begun < this.most && p.isReady!() && !(this.late ??= this.behind())) { this.begun++; this.moved = performance.now(); return true; }
    this.asked.set(p, this.turn); return false;
  }
  get on() { return !!this.undo; }
  /** Until `end`, the draws of this scene wait for nothing. */
  begin(scene: THREE.Object3D) { if (this.undo) this.open = scene; }
  end() { this.open = null; }
  /** Draws of any scene into something that is kept: whatever has no program is left out. False: something was, so they count for nothing
   *  and are made again. That ends once the cover is gone and for `KEPT_MS` no program has come: then they wait for what they lack and are
   *  whole. Behind the cover they aren't made at all ('after': such a picture shows other things than the page's, which would have to wait
   *  for their programs), or they are ('soon'), or the cover stays for them ('first'). */
  whole(draw: () => void, when: When = 'after'): boolean {
    if (!this.undo || this.seenFrom && this.lackedSince && performance.now() - Math.max(this.lackedSince, this.moved) > KEPT_MS) {
      if (this.undo && !this.told) { this.told = true; console.warn(`look: a picture of the scene still had no program for all of it, and for ${KEPT_MS / 1000} s none has come: the page waits for them now`); }
      draw(); return true;
    }
    if (!this.seenFrom && when === 'after') return false;
    const { open, only, missed, kept } = this; let left = 0; this.only = null; this.missed = 0; this.kept = true;
    try { draw(); left = this.missed; if (left) { this.lackedSince ||= performance.now(); this.lacked = true; } return !left; } finally { this.open = open; this.only = only; this.missed = missed + (when === 'first' && !this.seenFrom ? left : 0); this.kept = kept; }
  }
  /** How many draws were left out since it was last asked; the next turn asks for their programs again. */
  count(): number {
    const n = this.missed, now = performance.now(), took = now - this.counted; this.counted = now;
    if (this.begun) { if (took > HARD_MS) this.most = Math.max(1, this.most >> 1); else if (took < EASY_MS && this.begun >= this.most) this.most *= 2; }
    if (!this.lacked) this.lackedSince = 0; this.lacked = false;
    this.mark(!!this.seenFrom && this.begun > 0); this.missed = this.begun = 0; this.late = null; this.asks = 0; this.turn++; return n;
  }
  stop() { this.late = null; this.open = this.only = null; this.missed = this.seenFrom = this.begun = this.lackedSince = 0; this.most = BEGIN; this.lacked = false; this.shown = new WeakSet(); this.worn = new WeakSet(); this.things = new WeakSet(); this.undo?.(); this.undo = null; }
}
