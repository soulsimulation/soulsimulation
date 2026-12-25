// #10212: the page's first picture, behind its cover. three asks for a program in the draw that needs it and holds the page until
// the driver has it, one after another: on a first visit, when the browser has none of them, seconds in one piece.
import * as THREE from 'three';

type Program = { getUniforms(): unknown; isReady?(): boolean; /** What three made it for: 'ShaderMaterial', 'MeshStandardMaterial' … */ type?: string };
const NOT_YET = new Error('look: this program is not ready');
/** The driver ends its work on a program in the first draw with it, a tenth of a second each, once for every kind of target. So a frame
 *  begins with a few: twice as many as the last time when the graphics process was through with those before the page came round again,
 *  otherwise as many as it does in `SHARE_MS`, `SEEN_MS` once the cover is gone, but behind the cover never more than twice as many as that
 *  time (`FIRST` at least): the next ones can be of quite another size. And with none while it is still at the last, `BEHIND_MS` at most. How long the
 *  page itself took between two frames says nothing about the driver: a page that is busy with the world does not begin with fewer. */
const FIRST = 4, SHARE_MS = 1000, SEEN_MS = 100, BEHIND_MS = 3000;
/** A program written by hand counts so much of one of three's, and behind the cover one for a shadow too: a few thousand characters against a hundred
 *  thousand. Counted alike, Eden's first six, all short, said that a hundred would fit, and one frame began 27 long ones, three seconds of work.
 *  Once the cover is gone the graphics process can be a third of a second behind with the page's own frames alone, and then a frame begins
 *  with one: the light from the ground has eighteen such passes and would come seconds later. */
const SHORT = 0.25;
/** After this long nothing is left out any more: the page waits for what is missing, as it does without all this, and the cover goes with that
 *  picture, never with the one before it. So too when the page comes back after a while in the background. */
const LONGEST_MS = 15_000;
/** The page draws the shadow of still things again this long after the last time (BAKE_REVISION_MS in ../SunShadowCache.ts), and the look's
 *  own keeper of them (still-sun.ts) is waited for so long. */
const SHADE_MS = 200, SETTLES_MS = 600;
/** The cover stays at most this long after the first whole picture, for what is not in it (beside-picture.ts). */
export const MORE_MS = 2500;

/** Draws into something that is kept. False: something was left out of it, so it counts for nothing and is to be made again. `needed`: the
 *  picture is wrong without it. Behind the cover, the cover stays for it; without one it is made at once and waited for, as three does.
 *  `small`: so little that it is tried also while the driver is still at something new of others: with a program drawn with before it goes through. */
export type Whole = (draw: () => void, needed?: boolean, small?: boolean) => boolean;
/** The page waits for every program, as three does. */
export const plainly: Whole = (draw) => { draw(); return true; };

/** While the look is on, no draw of these waits for its program, and all are asked for at once, each by the very draw that will use it; the
 *  driver makes them beside the page. A draw whose program is not ready is left out:
 *  - of the page's picture while the cover is up: `waiting` ends with the first frame that left nothing out, and only then may the cover go.
 *    From then on those draws are three's own again;
 *  - of its shadows, just as long: the maps are drawn again until they are whole;
 *  - of a picture that is drawn once and kept (`whole`), at any time;
 *  - of what the look itself lays on the ground after the cover (`userData.lookLater`: drifts, stones), until it has been drawn once.
 *  three calls `getUniforms` on a program before it touches any state of the canvas for a draw, and that call is the one that holds
 *  the page: a program that is not ready throws there, and the draw is over. */
export class FirstPicture {
  /** The first picture is not whole yet. */
  waiting = false;
  /** What may be left out now: draws of this scene; of any, for the screen passes after it, which are drawn anew in every frame. */
  private open: THREE.Object3D | 'any' | null = null;
  private kept = false; private rough = false; private lacks = false; private inside = false; private missed = 0; private needed = 0; private begun = 0; private most = FIRST; private last = 0; private turn = 0;
  /** When the cover began to wait, when this frame began, and since when the graphics process has been at the last programs. */
  private from = 0; private frameAt = 0; private marked = 0;
  private readonly shade = { missed: 0, drawn: 0, /** The last time one was left out (-Infinity: not looked at yet); 0: they are whole. */ since: 0, /** A pass was asked for. */ asked: false, whole: 0 };
  /** So long the graphics process was still at new programs behind this cover, ms: next to nothing on a second visit. */ worked = 0;
  private late = false; private waited = false; /** The time is up. */ private out = false;
  private left = false; /** In the last frame something that is kept, or that the look lays on the ground, was still without its program or its turn. */ unfinished = false;
  private renderer: THREE.WebGLRenderer | null = null;
  private undo: (() => void) | null = null;
  private busy = () => false; private mark = () => {};
  private readonly drawnInto = new WeakMap<Program, Set<string>>(); private readonly askedIn = new WeakMap<Program, number>();
  /** What was laid out later and has been drawn once: from then on it is never left out. */
  private readonly shown = new WeakSet<THREE.Material>();
  /** What is drawn along although it is out of the picture, while the cover is up: the picture is whole without it. */
  beside: { has(o: THREE.Object3D): boolean; drew(o: THREE.Object3D, shade: boolean): void; lacks(o: THREE.Object3D): void; /** No time left for more in this frame; then it has its turn in another. */ full(): boolean; passes(o: THREE.Object3D): void; /** It can't be drawn at all. */ fails(o: THREE.Object3D, why: unknown): void } | null = null;
  /** The cover is gone, and some of these are left: they go on, one new program in a frame that has no other. */ goesOn = false;
  /** The first picture has been whole since then, and the cover stays a little for the rest; 0: not yet. */
  private wholeAt = 0;
  private kindOf: THREE.WebGLRenderTarget | null = null; private kind = '';

  /** False: this renderer cannot tell whether a program is ready, and everything stays three's own. */
  attach(renderer: THREE.WebGLRenderer): boolean {
    if (this.undo && this.renderer === renderer) return true; this.detach();
    const programs = renderer.info?.programs as unknown as Program[] | null | undefined, draw = renderer.renderBufferDirect;
    if (!Array.isArray(programs) || typeof draw !== 'function' || !renderer.extensions?.has('KHR_parallel_shader_compile')) return false;
    const owns = new WeakMap<Program, () => unknown>(), push = programs.push;
    const watch = (p: Program) => {
      const own = p.getUniforms; if (owns.has(p) || typeof own !== 'function' || typeof p.isReady !== 'function') return;
      owns.set(p, own); p.getUniforms = () => { if (this.inside && !this.may(p)) throw NOT_YET; return own.call(p); };
    };
    programs.forEach(watch); programs.push = (...more) => { more.forEach(watch); return push.apply(programs, more); };
    const patient: typeof draw = (camera, scene, geometry, material, object, group) => {
      if ((object as THREE.InstancedMesh).isInstancedMesh && !(object as THREE.InstancedMesh).count) return; // none of it is there: nothing would be drawn, and three asks for the program all the same
      // a picture three itself makes in the middle of a draw (a material's surroundings, in three's own form) is kept: it waits
      if (this.inside) { this.inside = false; try { draw.call(renderer, camera, scene, geometry, material, object, group); } finally { this.inside = true; } return; }
      const later = !this.waiting && !this.kept && !!scene && !!object.userData.lookLater && !this.shown.has(material);
      const shade = !scene; // three draws the map of a shadow without a scene
      // its shadow is no thing beside the picture: it may fall into it, and the maps of still things are kept. So it is waited for like any other
      const beside = !this.out && !this.kept && (this.waiting || this.goesOn && !shade) && this.beside?.has(object) ? this.beside : null, along = shade ? null : beside;
      if (this.out || !along && (shade ? !this.waiting : !this.kept && !later && this.open !== 'any' && this.open !== scene)) { draw.call(renderer, camera, scene, geometry, material, object, group); if (shade) this.shade.drawn++; return; }
      if (along && (along.full() || !this.waiting && this.begun)) return along.passes(object);
      if (this.rough && !(renderer as unknown as { properties: { get(m: object): { currentProgram?: Program } } }).properties.get(material).currentProgram) return;
      this.inside = true; this.lacks = false;
      try { draw.call(renderer, camera, scene, geometry, material, object, group); if (shade) this.shade.drawn++; beside?.drew(object, shade); if (later) this.shown.add(material); } catch (e) { if (e !== NOT_YET) { if (along) return along.fails(object, e); throw e; } if (along) return along.lacks(object); if (shade) beside?.passes(object); if (this.rough && this.lacks) return; if (later) this.left = true; if (shade) this.shade.missed++; else this.missed++; } finally { this.inside = false; }
    };
    renderer.renderBufferDirect = patient; this.renderer = renderer;
    const gl = renderer.getContext() as WebGL2RenderingContext; let fence: WebGLSync | null = null;
    this.busy = () => !!fence && gl.getSyncParameter(fence, gl.SYNC_STATUS) === gl.UNSIGNALED;
    this.mark = () => { if (fence) gl.deleteSync(fence); fence = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0); gl.flush(); };
    this.undo = () => {
      if (fence) gl.deleteSync(fence); fence = null; if (renderer.renderBufferDirect === patient) renderer.renderBufferDirect = draw;
      if (Object.hasOwn(programs, 'push')) delete (programs as { push?: unknown }).push; for (const p of programs) { const own = owns.get(p); if (own) p.getUniforms = own; }
    };
    return true;
  }
  /** Behind the cover, once all is there. False: nothing is left out here, link the scene as ever. */
  start(): boolean {
    if (!this.undo) return false;
    this.from = this.wholeAt = this.worked = 0; this.most = FIRST; this.waited = this.out = this.goesOn = false; this.missed = this.needed = this.begun = 0; Object.assign(this.shade, { since: -Infinity, asked: true, whole: 0 });
    return this.waiting = true;
  }
  /** May this program be drawn with now? */
  private may(p: Program): boolean {
    const to = this.renderer!.getRenderTarget(); if (to !== this.kindOf || !this.kind) { this.kindOf = to; this.kind = kindOfTarget(to); }
    let into = this.drawnInto.get(p); if (into?.has(this.kind)) return true;
    if (this.begun >= this.most) return false;
    if (this.askedIn.get(p) === this.turn) { this.lacks = !this.late; return false; }
    if (this.late || !p.isReady!()) { this.askedIn.set(p, this.turn); this.lacks = !this.late; return false; }
    this.begun += p.type === 'ShaderMaterial' || this.waiting && p.type === 'MeshDepthMaterial' ? SHORT : 1; if (!into) this.drawnInto.set(p, into = new Set()); into.add(this.kind); return true;
  }
  /** Is the graphics process still at the programs it was given last? */
  private behind(): boolean {
    if (!this.marked) return false; const took = performance.now() - this.marked; if (this.busy() && took < BEHIND_MS) return this.waited = true;
    this.marked = 0; if (this.waited) { if (this.waiting) this.worked += took; const fits = (this.waiting ? SHARE_MS : SEEN_MS) * this.last / took; this.most = Math.max(1, Math.round(this.waiting ? Math.min(fits, Math.max(FIRST, 2 * this.last)) : fits)); } else if (this.last >= this.most) this.most *= 2; return this.waited = false;
  }
  readonly whole: Whole = (draw, needed = false, small = false) => {
    if (!this.undo || this.out || needed && !this.waiting) { draw(); return true; }
    if (this.late && !small) { this.left = true; if (needed) this.needed++; return false; } // nothing new could be begun: do not draw the rest in vain
    const { kept, missed } = this; this.kept = true; this.missed = 0;
    try { draw(); if (needed) this.needed += this.missed; if (this.missed) this.left = true; return !this.missed; } finally { this.kept = kept; this.missed = missed; }
  };
  /** The same, but what has no program yet is not asked for and not missed. */
  readonly roughly: Whole = (draw) => { this.rough = true; try { return this.whole(draw); } finally { this.rough = false; } };
  /** A frame begins, before the page looks which shadows are due. */
  frame() { this.frameAt = performance.now(); this.missed = 0; this.shade.missed = this.shade.drawn = 0; this.late = this.behind(); }
  /** After `frame`, behind the cover: the graphics process is still at the last new programs. True: this frame is not drawn, and `over` not called.
   *  Nobody would see it, and a weak card would pay for the whole scene again and again before it came to the next programs. One rest lasts
   *  `BEHIND_MS` at most, so `LONGEST_MS` holds with it too. */
  rest(): boolean {
    if (!this.waiting || !this.late || this.out) return false;
    this.needed = 0; this.left = false; return true;
  }
  /** The draws from here on belong to the picture of this scene, to the passes over it, or to neither. */
  drawing(what: THREE.Object3D | 'any' | null) { this.open = this.waiting ? what : null; }
  /** The first picture is whole, and the cover is still up for the rest. */
  get resting(): boolean { return this.waiting && this.wholeAt > 0 && !this.out; }
  /** After a frame. True: the first picture was whole, this once, and `more` has nothing left to get ready behind the cover. `again` has the shadows drawn anew in the next frame, `anew` those of still
   *  things too; `settled`: is the look's keeper of them through? */
  over(again: (anew: boolean) => void = () => {}, settled: () => boolean = () => true, more: () => boolean = () => false): boolean {
    this.open = null; this.turn++; if (this.begun) { this.last = this.begun; this.marked = performance.now(); this.mark(); } this.begun = 0; this.unfinished = this.left; this.left = false;
    const missed = this.missed + this.needed; this.missed = this.needed = 0; if (!this.waiting) return false;
    const now = performance.now(), { shade } = this; this.from ||= now; const up = this.wholeAt > 0 && now - this.wholeAt >= MORE_MS;
    if (shade.missed) shade.since = now; else if (shade.since && (shade.drawn ? this.frameAt - shade.since >= SHADE_MS : shade.asked)) { shade.since = 0; shade.whole = now; } // asked for and none drawn: nothing throws one
    if (shade.asked = !!shade.since) again(shade.missed > 0);
    // what was begun last is still to be done: the page would stand just after the cover
    if (missed || shade.since || this.marked && !this.out || !settled() && now - shade.whole < SETTLES_MS) {
      if (!this.out && (up || now - this.from > LONGEST_MS)) { this.out = true; if (!this.wholeAt && (missed || shade.since)) console.warn(`look: ${missed || 'shadow'} draws of the first picture had no program after ${LONGEST_MS / 1000} s, the page waits for them now`); }
      return false;
    }
    if (!this.out && !up) { const rest = more(); if (rest) { this.wholeAt ||= now; return false; } }
    this.waiting = this.out = false; this.wholeAt = 0; this.most = 1; return true;
  }
  stop() { this.waiting = this.out = this.goesOn = false; this.wholeAt = 0; this.open = null; }
  detach() { this.stop(); this.undo?.(); this.undo = null; this.renderer = null; this.marked = this.begun = 0; }
}
/** How a pixel and its depth are stored, and how many samples it has. */
const kindOfTarget = (t: THREE.WebGLRenderTarget | null) => t ? [t.samples, t.texture.type, t.texture.format, t.texture.internalFormat, t.texture.colorSpace, t.depthBuffer, t.depthTexture?.type].join() : 'canvas';

/** What makes three write another program for the same material: how the thing is drawn, and what its shape brings along. */
export function kindOf(o: THREE.Object3D): string {
  const { isInstancedMesh, instanceColor, morphTexture, isBatchedMesh, _colorsTexture, isSkinnedMesh, receiveShadow, geometry } = o as THREE.InstancedMesh & { isBatchedMesh?: boolean; _colorsTexture?: unknown; isSkinnedMesh?: boolean }, a = geometry?.attributes ?? {};
  return `${[isInstancedMesh, instanceColor, morphTexture, isBatchedMesh, _colorsTexture, isSkinnedMesh, receiveShadow, a.normal, a.tangent, a.uv, a.uv1].map((x) => x ? 1 : 0).join('')}${a.color?.itemSize ?? 0}`;
}
/** So many new programs are asked for together, so that whatever comes into view meanwhile need not wait behind all of them; so long a
 *  turn may take the page; and after so long what is left is linked when it is drawn. In the first `YIELD_MS` it goes behind what the look
 *  still makes for the picture: the driver takes all of it from one line, and four programs in front of every first draw there hold it up. */
const TOGETHER = 4, TURN_MS = 4, REST_MS = 20_000, YIELD_MS = 4000;
/** Asks for the programs of what the look lays on the ground later on, all together: its things are there long before they lie anywhere, and asked for one after
 *  another, each when it is laid, they kept the cover waiting for a second and a half. */
export function askLaid(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, dress: (m: THREE.Material, o: THREE.Object3D) => void) {
  const asked = new Set<string>();
  scene.traverse((o) => { const m = (o as THREE.Mesh).material as THREE.Material | undefined; if (!o.userData.lookLater || !m || asked.has(m.uuid + kindOf(o))) return; asked.add(m.uuid + kindOf(o)); dress(m, o); ask(renderer, scene, camera, o); });
}
/** It alone, without what hangs on it; one that has its program costs next to nothing. */
const ask = (renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, object: THREE.Object3D) => { try { renderer.compile(Object.create(object, { children: { value: [] } }) as THREE.Object3D, camera, scene); } catch { /* linked when it is drawn */ } };
/** What the first picture did not show, once the cover is gone: linked beside the page, what the look lays on the ground first, then the
 *  nearest, what is hidden last. `unfinished`: is the look still at something? */
export async function linkRest(renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera, dress: (m: THREE.Material, o: THREE.Object3D) => void, current: () => boolean, unfinished: () => boolean = () => false) {
  const eye = new THREE.Vector3().copy(camera.position), at = new THREE.Vector3(), all = new Map<string, { material: THREE.Material; object: THREE.Object3D; away: number }>(), programs = renderer.info.programs as unknown as Program[] | null;
  const look = (o: THREE.Object3D, seen: boolean) => {
    seen &&= o.visible; const m = (o as THREE.Mesh).material;
    if (m) { const away = seen ? at.setFromMatrixPosition(o.matrixWorld).distanceToSquared(eye) : Infinity, kind = kindOf(o); for (const material of Array.isArray(m) ? m : [m]) { const key = material.uuid + kind, had = all.get(key); if (!had || away < had.away) all.set(key, { material, object: o, away }); } }
    for (const c of o.children) look(c, seen);
  };
  look(scene, true);
  const laid = (r: { object: THREE.Object3D }) => r.object.userData.lookLater ? 1 : 0, rest = [...all.values()].sort((a, b) => laid(b) - laid(a) || (a.away === b.away ? 0 : a.away - b.away)), began = performance.now(), going = () => current() && performance.now() - began < REST_MS;
  const waits = (r: (typeof rest)[number]) => !laid(r) && unfinished() && performance.now() - began < YIELD_MS;
  for (let i = 0; going() && i < rest.length;) {
    while (waits(rest[i]) && going()) await new Promise((r) => { setTimeout(r, 16); });
    const from = performance.now(), had = programs?.length ?? 0;
    while (i < rest.length && performance.now() - from < TURN_MS && (programs?.length ?? 0) - had < TOGETHER && !waits(rest[i])) { const { material, object } = rest[i++]; dress(material, object); ask(renderer, scene, camera, object); }
    const asked = programs?.slice(had) ?? [];
    do await new Promise((r) => { setTimeout(r, 16); }); while (going() && asked.some((p) => programs!.includes(p) && p.isReady?.() === false)); // one thrown away meanwhile is nobody's to ask about
  }
}

// with a position: three writes another program for a shape without one
const flat = new THREE.Scene(), eye = new THREE.Camera(), sheet = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(9, 3))); sheet.frustumCulled = false; flat.add(sheet);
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
