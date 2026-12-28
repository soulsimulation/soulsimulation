/** The sun's shadows of a whole town, there wherever one looks from (#11785).
 *
 *  The page keeps the shadows of still things in a square round the point the camera looks at (../SunShadowCache.ts): beyond it
 *  nothing is shaded, and whoever flies over a town sees them arrive in strips. A hall gets one map of all of it instead
 *  (still-sun.ts); a town is too wide for that, seen from the street. So it gets both: one coarse map of all that stands still
 *  where the world is built, which knows nothing of the camera, and the page's own fine square near by, the one fading into the
 *  other. From high up the square has nothing to add and is not drawn.
 *
 *  The map is drawn a portion of its triangles a picture, into a spare one that takes the other's place when it is complete.
 *  The page's square then takes the same direction of the sun, so that both throw every shadow to the same place. Until the
 *  first map is complete the page has its shadows as without it, and the change is a fade. What moves is in the sun's own map. */
import * as THREE from 'three';
import { cardGone } from '../../arrival-marks.ts';
import type { ShadowRender, TownShadow } from '../SunShadowCache.ts';
import { insertShaderText } from './material-hooks.ts';
import { lookProbe, type LookFrame, type LookFrameContext, type LookPatch } from './registry.ts';
import { countOf, isMany, matricesOf, printOf, slotsOf, StillThings } from './still-things.ts';
import { StillSides, type Box } from './still-sides.ts';
import { aimAt, castersOf, drawParts, mapLight, topOf, type Part } from './still-sun.ts';

/** The map's height, of its width. */
const HIGH = 3 / 4;
/** Triangles and meshes a picture; how many times that for the first map, and when the clock was set and the sun is further ahead than JUMP, radians. */
const PORTION = 60_000, MESHES = 30, HURRY = 4, JUMP = 0.02;
/** What reaches less far from its middle than this, metres, is lost between the map's texels and is not drawn. */
const LEAST = 0.15;
/** Still things come and go all day: the map takes them up this long after the last time, ms. Near by the page's square has them at once. */
const GATHER = 8000;
/** Where the world is built is looked at again this long after the last time, ms, and only when something changed. */
const SURVEY = 60_000;
/** The longest one picture is held by the search, ms. */
const SLICE = 1;
/** The tip of a 10 m high thing's shadow moves this far, metres, before the map is drawn anew; and the most and the least turn, radians. */
const SHIFT = 0.3, TURN = [0.0015, 0.006] as const;
/** The page's square is asked up to this half size, metres: from there on a chair's or a lamp's shadow is a pixel or two wide, and
 *  the square's texels are no longer much finer than this map's. */
export const NEAR_MOST = 120;
/** One map gives way to the other in so many seconds. */
const FADE = 0.5;
/** Of the things that cast, this share at each side may lie outside the box: a boat house at the far shore must not cost the town
 *  its sharpness. The next one counts where the box would be too wide with the one before. */
const STRAYS = [0.005, 0.01, 0.02, 0.05, 0.1];
/** The box ends on multiples of this, metres, beyond a border; it is at most so wide: a texel of 22 cm. */
const STEP = 16, BORDER = 8, WIDEST = 900;

const NONE: ReadonlySet<THREE.Object3D> = new Set(), at = new THREE.Matrix4(), ball = new THREE.Sphere(), bounds = new THREE.Box3(), NO_BOX: Box = [-Infinity, -Infinity, -Infinity, Infinity, Infinity, Infinity];
const reachOf = (mesh: THREE.Mesh) => { if (!mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere(); return mesh.geometry.boundingSphere!.radius * mesh.matrixWorld.getMaxScaleOnAxis(); };
/** The middles and tops of what casts, five numbers each: x, z, foot, top, reach. */
export function placesOf(parts: readonly Pick<Part, 'mesh'>[]): number[] {
  const out: number[] = [], seen = new Set<THREE.Mesh>(), put = (m: THREE.Matrix4) => { const { center: c, radius: r } = ball.applyMatrix4(m); if (r > 0 && Number.isFinite(c.x + c.y + c.z + r)) out.push(c.x, c.z, c.y - r, c.y + r, r); };
  for (const { mesh } of parts) {
    if (seen.has(mesh)) continue; seen.add(mesh);
    if (isMany(mesh)) {
      const batch = (mesh as THREE.BatchedMesh).isBatchedMesh ? mesh as THREE.BatchedMesh : null, info = batch && (batch as unknown as { _instanceInfo: { active: boolean }[] })._instanceInfo, places = matricesOf(mesh);
      if (!batch && !mesh.geometry.boundingSphere) mesh.geometry.computeBoundingSphere();
      for (let i = 0, n = slotsOf(mesh); i < n; i++) {
        const k = i * 16; if (info ? !info[i].active : !(places[k] || places[k + 5] || places[k + 10])) continue;
        if (batch) { batch.getMatrixAt(i, at); if (!batch.getBoundingSphereAt(batch.getGeometryIdAt(i), ball)) continue; } else { at.fromArray(places, k); ball.copy(mesh.geometry.boundingSphere!); }
        put(at.premultiply(mesh.matrixWorld));
      }
      continue;
    }
    if (!mesh.geometry.boundingBox) mesh.geometry.computeBoundingBox();
    const { min, max } = bounds.copy(mesh.geometry.boundingBox!).applyMatrix4(mesh.matrixWorld); if (max.x >= min.x) out.push((min.x + max.x) / 2, (min.z + max.z) / 2, min.y, max.y, Math.max(max.x - min.x, max.z - min.z) / 2);
  }
  return out;
}
/** Where a world is built: the box round what casts there, but for a few strays far out. `was`, the last one, stays while it holds
 *  what the new one does and isn't much too wide. null: nothing casts, or it is spread wider than one map can show. */
export function builtBox(places: readonly number[], was: Box | null = null): Box | null {
  const n = places.length / 5, sorted = [0, 1].map((k) => Array.from({ length: n }, (_, i) => places[i * 5 + k]).sort((a, b) => a - b)); if (!n) return null;
  for (const stray of STRAYS) { const box = boxOf(places, sorted, Math.floor(n * stray), was); if (box) return box; }
  return null;
}
function boxOf(places: readonly number[], sorted: readonly number[][], cut: number, was: Box | null): Box | null {
  const [[x0, x1], [z0, z1]] = sorted.map((v) => [v[cut], v[v.length - 1 - cut]]); let foot = Infinity, top = -Infinity, reach = 0;
  for (let i = 0; i < places.length; i += 5) { const x = places[i], z = places[i + 1], y0 = places[i + 2], y1 = places[i + 3], r = places[i + 4]; if (x < x0 || x > x1 || z < z0 || z > z1) continue; foot = Math.min(foot, y0); top = Math.max(top, y1); if (r < WIDEST / 8) reach = Math.max(reach, x0 + r - x, x + r - x1, z0 + r - z, z + r - z1); }
  const out = BORDER + reach, low = (v: number) => Math.floor((v - out) / STEP) * STEP, high = (v: number) => Math.ceil((v + out) / STEP) * STEP;
  const box: Box = [low(x0), Math.floor(foot), low(z0), high(x1), Math.ceil(top), high(z1)], area = (b: Box) => (b[3] - b[0]) * (b[5] - b[2]);
  if (Math.max(box[3] - box[0], box[5] - box[2]) > WIDEST) return null;
  return was && was.every((v, i) => i < 3 ? v <= box[i] : v >= box[i]) && area(was) < 1.5 * area(box) ? was : box;
}
/** How far the sun may turn before the map is drawn anew, radians: a low sun throws long shadows, whose tips run. */
export const turnFor = (up: number) => Math.min(TURN[1], Math.max(TURN[0], SHIFT / 10 * up * up));

export class TownSun implements TownShadow {
  /** `gather`, `survey` and `draw`: the longest the page was held by them, ms, after the first map; `gathers`: how often it gathered. */
  readonly stats = { rounds: 0, frames: 0, meshes: 0, triangles: 0, texel: 0, box: null as Box | null, gathers: 0, first: 0, gather: 0, survey: 0, draw: 0, megabytes: 0 };
  readonly nearMost = NEAR_MOST;
  readonly dir = new THREE.Vector3();
  /** The map's width in texels. */
  readonly wide: number;
  private readonly renderer: THREE.WebGLRenderer;
  private readonly baked: THREE.DirectionalLight;
  private shown: THREE.DirectionalLight | null = null;
  private spare: THREE.DirectionalLight | null = null;
  private parts: readonly Part[] = [];
  private round: readonly Part[] = [];
  /** The still things' roots of the last search, of the round under way and of the map shown. */
  private roots: ReadonlySet<THREE.Object3D> = NONE;
  private roundRoots: ReadonlySet<THREE.Object3D> = NONE;
  private held: ReadonlySet<THREE.Object3D> = NONE;
  /** The next part of the round under way; -1: none. */
  private at = -1;
  private box: Box | null = null;
  private revision = NaN;
  private changed = true;
  private search: { readonly roots: readonly THREE.Object3D[]; next: number; print: number; readonly parts: Part[]; readonly all: Set<THREE.Mesh> } | null = null;
  private surveyed = -Infinity;
  private unseen = true;
  /** One number for all that casts, where it stands and how it is divided. */
  private print = NaN;
  private gathered = -Infinity;
  private stale = false;
  private hurry = 1;
  private readonly now = new THREE.Vector3();
  private readonly drawnFor = new THREE.Vector3();
  private readonly things = new StillThings();
  private readonly sides = new StillSides();
  private readonly root = new THREE.Object3D();
  private view: THREE.Camera | undefined;

  constructor(renderer: THREE.WebGLRenderer, baked: THREE.DirectionalLight, wide = 2880) { this.wide = wide; this.renderer = renderer; this.baked = baked; baked.userData.townShadow = this satisfies TownShadow; }
  get ready() { return !!this.shown; }
  get shadow() { return this.shown?.shadow; }
  holds(root: THREE.Object3D) { return this.held.has(root); }

  /** Before each draw, when the page has set the sun and before it hides anything. `atOnce`: a picture page, whose first picture is whole. */
  aim(sun: THREE.DirectionalLight, now: number, atOnce = false, view?: THREE.Camera) {
    this.view = view; this.now.copy(sun.position).sub(sun.target.position).normalize();
    const source = this.baked.userData.shadowSource as { enabled(): boolean; statics(): readonly THREE.Object3D[]; revision(): number } | undefined;
    if (!source || !(sun.intensity > 0) || !source.enabled()) return;
    const top = topOf(this.baked), revision = source.revision() + ((this.baked.userData.stillChanged as number | undefined) ?? 0);
    if (this.things.changed(top, now) || revision !== this.revision) { this.revision = revision; this.changed = true; }
    // each step in pictures of its own; before the first map there is nothing yet that could stutter
    const whole = atOnce || this.surveyed === -Infinity;
    if (this.search) this.gather(top, whole ? Infinity : SLICE);
    else if (this.at < 0 && this.changed && now - this.gathered > GATHER) { this.begin(top, source.statics(), now); if (whole) this.gather(top, Infinity); }
    else if (this.at < 0 && this.unseen && now - this.surveyed > SURVEY) this.survey(now);
    if (this.unseen && whole && !this.search) this.survey(now);
    if (!this.box) return;
    const behind = this.shown ? this.now.angleTo(this.dir) : Infinity, turn = turnFor(this.now.y);
    if (this.at < 0 && (this.search || (!this.stale && behind < turn))) return;
    if (this.at < 0) {
      const { wide } = this, high = wide * HIGH, l = this.spare ??= mapLight(wide, high, 'sun (the town)', this.shown); this.stats.texel = aimAt(l, this.box, this.now); this.stats.megabytes = Math.round(wide * high * (this.shown ? 5 : 3) / 1e6);   // two of 16 bits, and one byte of colour for both
      this.drawnFor.copy(this.now); this.round = this.parts; this.roundRoots = this.roots; this.at = 0; this.stale = false;
    }
    this.hurry = atOnce ? Infinity : behind > JUMP ? HURRY : 1;
  }
  /** Begins to look for all that casts and stands still. */
  private begin(top: THREE.Object3D, roots: readonly THREE.Object3D[], now: number) {
    const from = performance.now(); this.changed = false; this.gathered = now; this.stats.gathers++;
    this.search = { roots: this.things.gather(top, roots, now), next: 0, print: 0, parts: [], all: new Set() }; this.took('gather', from);
  }
  /** Goes on with it for so many ms. */
  private gather(top: THREE.Object3D, most: number) {
    const from = performance.now(), s = this.search!;
    // the stand-ins for heavy models are shown to the shadow pass alone: their hook says which of them cast (shadow-proxy.ts)
    const hook = top.getObjectByName('shadow-proxy hook') as THREE.Mesh | undefined, ask = (h: 'onBeforeShadow' | 'onBeforeRender') => (hook?.[h] as ((r: THREE.WebGLRenderer) => void) | undefined)?.(this.renderer);
    ask('onBeforeShadow');
    do for (const p of castersOf(s.roots.slice(s.next, s.next += 16), PORTION)) {
      if (isMany(p.mesh) ? !countOf(p.mesh) : reachOf(p.mesh) < LEAST) continue;
      // a copy on its way is in the sun's own map, not in this one
      const side = this.sides.of(p.mesh, NO_BOX, this.things.of(p.mesh)); s.all.add(p.mesh); if (side === 'out') continue;
      s.print += (p.mesh.id % 9973 + 1) * (printOf(p.mesh.matrixWorld) + p.triangles + (this.things.of(p.mesh)?.version ?? 0) * 0.37 + 1);
      if (side === 'in') s.parts.push(p); else if (side.in.length) s.parts.push({ ...p, sides: side });
    } while (s.next < s.roots.length && performance.now() - from < most);
    ask('onBeforeRender');
    if (s.next >= s.roots.length) {
      this.search = null; this.sides.keep(s.all); this.parts = s.parts; this.roots = new Set(s.roots); if (s.print !== this.print) { this.print = s.print; this.stale = this.unseen = true; } else this.held = this.roots;
      this.stats.meshes = s.parts.length; this.stats.triangles = Math.round(s.parts.reduce((n, p) => n + p.triangles, 0));
    }
    this.took('gather', from);
  }
  private survey(now: number) {
    const from = performance.now(), was = this.box; this.surveyed = now; this.unseen = false;
    this.stats.box = this.box = builtBox(placesOf(this.parts), was); if (this.box !== was) this.stale = true; this.took('survey', from);
  }
  private took(what: 'gather' | 'survey', from: number) { const ms = performance.now() - from; if (this.shown) this.stats[what] = Math.max(this.stats[what], ms); else this.stats.first += ms; }
  /** In the page's shadow pass, every picture: the next portion. */
  draw(render: ShadowRender, camera: THREE.Camera) {
    if (this.at < 0 || (this.view && camera !== this.view)) return;
    const from = this.at, began = performance.now(), most = PORTION * this.hurry, meshes = MESHES * this.hurry; let triangles = 0;
    while (this.at < this.round.length && (this.at === from || (triangles + this.round[this.at].triangles <= most && this.at - from < meshes))) triangles += this.round[this.at++].triangles;
    drawParts(this.renderer, this.spare!, this.round, from, this.at, topOf(this.baked), this.root, render, camera); this.stats.frames++; this.stats.draw = Math.max(this.stats.draw, performance.now() - began);
    if (this.at < this.round.length) return;
    const next = this.spare!; this.spare = this.shown; this.shown = next; this.dir.copy(this.drawnFor); this.held = this.roundRoots; this.at = -1; this.stats.rounds++;
    next.shadow.needsUpdate = false; tellTown(next.shadow, this.stats.texel);
  }
  dispose() {
    if (this.baked.userData.townShadow === this) delete this.baked.userData.townShadow;
    for (const l of [this.shown, this.spare]) l?.shadow.dispose(); this.shown = this.spare = null; this.sides.dispose(); this.parts = this.round = []; this.search = null; this.roots = this.roundRoots = this.held = NONE; this.at = -1;
  }
}

export const townUniforms = {
  tTown: { value: null as THREE.Texture | null }, uTownAt: { value: new THREE.Matrix4() },
  /** Half a texel of it, across and down; how much nearer to the sun a point asks at least, and how far off its surface that must bring it, both in the map's depth. */
  uTownMap: { value: new THREE.Vector4(0, 0, 0, 0) },
  /** How much of it is there; how much of the page's fine square; that one's radius and the width of its fade, of the square's half size. */
  uTown: { value: new THREE.Vector4(0, 1, 1, 0.2) },
};
function tellTown(shadow: THREE.DirectionalLightShadow, texel: number) {
  const { far, near } = shadow.camera; townUniforms.tTown.value = shadow.map!.depthTexture; townUniforms.uTownAt.value.copy(shadow.matrix);
  townUniforms.uTownMap.value.set(0.5 / shadow.mapSize.x, 0.5 / shadow.mapSize.y, -0.06 / (far - near), 1.2 * texel / (far - near));
}

/** One answer from two maps. The fine one counts up to a circle round what the camera looks at, whose radius goes with the
 *  distance and not in the steps of the square it lies in; the coarse one from there on. What moves fades out towards the end
 *  of its square. The text is as short as it can be, and the point's place in the coarse map comes from the vertices: a driver
 *  works a tenth of a second on each program that has it, and all of that is in front of a first visit's picture. */
const WHEN = '#if defined( USE_SHADOWMAP ) && defined( SHADOWMAP_TYPE_PCF ) && NUM_DIR_LIGHT_SHADOWS == 2 && ! defined( USE_REVERSED_DEPTH_BUFFER )';
const PLACE = /* glsl */`${WHEN}
uniform mat4 uTownAt; uniform vec4 uTownMap; varying vec3 vTown;
#endif`;
// it asks from nearer to the sun, along the sun's own ray: off the surface along its normal, every shadow would end too soon
const PUT = /* glsl */`${WHEN}
	vTown = ( uTownAt * worldPosition ).xyz;
	vTown.z += uTownMap.z - uTownMap.w / max( abs( dot( shadowWorldNormal, normalize( vec3( uTownAt[ 0 ].z, uTownAt[ 1 ].z, uTownAt[ 2 ].z ) ) ) ), 0.3 );
#endif`;
const GLSL = /* glsl */`${WHEN}
#define LOOK_SUN_SHADE townSunShade()
uniform highp sampler2DShadow tTown; uniform vec4 uTownMap, uTown; varying vec3 vTown;
float townSunShade() {
	float away = 2.0 * length( vDirectionalShadowCoord[ 0 ].xy - 0.5 ), fine = 1.0 - uTown.x * ( 1.0 - uTown.y * ( 1.0 - smoothstep( uTown.z - uTown.w, uTown.z, away ) ) );
	vec3 a = vec3( uTownMap.xy, 0.0 ), b = vec3( - a.x, a.yz );
	float far = 0.25 * ( texture( tTown, vTown + a ) + texture( tTown, vTown - a ) + texture( tTown, vTown + b ) + texture( tTown, vTown - b ) );
	far = max( far, step( 0.5, max( abs( vTown.x - 0.5 ), abs( vTown.y - 0.5 ) ) ) );
	float lit = mix( far, getShadow( directionalShadowMap[ 1 ], directionalLightShadows[ 1 ].shadowMapSize, directionalLightShadows[ 1 ].shadowIntensity, directionalLightShadows[ 1 ].shadowBias, directionalLightShadows[ 1 ].shadowRadius, vDirectionalShadowCoord[ 1 ] ), fine );
	float held = 1.0 - uTown.x * smoothstep( 0.85, 1.0, max( abs( vDirectionalShadowCoord[ 0 ].x - 0.5 ), abs( vDirectionalShadowCoord[ 0 ].y - 0.5 ) ) * 2.0 );
	return min( lit, mix( 1.0, getShadow( directionalShadowMap[ 0 ], directionalLightShadows[ 0 ].shadowMapSize, directionalLightShadows[ 0 ].shadowIntensity, directionalLightShadows[ 0 ].shadowBias, directionalLightShadows[ 0 ].shadowRadius, vDirectionalShadowCoord[ 0 ] ), held ) );
}
#endif`;
const LIT = new Set(['MeshStandardMaterial', 'MeshPhysicalMaterial', 'MeshLambertMaterial', 'MeshPhongMaterial', 'MeshToonMaterial']);
export const townShadePatch: LookPatch = {
  id: 'town-shade', order: 5, uniforms: townUniforms,
  applies: (material, _object, { light, subjects }, tier) => tier === 'full' && light.townShadows > 0 && !(light.wholeShadows && subjects.box) && LIT.has(material.type),
  patch: (shader) => insertShaderText(shader, 'vertexShader', '#include <shadowmap_pars_vertex>', PLACE) && insertShaderText(shader, 'vertexShader', '#include <shadowmap_vertex>', PUT)
    && insertShaderText(shader, 'fragmentShader', '#include <shadowmap_pars_fragment>', GLSL),
};

export function townSun(): LookFrame {
  let town: TownSun | null = null;
  const { uTown } = townUniforms, stop = () => { town?.dispose(); town = null; uTown.value.set(0, 1, 1, 0.2); townUniforms.tTown.value = null; };
  return {
    id: 'town-sun', order: -94,
    start() { const unask = lookProbe('__townSun', () => town && { ...town.stats, shares: uTown.value.toArray() }); return () => { unask(); stop(); }; },
    frame({ renderer, camera, target, light, daylight, tier, shot, dt, record: { light: k, subjects: { box } } }: LookFrameContext) {
      const { sun, baked } = light;
      if (!k.townShadows || (k.wholeShadows && box) || tier !== 'full' || !baked || renderer.capabilities.maxTextureSize < k.townShadows || (town && town.wide !== k.townShadows)) { if (town) stop(); return; }
      // until the world has a clock the page puts up a sun of its own; and the first visit's card goes first
      if (!town && (daylight === null || !cardGone())) return;
      (town ??= new TownSun(renderer, baked, k.townShadows)).aim(sun, performance.now(), shot, camera);
      const { value } = uTown, step = shot ? 1 : dt / FADE, half = sun.shadow.camera.right, wants = half <= NEAR_MOST ? 1 : 0, go = (v: number, to: number) => v + Math.min(step, Math.max(-step, to - v));
      value.x = go(value.x, town.ready ? 1 : 0); value.y = go(value.y, wants);
      const radius = Math.min(half, Math.max(24, camera.position.distanceTo(target) * 0.9 + 12)); value.z = radius / half; value.w = 0.3 * value.z;
    },
  };
}
