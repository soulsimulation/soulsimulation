// #9942: ripples, crust, bedrock, stones and gathered sand at walking distance.
// The record names the meshes that are ground. Each wears a copy of its own material that this file's patch draws sand on
// (../ground/surface.ts); a picture from above (../ground/map.ts) tells it what stands where; stones and gathered sand are
// real shapes (../ground/stones.ts). Nothing of it is on phones. What anybody walks on is not touched.
import * as THREE from 'three';
import { compileUnderLook, keyUnderLook } from '../first-load.ts';
import { insertShaderText } from '../material-hooks.ts';
import { lookProbe, registerLookFrame, registerLookPatch, type LookFrameContext } from '../registry.ts';
import { GroundDetail } from '../ground/detail.ts';
import { GroundMap, regionFor, type MapThing } from '../ground/map.ts';
import { Drift } from '../ground/drift.ts';
import { meets, Still, type Square } from '../ground/still.ts';
import { GroundStones, landBase } from '../ground/stones.ts';
import { arrivalOver } from '../../../arrival-marks.ts';
import { BEHIND_MS, behindCard } from '../behind-card.ts';
import { farBy } from '../ground/far-desk.ts';
import { farAir, farGround, farUniforms, rangesOf, readFarSky, rockPatch, rockUniforms, Skyline } from '../ground/skyline.ts';
import { Strewn } from '../ground/strewn.ts';
import { luma } from '../sky/air.ts';
import { GROUND_LIT, GROUND_MAIN, GROUND_OWN, GROUND_PARS, groundUniforms, TRACK_VERTEX, TRACK_VERTEX_PARS } from '../ground/surface.ts';
import type { EntityInstancer } from '../../../EntityInstancer.ts';
import { lookMatches } from './subjects.ts';

export const ground = {
  /** Which meshes are bare ground (patterns as in `subjects`); none: nothing here is drawn. */
  of: [] as string[],
  /** What grows: less sand gathers at its foot, and fewer stones lie there. */
  plants: [] as string[],
  /** Which of them people rake and tread: no ripples or bedrock there, few stones, and more of the ground's own colour. */
  tended: [] as string[],
  /** Tracks of wheels and feet that the page lays over the ground as strips: ground too (they need not be in `of`), pressed flat,
   *  the crust broken, and worn away in places. */
  tracks: [] as string[],
  /** Rocks the world has strewn about, to be drawn as real stone where they lie; and drawings of ripples and the like on the
   *  ground, which makes its own. */
  rocks: [] as string[], instead: [] as string[],
  /** Relief of the wind's ripples, of the broken crust, of trodden lumps and of single grains; 1: as in nature. */
  ripples: 0, crust: 0, lumps: 0, grains: 0,
  /** How much of it is left while the sun stands at 10 degrees or lower; all of it from 30 degrees on. */
  lowSun: 1,
  /** Grains that flash against the sun. */
  sparkle: 0,
  /** Flat slabs of rock that the sand leaves bare here and there. */
  bedrock: 0,
  /** Stones up to 30 cm, none higher than a foot steps over; 1: a stony plain. */
  stones: 0,
  /** How many more of them lie beside buildings and other things, 0 to 1. At 0 the bare gaps between their fields go on up to a wall. */
  stonesNear: 0.5,
  /** Their colours, the commonest first; none: like the ground, darker. */
  stoneColors: [] as string[],
  /** How dark it is behind a small stone: 1 as other shade is there, 0 no shade of its own. */
  stoneShade: 1,
  /** Rocks throw their shadow with the side the sun sees; false: with the far one, as the page does by itself. */
  sunSideCasts: true,
  /** Metres: how far two grounds run into one another; 0: they meet in a line. */
  border: 0,
  /** What the ground is made of: fine bright dust, dark sand, rock; how much sand lies over the dust, and how much the
   *  mesh's own colour still tints both, on open land and on tended ground. */
  dustColor: '#ffffff', sandColor: '#ffffff', rockColor: '#ffffff', sand: 0, own: 1, ownTended: 1,
  /** 1: the ground is made of the mesh's own colour; the three colours above then say what dust, sand and rock are beside it
   *  (white: the same). For a world that keeps its ground's colour. */
  self: 0,
  /** A dry lake bed, 0 to 1: the crust is mud split into plates; places that are still damp, darker and smooth; round what
   *  stands there feet have broken the plates to dust. */
  mud: 0, damp: 0, trodden: 0,
  /** How light tended ground is beside open land of the same make. */
  tendedLight: 1,
  /** Fine dust near things, 0 to 1. */
  dust: 0,
  /** Metres: how much sand lies against a long wall (stones.ts keeps it low where a body can stand, and out of doorways).
   *  Against a post it is next to nothing. */
  drift: 0,
  /** 1: the plain out to the horizon and the ranges on it are made of the same and stand in the same light (../ground/skyline.ts). */
  skyline: 0,
  /** 1: full. 2 or 3, for a weaker laptop: layers of detail end at half or a third of the distance, and there are fewer stones. */
  coarse: 1,
  /** Where the wind goes, degrees from +x towards +z. */
  wind: 25,
  /** Metres: side of the square that is seen from above. */
  square: 256,
};

const grounds = new WeakSet<THREE.Material>();
registerLookPatch({
  id: 'ground', order: 60, named: true, uniforms: groundUniforms,
  applies: (material, _object, _record, tier) => tier === 'full' && grounds.has(material),
  patch: (shader) => THREE.ShaderChunk.common.includes('varying vec3 vEdenNightWorld;')
    && insertShaderText(shader, 'vertexShader', '#include <common>', TRACK_VERTEX_PARS) && insertShaderText(shader, 'vertexShader', '#include <begin_vertex>', TRACK_VERTEX)
    && insertShaderText(shader, 'fragmentShader', '#include <common>', GROUND_PARS)
    && insertShaderText(shader, 'fragmentShader', '#include <color_fragment>', GROUND_OWN)
    && insertShaderText(shader, 'fragmentShader', '#include <normal_fragment_maps>', GROUND_MAIN)
    && insertShaderText(shader, 'fragmentShader', '#include <lights_fragment_end>', GROUND_LIT, 'before'),
});

const farLand = new WeakSet<THREE.Material>();
registerLookPatch({ id: 'far-rock', order: 60, uniforms: rockUniforms, applies: (material) => material.name === 'look far rock', patch: rockPatch });
registerLookPatch({ id: 'far-air', order: 965, uniforms: farUniforms, applies: (material) => farLand.has(material), patch: (shader) => farAir(shader) });
registerLookPatch({ id: 'far-air-rock', order: 965, uniforms: farUniforms, applies: (material) => material.name === 'look far rock', patch: (shader) => farAir(shader, true) }); // after 'air-distance'

/** Between two looks at what stands there; how long a frame works on sand and stones, on the land, and on what they must
 *  know of the ground, before the first picture of it too. The land far off is wanted soon: what the workers have ready is put up
 *  in the frame before the page's cover goes, and what is ready later comes in softly. */
const LOOK_AGAIN_MS = 2000, WORK_MS = 1.2, FAR_MS = 2, COVERED_MS = 24, SEEN_MS = 4, SOFT_MS = 1000, NOTES_MS = 2, FIRST_MS = 6, ROCK_MS = 2.5, FIRST_ROCK_MS = 14;
let skyline: Skyline | null = null, plain: THREE.MeshStandardMaterial | null = null, refused: THREE.BufferGeometry | null = null;
type Worn = { mesh: THREE.Mesh; was: THREE.Material; now: THREE.Material };
let detail: GroundDetail | null = null, map: GroundMap | null = null, stones: GroundStones | null = null, drift: Drift | null = null, wear: THREE.MeshStandardMaterial | null = null, tail: THREE.MeshStandardMaterial | null = null;
let strewn: Strewn | null = null, breaking = false, still = new Still(), changes: Square[] = [], shown = -1, afresh = true;
/** How far the land far off has come in (-1: it isn't there), when it began to, and when the look did. */
let stood = -1, drawn = 0, began = 0, since = 0, came = '';
const smoothed = (t: number) => t * t * (3 - 2 * t);
/** For the probe: script time of the last frame, and why the last picture from above was begun. */
let took = 0, why = '';
const copies = new Map<THREE.Material, THREE.Material>(), above = new Map<THREE.Material, THREE.Material>(), pressed = new Map<THREE.Material, THREE.Material>();
let worn: Worn[] = [], lookedAt = -Infinity, standing: MapThing[] = [];
const forward = new THREE.Vector3(), sun = new THREE.Vector3();

/** What of the scene is ground, and what stands on it and keeps still: no glass, nothing soft, no body that walks. */
/** Another drawing stands in for this one (#9941: plants the page grows itself, in one mesh beside it). It still says where they stand. */
const grownBeside = (plants: readonly string[], mesh: THREE.Mesh) => !!mesh.userData.undrawn && !!mesh.parent?.children.some((o) => (o as THREE.BatchedMesh).isBatchedMesh && lookMatches(plants, (o as THREE.BatchedMesh).material as THREE.Material, o));
export function findGround(scene: THREE.Scene, of: readonly string[], plants: readonly string[]): { ground: THREE.Mesh[]; standing: MapThing[] } {
  const ground: THREE.Mesh[] = [], standing: MapThing[] = [];
  const visit = (o: THREE.Object3D) => {
    if (!o.visible || o.userData.lookGround || o.userData.lookFar || o.name === 'motion pools' || o.name.startsWith('atmosphere')) return;
    const mesh = o as THREE.InstancedMesh;
    if (mesh.isMesh && mesh.geometry.attributes.position) {
      const m = (Array.isArray(mesh.material) ? mesh.material[0] : mesh.material) as THREE.MeshStandardMaterial;
      if (lookMatches(of, m, mesh)) ground.push(mesh);
      else if (!m.transparent && m.visible && !(m as unknown as THREE.ShaderMaterial).isShaderMaterial && !(mesh as unknown as THREE.SkinnedMesh).isSkinnedMesh && !(mesh as unknown as THREE.BatchedMesh).isBatchedMesh && !o.userData.shadowProxy && m.colorWrite) standing.push({ object: mesh, plant: lookMatches(plants, m, mesh) || grownBeside(plants, mesh) });
    }
    for (const c of o.children) visit(c);
  };
  visit(scene); return { ground, standing };
}
/** Meshes by name; and what is drawn for many things of one kind, by the kind's: such a pool has a number for a name, and no thing of its own above it. */
export function named(scene: THREE.Scene, of: readonly string[]): THREE.Mesh[] {
  const out: THREE.Mesh[] = []; if (of.length) scene.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && !o.userData.lookGround && m.geometry.attributes.position && lookMatches(of, null, m)) out.push(m); });
  const pools = of.length ? scene.getObjectByName('entity-instances')?.userData.instancer as EntityInstancer | undefined : undefined;
  for (const pool of pools?.placed() ?? []) { const kind = (pool.def as { name?: string } | null)?.name; if (kind && pool.slots.size && lookMatches(of, { name: kind } as THREE.Material, null)) for (const m of pool.meshes) if (!m.userData.shadowProxy && !out.includes(m)) out.push(m); }
  return out;
}
/** `groundTint` of ../ground/surface.ts: a share of the page's own hue at the colour's own brightness. */
const tint = (c: THREE.Color, own: THREE.Color, share: number) => c.lerp(tinted.copy(own).multiplyScalar(luma(c) / Math.max(luma(own), 0.02)), share), tinted = new THREE.Color();
/** Draws the land far off over the page's picture of it with this share, 0 to 1. The share is a constant of the blending: no other
 *  shader, and so nothing to make ready. At 0 the land is drawn and not seen: the look chooses its parts of a shader at the first
 *  draw, by the blending too, so that one has to be the usual. */
export function overPicture(land: readonly THREE.Material[], picture: THREE.Object3D, share: number) {
  const whole = share >= 1, mixed = share > 0 && !whole; picture.visible = !whole; picture.renderOrder = whole ? PICTURE_ORDER : PICTURE_ORDER - 2;
  for (const m of land) {
    m.colorWrite = m.depthWrite = share > 0; m.blending = mixed ? THREE.CustomBlending : THREE.NormalBlending; m.blendSrc = mixed ? THREE.ConstantAlphaFactor : THREE.SrcAlphaFactor; m.blendDst = mixed ? THREE.OneMinusConstantAlphaFactor : THREE.OneMinusSrcAlphaFactor; m.blendAlpha = mixed ? share : 0;
    if (whole) m.needsUpdate = true; // were its shader chosen anew in between, it is looked at once more: the same one costs nothing
  }
}
/** The page draws its picture of the far land at this place in the order, just before the sky. */
const PICTURE_ORDER = 1e6 - 1, UNSEEN = 4;
/** In place of the page's picture of the far land, the land itself; or that picture given back. */
function paintSkyline(scene: THREE.Scene, on: boolean) {
  const picture = on ? scene.getObjectByName('panorama')?.getObjectByProperty('isMesh', true) as THREE.Mesh | undefined : undefined;
  if (skyline && (skyline.picture !== picture || !skyline.group.parent)) { skyline.picture.renderOrder = PICTURE_ORDER; skyline.dispose(); skyline = null; }
  if (!picture || skyline || picture.geometry === refused || !(picture.material as THREE.ShaderMaterial).uniforms?.uBase) return;
  const ranges = rangesOf(picture.geometry); if (!ranges) { refused = picture.geometry; return; }
  if (!plain) { plain = new THREE.MeshStandardMaterial({ roughness: 0.95, metalness: 0 }); plain.name = 'look ground far'; farGround(plain); grounds.add(plain); farLand.add(plain); }
  // the ground's own colour out there is that of the picture's plain
  const far = picture.geometry.attributes.far, colour = picture.geometry.attributes.color; for (let i = 0; i < far.count; i++) if (far.getZ(i) < 0) { plain.color.setRGB(colour.getX(i), colour.getY(i), colour.getZ(i)); break; }
  skyline = new Skyline(picture, ranges, plain, scene.getObjectByName('far land')?.children.find((o) => (o as THREE.Mesh).isMesh) as THREE.Mesh | undefined ?? null); stood = -1; came = ''; scene.add(skyline.group);
}
/** Towards the sun as the page has set it; null: it has not yet. */
function sunIn(scene: THREE.Scene): THREE.Vector3 | null {
  let by = lamp; if (!by) scene.traverse((o) => { const l = o as THREE.DirectionalLight; if (l.isDirectionalLight && l.castShadow && (!by || l.intensity > by.intensity)) by = l; });
  const light = lamp = by as THREE.DirectionalLight | null; return !light || light.position.x === 0 && light.position.z === 0 ? null : sun.copy(light.position).sub(light.target.position).normalize();
}
/** Behind the page's cover: the far land takes seconds to work out, and its programs want linking with the scene's. Begins once the
 *  picture, the ring of land before it and the sun are there; from then on what is ready is put up. */
function readySkyline(renderer: THREE.WebGLRenderer, scene: THREE.Scene, until: number) {
  if (!skyline) {
    const now = performance.now(); if (now - soughtAt < SEEK_MS) return; soughtAt = now;
    if (!scene.getObjectByName('panorama') || !scene.getObjectByName('far land') || !sunIn(scene)) return;
    paintSkyline(scene, true);
  }
  const towards = sunIn(scene); if (skyline && towards) { skyline.send = (t) => renderer.initTexture(t); skyline.step(towards, until, false); }
}
const SEEK_MS = 100; let soughtAt = -Infinity, lamp: THREE.DirectionalLight | null = null, behind: (() => void) | null = null;

/** Of a strip of triangles, how far across it each corner lies, -1 or 1, and the way across: the shortest side of a triangle goes from
 *  edge to edge, and its third corner is on the edge it is nearer to. Which edge is which may differ from one triangle to the next:
 *  a track is the same on both. */
export function across(position: THREE.BufferAttribute | THREE.InterleavedBufferAttribute): Float32Array {
  const out = new Float32Array(position.count * 3), far = (a: number, b: number) => Math.hypot(position.getX(a) - position.getX(b), position.getZ(a) - position.getZ(b));
  for (let i = 0; i + 2 < position.count; i += 3) {
    const [a, b, c] = ([[i, i + 1, i + 2], [i + 1, i + 2, i], [i + 2, i, i + 1]] as const).reduce((s, t) => far(t[0], t[1]) < far(s[0], s[1]) ? t : s), wide = far(a, b) || 1;
    const x = (position.getX(b) - position.getX(a)) / wide, z = (position.getZ(b) - position.getZ(a)) / wide;
    for (const [corner, side] of [[a, -1], [b, 1], [c, far(c, a) < far(c, b) ? -1 : 1]]) out.set([side, x, z], corner * 3);
  }
  return out;
}
/** The material a ground mesh wears while the look is on: its own, copied, with the hooks it had before the look. Tended ground is
 *  laid over open land, often at the very same height: it is drawn a hair nearer, or the two flicker. True: one was given it now.
 *  Then the page has to hear of it: by now it may have merged that ground, as it was, into a copy, and would go on drawing the copy.
 *  Dressed ground is not merged again: the patch 'ground' is `named` (../registry.ts). */
export function dress(meshes: readonly THREE.Mesh[], tended: readonly string[], tracks: readonly string[] = []): boolean {
  let any = false; worn = worn.filter((w) => w.mesh.parent && w.mesh.material === w.now);
  for (const mesh of meshes) {
    if (Array.isArray(mesh.material) || grounds.has(mesh.material)) continue;
    const was = mesh.material, track = lookMatches(tracks, was, mesh), over = !track && lookMatches(tended, was, mesh), made = track ? pressed : over ? above : copies; let now = made.get(was);
    if (!now) { now = was.clone(); now.name = 'look ground'; const own = compileUnderLook(was), key = keyUnderLook(was); if (own !== THREE.Material.prototype.onBeforeCompile) { now.onBeforeCompile = own; now.customProgramCacheKey = key; } if (over) { now.polygonOffset = true; now.polygonOffsetFactor = -1; now.polygonOffsetUnits = -4; } if (track) now.defines = { ...now.defines, GROUND_TRACK: '' }; grounds.add(now); made.set(was, now); }
    if (track && !mesh.geometry.attributes.lookAcross && !mesh.geometry.index) mesh.geometry.setAttribute('lookAcross', new THREE.BufferAttribute(across(mesh.geometry.attributes.position), 3));
    mesh.material = now; worn.push({ mesh, was, now }); any = true;
  }
  return any;
}
export function undress(): boolean { const any = worn.length > 0; for (const { mesh, was, now } of worn) if (mesh.material === now) mesh.material = was; for (const made of [copies, above, pressed]) { for (const m of made.values()) m.dispose(); made.clear(); } worn = []; return any; }
const newStrewn = () => { told = 0; return new Strewn(); };
/** The page's merged copies still show the old shapes: said once, when all that is there has been exchanged. */
const nobody = () => {}; let reshaped = nobody, told = 0;
function tellExchanged() { if (strewn && strewn.exchanged !== told) { told = strewn.exchanged; reshaped(); } }
function forget(scene?: THREE.Scene) {
  if (strewn) { strewn.dispose(scene); tellExchanged(); strewn = null; }
  if (skyline) skyline.picture.renderOrder = PICTURE_ORDER; skyline?.dispose(); skyline = null; refused = null; plain?.dispose(); plain = null;
  if (undress()) reshaped(); stones?.dispose(); drift?.dispose(); wear?.dispose(); tail?.dispose(); map?.dispose(); detail?.dispose();
  detail = null; map = null; stones = null; drift = null; wear = tail = null; standing = []; changes = []; still = new Still(); breaking = false; afresh = true; shown = -1; laidAt = 0; lookedAt = -Infinity; stood = -1; since = 0; came = '';
  const u = groundUniforms; u.uGroundDetail.value = u.uGroundColour.value = u.uGroundField.value = u.uGroundLand.value = u.uGroundFar.value = u.uGroundBend.value = null; u.uGroundRegion.value.w = 0;
}
/** The first pictures of the ground come seconds after the page shows the world: laid on over this time, not from one frame to the next. */
const LAID_MS = 1500; let laidAt = 0;
export const laidOn = (ms: number, atOnce: boolean) => atOnce ? 1 : THREE.MathUtils.smoothstep(ms, 0, LAID_MS);
/** How much darker it is behind a small stone than before it: what the sun gives there of all the light, and the sky still lights it. */
export const stoneShade = (direct: number, rest: number) => direct > 0 ? Math.min(0.9, direct / (direct + rest + 0.25)) : 0;
const luminance = (c: THREE.Color, k: number) => (0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b) * k;

registerLookFrame({
  id: 'ground', order: 60,
  beforeLink({ renderer, scene, record: { ground: v }, tier }) {
    if (tier !== 'full' || !v.of.length || !v.skyline) return;
    if (behind) { soughtAt = -Infinity; readySkyline(renderer, scene, performance.now() + BEHIND_MS); skyline?.linked(); } else behind = behindCard('start', (until) => readySkyline(renderer, scene, until));
    return () => { behind?.(); behind = lamp = null; soughtAt = -Infinity; forget(scene); };
  },
  start: ({ scene }) => { const unask = lookProbe('__lookGround', () => ({ maps: map?.version ?? 0, making: !!map?.busy, ms: took, why, get notes() { return map?.checked; }, far: came, farBy: farBy.value })); return () => { unask(); forget(scene); }; },
  frame(ctx: LookFrameContext) {
    const { renderer, scene, camera, record, tier, changed, light, target, shot } = ctx; reshaped = ctx.reshaped ?? nobody; // made here, it would keep this frame's scene
    const v = record.ground;
    if (tier !== 'full' || !v.of.length) { if (detail) forget(scene); return; }
    const u = groundUniforms, now = performance.now(), wind = v.wind * Math.PI / 180;
    if (detail && detail.mud !== v.mud > 0) { detail.dispose(); detail = null; }
    if (!detail) { detail = new GroundDetail(1024, Math.min(4, renderer.capabilities.getMaxAnisotropy()), v.mud > 0); detail.draw(renderer); u.uGroundDetail.value = detail.texture; }
    map ??= new GroundMap();
    if (changed) {
      u.uGroundRelief.value.set(v.ripples, v.crust, v.lumps, v.grains); u.uGroundMix.value.set(v.border, v.dust, v.lowSun, v.sand); u.uGroundDry.value.set(v.mud, v.damp, v.trodden, v.self); u.uGroundMore.value.set(v.sparkle, Math.cos(wind), Math.sin(wind), v.bedrock);
      u.uGroundCoarse.value = v.coarse; u.uGroundDust.value.set(v.dustColor); u.uGroundSand.value.set(v.sandColor); u.uGroundRock.value.set(v.rockColor); u.uGroundOwn.value.set(v.own, v.ownTended, 1, v.tendedLight); lookedAt = -Infinity; afresh = true;
    }
    sun.copy(light.sun.position).sub(light.sun.target.position).normalize(); u.uGroundSun.value.copy(sun);
    let anew = false;
    if (now - lookedAt >= LOOK_AGAIN_MS || breaking) {
      breaking = (v.rocks.length || v.instead.length || strewn) ? (strewn ??= newStrewn()).dress(named(scene, v.rocks), named(scene, v.instead), v.stoneColors, `${v.rocks}|${v.instead}`, shot ? Infinity : now + (map.version ? ROCK_MS : FIRST_ROCK_MS)) : false; if (strewn && !strewn.group.parent) scene.add(strewn.group); if (!breaking) tellExchanged(); anew = true;
      strewn?.cast(v.sunSideCasts);
      if (now - lookedAt >= LOOK_AGAIN_MS) {
        lookedAt = now; const found = findGround(scene, [...v.of, ...v.tracks], v.plants); if (dress(found.ground, v.tended, v.tracks)) reshaped(); paintSkyline(scene, v.skyline > 0);
        still.look([...found.ground, ...found.standing.map((t) => t.object)], found.ground.length, now); standing = found.standing.filter((t) => !still.restless(t.object)); changes = still.changed();
      }
    }
    strewn?.nearest(camera.position, anew);
    // the pictures from above, a piece a frame: when the camera has gone on, and when something was built, moved or taken away
    if (worn.length && !map.busy && !breaking) {
      const last = map.region, region = regionFor(camera.position, camera.getWorldDirection(forward), last ? map.height(target.x, target.z) ?? last.base : target.y, v.square, last), h = region.size / 2;
      if (region !== last || afresh || changes.some((c) => meets(c, { x0: region.x - h, z0: region.z - h, x1: region.x + h, z1: region.z + h }))) {
        why = afresh ? 'first' : region !== last ? 'on' : `changed ${changes.length}`; if (afresh) { changes = [{ x0: -Infinity, z0: -Infinity, x1: Infinity, z1: Infinity }]; map.renewFar(); } afresh = false;
        map.start(renderer, region, worn.filter((w) => !w.now.defines?.GROUND_TRACK).map((w) => ({ mesh: w.mesh, tended: lookMatches(v.tended, w.mesh.material as THREE.Material, w.mesh) })), standing, { contact: 0.3, gather: 1.25, growth: 0.95, border: v.border, wind, trodden: v.trodden > 0 }, detail.texture, changes, camera.position);
        if (!wear) { wear = new THREE.MeshStandardMaterial({ roughness: 0.95, metalness: 0 }); wear.name = 'look ground drift'; grounds.add(wear); }
        if (!drift) { drift = new Drift(wear); scene.add(drift.group); }
        drift.touch(changes); still.drew(); changes = [];
      }
    }
    map.step(shot ? Infinity : now + (map.version ? NOTES_MS : FIRST_MS));
    if (map.version !== shown) {
      shown = map.version; const r = map.region;
      if (r) { u.uGroundColour.value = map.colour.texture; u.uGroundField.value = map.field.texture; u.uGroundLand.value = map.land.texture; u.uGroundBend.value = map.bend.texture; u.uGroundRegion.value.set(r.x, r.z, 1 / r.size, u.uGroundRegion.value.w); landBase.value = r.base; laidAt ||= now; }
    }
    if (laidAt && u.uGroundRegion.value.w < 1) u.uGroundRegion.value.w = laidOn(now - laidAt, shot);
    if (map.region) { u.uGroundFar.value = map.far.texture; u.uGroundFarAt.value.copy(map.farAt); }
    strewn?.sandAt(map, wind, wear, performance.now() + WORK_MS); const until = performance.now() + WORK_MS; drift?.update(map, v.drift, camera.position, until);
    const direct = luminance(light.sun.color, light.sun.intensity) * Math.max(0, sun.y), rest = luminance(light.hemi.color, light.hemi.intensity) / (record.environment.on ? Math.max(0.05, record.environment.hemi) : 1); // where the sky's map lights the scene, the page's own sky light is turned down to a part
    if (skyline) {
      const seen = arrivalOver(); since ||= now; skyline.send = (t) => renderer.initTexture(t); skyline.step(sun, shot ? Infinity : performance.now() + (skyline.ready ? FAR_MS : seen ? SEEN_MS : COVERED_MS), seen); // the plain is there first, before the picture
      if (!skyline.ready) { stood = -1; skyline.picture.visible = true; }
      else if (stood !== 1) {
        if (stood < 0) stood = drawn = 0;
        if (++drawn <= UNSEEN) began = now; stood = !seen || shot ? 1 : Math.min(1, (now - began) / SOFT_MS); overPicture(skyline.rocks, skyline.picture, smoothed(stood));
      }
      if (skyline.done && stood === 1 && !came) came = `${Math.round(now - since)} ms after the first frame`;
      if (plain) { const s = rockUniforms, own = plain.color; tint(s.uRockDust.value.set(v.dustColor), own, v.own); tint(s.uRockSand.value.set(v.sandColor), own, v.own * 0.6); tint(s.uRockStone.value.set(v.rockColor), own, v.own); }
      readFarSky(scene, skyline.air, record.sky.kind, record.sky.drawn);
    }
    u.uGroundOwn.value.z = skyline?.plainReady ? 0 : 1;
    if (v.stones > 0) {
      if (!stones) { tail = new THREE.MeshStandardMaterial({ roughness: 0.95, metalness: 0 }); tail.name = 'look ground tail'; tail.defines = { ...tail.defines, GROUND_TAIL: '' }; grounds.add(tail); stones = new GroundStones(tail); scene.add(stones.group); }
      stones.light(sun, v.stoneShade * stoneShade(direct, rest), u.uGroundDust.value);
      stones.update(map, camera.position, v.stones / Math.max(1, v.coarse), v.stoneColors.map((c) => new THREE.Color(c)), wind, until, v.stonesNear);
    } else if (stones) { stones.dispose(); tail?.dispose(); stones = null; }
    took = performance.now() - now;
  },
});
