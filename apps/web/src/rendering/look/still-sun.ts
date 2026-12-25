/** The sun's shadow of everything that stands still, whole (#10211).
 *
 *  The page keeps it in a square that follows the camera (../SunShadowCache.ts): beyond its edge nothing is shaded, and the
 *  edge runs over the floor with whoever walks. A world whose look names its space (`subjects.box`) gets one map of all of
 *  it instead, fitted to the box as the sun sees it. Whatever lies outside that map cannot be shaded by anything inside, so
 *  it has no edge to see; and it knows nothing of the camera, so nothing comes, goes or changes while one moves. What stands
 *  outside the box keeps its shadow in the page's square (still-sides.ts).
 *
 *  It is drawn anew when the sun has turned a little (SUN_STEP), or a still thing has come, gone or moved; not when the page
 *  only says that one has changed and it casts as before. A portion of its triangles a frame goes into a spare map, which
 *  takes the other's place once it is complete. A change in between begins the round again. Until the first one is complete
 *  the page keeps its own. What moves keeps its shadow in the sun's own map. */
import * as THREE from 'three';
import type { StillShadow } from '../SunShadowCache.ts';
import { dress, follow, passOver, StillSides, type Box, type Copies, type Sides } from './still-sides.ts';
import { countOf, holdsAll, isMany, movesOf, printOf, standOf, StillThings, type Stand } from './still-things.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';
import { tellSunRim } from './sun-shade.ts';

/** The map's size in texels, and texels left free at its sides for the filter. */
const WIDE = 3840, HIGH = 2880, FREE = 8;
/** Redrawn when the sun has turned this far, degrees: an edge moves by a small part of its own blur. Turned further than
 *  JUMP while a round is under way (the clock was set), the round begins again. */
export const SUN_STEP = 0.03;
const JUMP = 0.3;
/** Triangles a frame; the most, for the first map and for a sun that is ahead of its shadows; and how long a round may be
 *  begun again before it is finished with what it has, ms. */
const PORTION = 150_000, MOST = 1_000_000, PATIENCE = 300;
/** Blur of the edge and the step off a surface, metres. */
const BLUR = 0.15, OFF = 0.1;
/** How far behind the box a shadow is still known, metres. */
const REACH = 400;

export type SunFit = { texel: number; /** Which way is up in the map. */ up: readonly [number, number, number];
  /** From the box's middle to its nearest and farthest point along the light, and how far the map sees. */ deep: number; far: number };
/** The box in the sun's view, turned so that its longer side lies along the map's; the size of a texel goes in steps of 1%,
 *  so that the grid keeps its size as the sun turns. */
export function fitSun([x0, y0, z0, x1, y1, z1]: Box, [dx, dy, dz]: readonly [number, number, number], wide = WIDE, high = HIGH): SunFit {
  const h = [(x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2], along = ([x, y, z]: readonly number[]) => Math.abs(x) * h[0] + Math.abs(y) * h[1] + Math.abs(z) * h[2];
  const l = h[0] >= h[2] ? Math.hypot(dy, dz) : Math.hypot(dx, dy), up = h[0] >= h[2] ? [0, dz / l, -dy / l] as const : [-dy / l, dx / l, 0] as const;   // across both the light and that side
  const right = [up[1] * dz - up[2] * dy, up[2] * dx - up[0] * dz, up[0] * dy - up[1] * dx];
  const need = Math.max(2 * along(right) / (wide - 2 * FREE), 2 * along(up) / (high - 2 * FREE)), deep = along([dx, dy, dz]) + 1;
  return { texel: 1.01 ** Math.ceil(Math.log(need) / Math.log(1.01)), up, deep, far: 2 * deep + Math.min(REACH, (y1 - y0) / Math.max(dy, 0.05)) };
}

/** "Is this point in the sun?", for shaders of the look's own (shafts, light from the ground): 1 in the sun, 0 in shade, one
 *  read of the still things' shadow. With `light.wholeShadows` it holds in the whole of `subjects.box`, in the air too, and
 *  outside it, where nothing in the box shades, it is 1; without, it knows only the page's square round the camera. Spread
 *  `sunAtUniforms` into the uniforms and put SUN_AT_GLSL after the precision lines. */
export const sunAtUniforms = { tSunStill: { value: null as THREE.Texture | null }, uSunStill: { value: new THREE.Matrix4() } };
export const SUN_AT_GLSL = /* glsl */`
uniform highp sampler2DShadow tSunStill; uniform mat4 uSunStill;
float lookSunAt( vec3 world ) {
	vec3 at = ( uSunStill * vec4( world, 1.0 ) ).xyz;
	return all( greaterThan( at, vec3( 0.0 ) ) ) && all( lessThan( at, vec3( 1.0 ) ) ) ? texture( tSunStill, at ) : 1.0;
}`;
function tellSunAt({ sun, baked }: { sun: THREE.DirectionalLight; baked: THREE.DirectionalLight | null }) {
  const shadow = (baked?.shadow?.map ? baked : sun)?.shadow; if (!shadow) return;
  sunAtUniforms.tSunStill.value = shadow.map?.depthTexture ?? null; sunAtUniforms.uSunStill.value.copy(shadow.matrix);
}

/** A part of one mesh: all of it, or a run of its corners when it alone is more than a portion; of copies on both sides of the walls the ones inside. */
type Part = { mesh: THREE.Mesh; triangles: number; start: number; count: number; sides?: Sides };
const cornersOf = (g: THREE.BufferGeometry) => Math.min((g.index ?? g.attributes.position)?.count ?? 0, g.drawRange.start + g.drawRange.count) - g.drawRange.start;
/** What casts under these roots, now (before the page hides for a draw what the camera does not need). */
export function castersOf(roots: readonly THREE.Object3D[], portion = PORTION): Part[] {
  const out: Part[] = [];
  const walk = (o: THREE.Object3D) => {
    if (!o.visible) return;
    const m = o as THREE.Mesh;
    if (m.isMesh && m.castShadow && m.geometry) {
      const g = m.geometry, corners = cornersOf(g), copies = (m as THREE.InstancedMesh).isInstancedMesh ? (m as THREE.InstancedMesh).count : 1, triangles = corners * copies / 3;
      const whole = triangles <= portion || copies > 1 || (m as THREE.BatchedMesh).isBatchedMesh || Array.isArray(m.material), run = whole ? corners : portion * 3;
      for (let at = 0; at < corners; at += run) { const count = Math.min(run, corners - at); out.push({ mesh: m, triangles: whole ? triangles : count / 3, start: whole ? -1 : g.drawRange.start + at, count }); }
    }
    for (const c of o.children) walk(c);
  };
  for (const r of roots) walk(r);
  return out;
}

/** All that a mesh's shadow depends on. Copies on their way are not in the map: their steps change nothing here. */
function shadeOf(m: THREE.Mesh, triangles: number, copies?: Copies): string {
  const { position } = m.geometry.attributes, { side, shadowSide, alphaTest } = m.material as THREE.Material;
  return [m.id, m.geometry.id, (position as THREE.BufferAttribute | undefined)?.version, triangles, side, shadowSide, alphaTest, printOf(m.matrixWorld), copies ? `v${copies.version}` : isMany(m) ? movesOf(m) + countOf(m) / 1e6 : 0].join();
}
/** What casts in a map, as it stood when it was drawn. */
type Holds = Map<THREE.Mesh, Stand>;
const NONE: readonly THREE.Object3D[] = [], NOTHING: Holds = new Map();
export class StillSun implements StillShadow {
  /** `aim` and `draw`: the longest the page was held by them, ms. */
  readonly stats = { rounds: 0, begun: 0, parts: 0, triangles: 0, frames: 0, texel: 0, aim: 0, draw: 0, /** Outside the box, left to the page's square. */ outside: { things: 0, copies: 0, blocks: 0, triangles: 0 } };
  private readonly renderer: THREE.WebGLRenderer;
  private readonly baked: THREE.DirectionalLight;
  /** The page's own cached map, while ours is in its place. */
  private was: THREE.WebGLRenderTarget | null = null;
  /** The one shown, and the one being drawn: a light that shines on nothing, for its shadow. */
  private shown: THREE.DirectionalLight | null = null;
  private spare: THREE.DirectionalLight | null = null;
  private parts: readonly Part[] = [];
  /** What the round under way draws: what cast when it began. */
  private round: readonly Part[] = [];
  private held: readonly THREE.Object3D[] = NONE;
  /** Of each, the meshes that cast. */
  private groups: readonly { root: THREE.Object3D; casters: readonly THREE.Mesh[] }[] = [];
  /** Of those, the ones that cast: as they stand now, in the round under way, and in the map shown. The page leaves out of
   *  the sun's own map only what the map shown holds as it stands now (`out`); whatever came, moved or grew since is drawn
   *  there until this map has it, so that nothing stands without a shadow. */
  private cast: Holds = NOTHING;
  private roundOf: Holds = NOTHING;
  private shownOf: Holds = NOTHING;
  private out: readonly THREE.Object3D[] = NONE;
  /** The same three as one text each. */
  private shade = '';
  private roundShade = '';
  private shownShade = '';
  private readonly sides = new StillSides();
  /** Copies drawn together that stand on both sides of the walls; and of those, the ones whose inner copies the map shown holds. */
  private both: ReadonlyMap<THREE.Mesh, Sides> = new Map();
  private split: readonly THREE.Mesh[] = [];
  /** Something came or went, not only the sun turned: the round takes the largest portions, so that no shadow of a thing that went stays. */
  private hurry = false;
  private revision = NaN;
  private box = '';
  private readonly dir = new THREE.Vector3();
  private readonly shownFor = new THREE.Vector3();
  private readonly drawnFor = new THREE.Vector3();
  /** Where the round is: the next part, or -1 for none under way. When it was first wanted, ms. */
  private at = -1;
  private pass: THREE.WebGLRenderer['shadowMap'];
  private since = 0;
  private portion = PORTION;
  private stale = true;
  private readonly things = new StillThings();
  private readonly root = new THREE.Object3D();

  constructor(renderer: THREE.WebGLRenderer, baked: THREE.DirectionalLight) {
    this.renderer = renderer; this.baked = baked;
    baked.userData.stillShadow = this satisfies StillShadow; this.pass = renderer.shadowMap;
  }
  /** The graphics context was lost and is back: three has a new shadow pass and every map is empty. The page's own is drawn at once, and serves until this one is whole again. */
  private startOver() {
    this.pass = this.renderer.shadowMap; this.pass.needsUpdate = true; if (this.shown) this.baked.shadow.map = this.was;
    this.spare ??= this.shown; this.shown = null; this.at = -1; this.stale = this.hurry = true; this.shownOf = NOTHING; this.leaveOut();
  }
  get ready(): boolean { return !!this.shown; }
  private light(): THREE.DirectionalLight {
    const l = new THREE.DirectionalLight(0x000000, 0), { shadow } = l; l.castShadow = true; shadow.mapSize.set(WIDE, HIGH);
    // one byte of colour nobody reads instead of three's four, and 16 bits of depth: a centimetre over the whole depth
    const map = shadow.map = new THREE.WebGLRenderTarget(WIDE, HIGH, { format: THREE.RedFormat, generateMipmaps: false }), depth = map.depthTexture = new THREE.DepthTexture(WIDE, HIGH, THREE.UnsignedShortType);
    depth.compareFunction = THREE.LessEqualCompare; depth.minFilter = depth.magFilter = THREE.LinearFilter; depth.name = map.texture.name = 'sun (still things)';
    return l;
  }
  /** Before each draw, when the page has set the sun and before it hides anything. */
  aim(box: Box, sun: THREE.DirectionalLight, now: number, atOnce = false) { const from = performance.now(); this.plan(box, sun, now, atOnce); this.stats.aim = Math.max(this.stats.aim, performance.now() - from); }
  private plan(box: Box, sun: THREE.DirectionalLight, now: number, atOnce: boolean) {
    if (this.pass !== this.renderer.shadowMap) this.startOver();
    this.dir.copy(sun.position).sub(sun.target.position).normalize();
    const source = this.baked.userData.shadowSource as { statics(): readonly THREE.Object3D[]; revision(): number } | undefined, key = box.join();
    if (!source || !(sun.intensity > 0)) return;
    const top = topOf(this.baked), revision = source.revision() + ((this.baked.userData.stillChanged as number | undefined) ?? 0), other = key !== this.box, moved = this.things.changed(top, now) || other; let anew = moved || revision !== this.revision;
    if (other) this.shownOf = NOTHING;   // of another box: the page draws all until this one's map is there
    if (anew) { this.revision = revision; this.box = key; this.collect(top, source.statics(), now, box); anew = moved || this.shade !== (this.at < 0 ? this.shownShade : this.roundShade); }
    if (anew) {
      this.stale = this.hurry = true;
      if (this.shown) this.renderer.shadowMap.needsUpdate = true;   // the page draws its shadows in every second picture only: what came has its own in this one
    }
    if (!this.shown && !this.parts.length) return;   // a world still on its way: an empty map would take the place of the page's own
    const behind = this.shown ? THREE.MathUtils.radToDeg(this.dir.angleTo(this.shownFor)) : Infinity;
    if (this.at < 0 && !this.stale && behind < SUN_STEP) return;
    if (this.at < 0) this.since = now;
    const late = now - this.since > PATIENCE;   // begun again and again: this round is finished with what it has, and the next follows
    if (this.at < 0 || other || (!late && (anew || THREE.MathUtils.radToDeg(this.dir.angleTo(this.drawnFor)) > JUMP))) this.begin(box);
    // a sun that is ahead of its shadows gets larger portions, so that no edge lags behind for long
    this.portion = atOnce ? Infinity : this.hurry ? MOST : Math.min(MOST, PORTION * Math.max(1, behind / (2 * SUN_STEP)));
  }
  private collect(top: THREE.Object3D, roots: readonly THREE.Object3D[], now: number, box: Box) {
    // the stand-ins for heavy models are shown to the shadow pass alone: their hook says which of them cast (shadow-proxy.ts)
    const hook = top.getObjectByName('shadow-proxy hook') as THREE.Mesh | undefined, ask = (h: 'onBeforeShadow' | 'onBeforeRender') => (hook?.[h] as ((r: THREE.WebGLRenderer) => void) | undefined)?.(this.renderer);
    ask('onBeforeShadow'); this.held = this.things.gather(top, roots, now); const parts: Part[] = [], cast: Holds = new Map(), sum = new Map<THREE.Mesh, number>(), all = new Set<THREE.Mesh>(), both = new Map<THREE.Mesh, Sides>(), outside = { things: 0, copies: 0, blocks: 0, triangles: 0 };
    this.groups = this.held.map((root) => { const of = castersOf([root]);
      for (const p of of) {
        const side = this.sides.of(p.mesh, box, this.things.of(p.mesh)); all.add(p.mesh); if (side === 'out') { outside.things++; outside.triangles += p.triangles; continue; }
        const share = side === 'in' ? 1 : side.in.length / (side.in.length + side.out.length); if (side !== 'in') { both.set(p.mesh, side); outside.copies += side.out.length; outside.blocks += side.blocks.length; outside.triangles += p.triangles * (1 - share); }
        if (share) parts.push(side === 'in' ? p : { ...p, sides: side, triangles: p.triangles * share }); sum.set(p.mesh, (sum.get(p.mesh) ?? 0) + p.triangles);
      }
      return { root, casters: [...new Set(of.map((p) => p.mesh))] }; });
    this.sides.keep(all); this.both = both; this.stats.outside = outside;
    for (const [mesh, triangles] of sum) cast.set(mesh, standOf(mesh, triangles, this.things.of(mesh)?.loose));
    this.parts = parts; this.cast = cast; this.shade = [...sum].map(([m, n]) => shadeOf(m, n, this.things.of(m))).sort().join(' '); ask('onBeforeRender'); this.leaveOut();
  }
  /** A root whose casters are all held goes whole; of any other the held ones alone, so that one copy that came does not bring back the rest. */
  private leaveOut() {
    const held = (m: THREE.Mesh) => { const was = this.shownOf.get(m), now = this.cast.get(m); return !!was && !!now && holdsAll(was, now); }, out: THREE.Object3D[] = [];
    const batch = (m: THREE.Mesh) => (m as THREE.BatchedMesh).isBatchedMesh && this.both.has(m), split: THREE.Mesh[] = [];
    for (const { root, casters } of this.groups) {
      const all = casters.filter(held), whole = all.filter((m) => !batch(m)), left = whole.length < casters.length ? whole.filter((m) => !m.children.length) : whole;
      if (whole.length < casters.length) out.push(...left); else if (whole.length) out.push(root);
      split.push(...left.filter((m) => this.both.has(m)), ...all.filter(batch));
    }
    this.out = out; this.split = split;
  }
  /** For the page's own pass, which leaves out what this map holds: of what stands on both sides of the walls it draws the copies outside. */
  outside(scene: THREE.Object3D): () => void {
    const undo: (() => void)[] = [], blocks: THREE.Object3D[] = [];
    for (const m of this.split) { const side = this.both.get(m)!; if ((m as THREE.BatchedMesh).isBatchedMesh) undo.push(passOver(m as THREE.BatchedMesh, side.in)); else { for (const b of side.blocks) blocks.push(dress(b, m)); if (side.loose) blocks.push(follow(side.loose, m)); } }
    const { children } = scene; if (blocks.length) { scene.children = [...children, ...blocks]; undo.push(() => { scene.children = children; }); }
    return () => { for (const u of undo) u(); };
  }
  private begin(box: Box) {
    const l = (this.spare ??= this.light()), { shadow } = l, cam = shadow.camera, { texel, up, deep, far } = fitSun(box, this.dir.toArray()); cam.up.set(...up);
    l.target.position.set((box[0] + box[3]) / 2, (box[1] + box[4]) / 2, (box[2] + box[5]) / 2); l.position.copy(l.target.position).addScaledVector(this.dir, deep);
    Object.assign(cam, { left: -WIDE / 2 * texel, right: WIDE / 2 * texel, top: HIGH / 2 * texel, bottom: -HIGH / 2 * texel, near: 0, far }); cam.updateProjectionMatrix();
    l.updateMatrixWorld(); l.target.updateMatrixWorld(); this.drawnFor.copy(this.dir); this.at = 0; this.stale = false; this.round = this.parts; this.roundOf = this.cast; this.roundShade = this.shade;
    this.stats.begun++; this.stats.texel = texel;
  }

  /** In the page's shadow pass, every frame: the next portion. Returns what this map holds, for the sun's own to leave out. */
  draw(render: THREE.WebGLRenderer['shadowMap']['render'], camera: THREE.Camera): readonly THREE.Object3D[] | undefined {
    if (this.at >= 0) {
      const began = performance.now(), from = this.at; let triangles = 0;
      while (this.at < this.round.length && (this.at === from || triangles + this.round[this.at].triangles <= this.portion)) triangles += this.round[this.at++].triangles;
      this.drawParts(from, this.at, render, camera); this.stats.frames++; this.stats.triangles += triangles;
      if (this.at >= this.round.length) this.swap();
      this.stats.draw = Math.max(this.stats.draw, performance.now() - began);
    }
    return this.shown ? this.out : undefined;
  }
  private drawParts(from: number, to: number, render: THREE.WebGLRenderer['shadowMap']['render'], camera: THREE.Camera) {
    const { renderer } = this, map = renderer.shadowMap, { autoUpdate, needsUpdate } = map, clear = renderer.clear, top = topOf(this.baked), undo: (() => void)[] = [], draw: THREE.Object3D[] = []; let cleared = from > 0;
    const flush = () => { this.root.children = draw; map.needsUpdate = true; render.call(map, [this.spare!], this.root as unknown as THREE.Scene, camera); draw.length = 0; renderer.clear = () => {}; cleared = true; };
    try {
      map.autoUpdate = false; if (from > 0) renderer.clear = () => {};
      for (let i = from; i < to; i++) {
        const { mesh, start, count, sides } = this.round[i], { visible, castShadow, children } = mesh; if (topOf(mesh) !== top) continue;   // gone since the round began
        if (sides?.inside) { draw.push(dress(sides.inside, mesh)); continue; }
        if (sides) undo.push(passOver(mesh as THREE.BatchedMesh, sides.out));
        // drawn alone: whatever hangs on it has a part of its own
        mesh.visible = mesh.castShadow = true; mesh.children = []; undo.push(() => { mesh.visible = visible; mesh.castShadow = castShadow; mesh.children = children; });
        draw.push(mesh);
        if (start < 0) continue;
        const range = mesh.geometry.drawRange, { start: s, count: c } = range; mesh.geometry.setDrawRange(start, count); flush(); mesh.geometry.setDrawRange(s, c);
      }
      if (draw.length || !cleared) flush();
    } finally { for (const u of undo.reverse()) u(); this.root.children = []; renderer.clear = clear; map.autoUpdate = autoUpdate; map.needsUpdate = needsUpdate; }
  }
  private swap() {
    const next = this.spare!, { shadow } = this.baked, { texel } = this.stats; if (!this.shown) this.was = shadow.map as THREE.WebGLRenderTarget | null;
    this.spare = this.shown; this.shown = next; this.shownFor.copy(this.drawnFor); this.at = -1; this.stats.rounds++; this.stats.parts = this.round.length; this.shownOf = this.roundOf; this.shownShade = this.roundShade; this.hurry = this.stale; this.leaveOut();
    shadow.map = next.shadow.map; shadow.matrix.copy(next.shadow.matrix); shadow.mapSize.set(WIDE, HIGH); shadow.radius = Math.max(1, BLUR / texel); shadow.normalBias = OFF; shadow.bias = -0.03 / next.shadow.camera.far;
    shadow.needsUpdate = false;   // the page asks for the first pass of all to draw into this light's map (daylight.ts): not into ours
    tellSunAt({ sun: this.baked, baked: this.baked });   // the picture just being drawn already asks
  }
  dispose() {
    const { shadow, userData } = this.baked; if (userData.stillShadow === this) delete userData.stillShadow;
    if (this.shown) shadow.map = this.was; for (const l of [this.shown, this.spare]) l?.shadow.dispose(); this.shown = this.spare = null; this.parts = []; this.held = this.out = NONE; this.groups = []; this.split = []; this.both = new Map(); this.sides.dispose(); this.cast = this.roundOf = this.shownOf = NOTHING;
  }
}
function topOf(o: THREE.Object3D) { let p = o; while (p.parent) p = p.parent; return p; }

export function stillSun(): LookFrame {
  let still: StillSun | null = null;
  const stop = () => { still?.dispose(); still = null; };
  return {
    id: 'still-sun', order: -95, // after the sun's own strength, before whoever reads its maps
    start() { const unask = lookProbe('__stillSun', () => still?.stats); return () => { unask(); stop(); sunAtUniforms.tSunStill.value = null; }; },
    frame({ renderer, light, daylight, tier, shot, record: { light: { wholeShadows }, subjects: { box } } }: LookFrameContext) {
      tellSunAt(light); tellSunRim(light.sun.shadow);
      if (!wholeShadows || !box || tier !== 'full' || !light.baked || renderer.capabilities.maxTextureSize < WIDE) { if (still) stop(); return; }
      // until the world has a clock the page puts up a sun of its own (../../daylight.ts): a map for that one would hold half a world, and at night nothing would be added to it. A world without a clock keeps the page's own map
      if (daylight === null && !still?.ready) return;
      (still ??= new StillSun(renderer, light.baked)).aim(box, light.sun, performance.now(), shot);
    },
  };
}
