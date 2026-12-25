// #10212: the page's first picture, behind its cover. three asks for a program in the draw that needs it and holds the page until
// the driver has it, one after another: on a first visit, when the browser has none of them, seconds in one piece.
import * as THREE from 'three';

type Program = { getUniforms(): unknown; isReady?(): boolean };
const NOT_YET = new Error('look: this program is not ready');
/** The driver ends its work on a program in the first draw with it. So a frame begins with a few: twice as many as the last when that
 *  one was over within `EASY_MS`, half as many when it took over `HARD_MS`; and with none while the graphics process is still at the last. */
const FIRST = 4, EASY_MS = 60, HARD_MS = 300;
/** After this long the page waits for what is missing, as it does without all this. */
const LONGEST_MS = 15_000;

/** While the cover is up, a draw whose program is not ready is left out, and nothing waits: the draws of one frame ask for all the
 *  programs of the picture at once, each for the very one it will use, and the driver makes them beside the page. `waiting` ends with
 *  the first frame that left nothing out; only then may the cover go. From then on every draw is three's own again.
 *
 *  three calls `getUniforms` on a program before it touches any state of the canvas for a draw, and that call is the one that holds
 *  the page: a program that is not ready throws there, and the draw is over. */
export class FirstPicture {
  /** The first picture is not whole yet. */
  waiting = false;
  /** What may be left out now: draws of this scene; of any, for the screen passes after it, which are drawn anew in every frame. What is
   *  drawn once and kept is neither, nor is a shadow map, which three draws without a scene: those wait, as ever. */
  private open: THREE.Object3D | 'any' | null = null;
  private inside = false; private missed = 0; private begun = 0; private most = FIRST; private from = 0; private last = 0;
  private late: boolean | null = null;
  private undo: (() => void) | null = null;
  private behind = () => false; private mark = () => {};

  /** False: this renderer cannot tell whether a program is ready, and everything stays three's own. */
  start(renderer: THREE.WebGLRenderer): boolean {
    if (this.undo) return true;
    const programs = renderer.info?.programs as unknown as Program[] | null | undefined, draw = renderer.renderBufferDirect;
    if (!Array.isArray(programs) || typeof draw !== 'function' || !renderer.extensions?.has('KHR_parallel_shader_compile')) return false;
    const watched = new Map<Program, () => void>(), push = programs.push;
    const watch = (p: Program) => {
      const own = p.getUniforms; if (watched.has(p) || typeof own !== 'function' || typeof p.isReady !== 'function') return;
      const back = () => { p.getUniforms = own; watched.delete(p); };
      p.getUniforms = () => { if (this.inside && !this.ready(p)) throw NOT_YET; back(); return own.call(p); };
      watched.set(p, back);
    };
    programs.forEach(watch); programs.push = (...more) => { more.forEach(watch); return push.apply(programs, more); };
    const patient: typeof draw = (camera, scene, geometry, material, object, group) => {
      const own = () => draw.call(renderer, camera, scene, geometry, material, object, group);
      // a picture three itself makes in the middle of a draw (a material's surroundings, in three's own form) is kept: it waits
      if (this.inside) { this.inside = false; try { own(); } finally { this.inside = true; } return; }
      if (!scene || this.open !== 'any' && this.open !== scene) { own(); return; }
      this.inside = true;
      try { own(); } catch (e) { if (e !== NOT_YET) throw e; this.missed++; } finally { this.inside = false; }
    };
    renderer.renderBufferDirect = patient;
    const gl = renderer.getContext() as WebGL2RenderingContext; let fence: WebGLSync | null = null;
    this.behind = () => !!fence && gl.getSyncParameter(fence, gl.SYNC_STATUS) === gl.UNSIGNALED;
    this.mark = () => { if (fence) gl.deleteSync(fence); fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); gl.flush(); };
    this.undo = () => {
      if (fence) gl.deleteSync(fence); fence = null; if (renderer.renderBufferDirect === patient) renderer.renderBufferDirect = draw;
      if (Object.hasOwn(programs, 'push')) delete (programs as { push?: unknown }).push; for (const back of [...watched.values()]) back();
    };
    this.from = 0; this.most = FIRST; this.missed = this.begun = 0; this.late = null;
    return this.waiting = true;
  }
  private ready(p: Program): boolean {
    if (this.begun >= this.most || !p.isReady!() || (this.late ??= this.behind())) return false;
    this.begun++; return true;
  }
  /** The draws from here on belong to the picture of this scene, to the passes over it, or to neither. */
  drawing(what: THREE.Object3D | 'any' | null) { this.open = this.waiting ? what : null; }
  /** After a frame: was it whole? */
  over(): boolean {
    this.open = null; if (!this.waiting) return true;
    const now = performance.now(), { missed, begun } = this; this.from ||= now;
    if (begun && this.last) { const took = now - this.last; if (took > HARD_MS) this.most = Math.max(1, this.most >> 1); else if (took < EASY_MS && begun >= this.most) this.most *= 2; }
    this.last = now; this.missed = this.begun = 0; this.late = null;
    if (begun) this.mark();
    if (missed && now - this.from <= LONGEST_MS) return false;
    if (missed) console.warn(`look: ${missed} draws of the first picture had no program after ${LONGEST_MS / 1000} s, the page waits for them now`);
    this.stop(); return true;
  }
  stop() { this.waiting = false; this.open = null; this.last = 0; this.undo?.(); this.undo = null; }
}

const flat = new THREE.Scene(), eye = new THREE.Camera(), sheet = new THREE.Mesh(new THREE.BufferGeometry()); sheet.frustumCulled = false; flat.add(sheet);
/** Is the program there that this full-screen material needs to draw into `to`? If nobody has asked for it yet, that is done now, and the
 *  driver makes it beside the page. */
export function programThere(renderer: THREE.WebGLRenderer, material: THREE.Material, to: THREE.RenderTarget): boolean {
  const of = (renderer as unknown as { properties?: { get(m: object): { currentProgram?: Program } } }).properties; if (!of || !renderer.compile) return true;
  if (!of.get(material).currentProgram) {
    const was = renderer.getRenderTarget(), face = renderer.getActiveCubeFace(), level = renderer.getActiveMipmapLevel();
    sheet.material = material; renderer.setRenderTarget(to as THREE.WebGLRenderTarget); try { renderer.compile(flat, eye); } finally { renderer.setRenderTarget(was, face, level); }
  }
  return of.get(material).currentProgram?.isReady?.() !== false;
}
/** All of them; every one is asked for, whichever is missing. */
export const programsThere = (renderer: THREE.WebGLRenderer, all: readonly (readonly [THREE.Material, THREE.RenderTarget])[]) => all.map(([m, to]) => programThere(renderer, m, to)).every(Boolean);
