/** What stands near a lamp throws its shade (#10211): away from the lamp, long when the lamp stands low, softer the farther
 *  it falls and the larger the lamp is, and only as dark as that lamp's part of the light there.
 *
 *  The light volume (groups/volume.ts) adds all lamps up and is stopped by nothing. Its cells are too coarse to say where the
 *  light beside a lamp comes from, but the list of lamps it is filled from does. So each body asks that list for its three
 *  strongest lamps. A lamp counts by how much more it gives than the fourth: a body on its way from one lamp to the next lets
 *  one shade go before the other comes, and where the light comes from everywhere nothing falls.
 *
 *  A body is an upright egg of its shape, as large as what of it keeps light off (a table or a plant lets much of it through),
 *  reckoned with and not searched for on the screen. For each pair of
 *  body and lamp only the part of the picture is drawn where the shade can fall. A lamp has one of four channels, and there the
 *  darkest shade counts and not the sum: two bodies before one lamp take its light once. What different lamps lose adds up.
 *  screen-shade.ts takes the result into its own shade.
 *
 *  Bodies are all things that throw a shadow of the sun, whatever they are. One too large for an egg, a tree say, has several:
 *  its lowest metres cut into upright columns. One that goes on above that has no round top: what it throws gets fainter upwards
 *  instead, or a trunk's shade on the next trunk would end in an arch. Nothing by day or on phones. */
import * as THREE from 'three';
import { lampGives, type LampLaw, type VolumeLamp } from './light-volume.ts';
import type { LookPassContext } from './registry.ts';

/** Metres from the eye within which bodies are looked for, and how often, ms. */
const LOOK = 28, AGAIN_MS = 1500;
/** The eye went so far since the last search, metres: one more at once. */
const JUMP = 4;
/** Half the longer side and height of the largest thing one egg can stand for, and half the width of the smallest, metres. */
const WIDEST = 1.3, HIGHEST = 1.6, LEAST = 0.05;
/** Cells each way in which it is seen how much of its box a thing fills, triangles looked at, and how long a search may do that, ms. */
const GRID = 14, LOOKED = 1500, COVER_MS = 2;
/** Of a larger thing: as far up as it throws a shade, how wide its columns are, and how wide it may be itself, metres; more is a building. */
const TALL = 3, COLUMN = 1, LARGEST = 26;
/** Metres a shade reaches at most; over the last part it fades. */
export const CAST_REACH = 6;
/** Seconds in which the shade of a thing that came grows to its own. */
const COME_S = 0.5;
/** A body that moved less than this, metres, keeps the lamps it had; and so many more than allowed can be on their way out. */
const STILL = 0.03, SPARE = 16;
/** What walks or floats counts as so many times its size when places are short: without its shade it hangs in the air, and among trees one still column more or less is hardly seen. */
const ALIVE = 12;
/** Lamps a body may throw a shade from. Three often stand on one side of a tree: with two, most of the light behind it stayed. */
const LAMPS = 3;
/** A lamp that is not farther from its old place than this, metres, goes over to the new one, in about so many seconds, as its light does (groups/volume.ts). */
const SAME = 2, GOES_S = 1.5;
/** While lamps go over, a body whose shade is not in the picture asks for its own again in every so-many-th only. */
const TURNS = 8;
/** Metres from where one body stood within which another that takes its place is the same thing in another shape: a plant one comes near to is drawn finer. */
const SAME_BODY = 0.5;
/** Channels of the map. */
const CHANNELS = 4;
/** How large a lamp is whose size nobody knows: its radius, metres. */
const SMALL = 0.2;

export type CastBody = { at: THREE.Vector3; /** Half its width and height, metres. */ wide: number; high: number; /** It goes on above that. */ on: boolean; /** 0 to 1: how far its shade has come. */ here: number; /** It has moved since it was first seen: it keeps its place while it rests. */ alive: boolean;
  /** The lamps its shade comes from, kept until it moves or the lamps change, and the most that one of them would take of the light. */ lit: CastLit | null };
export type CastLit = { by: unknown; at: THREE.Vector3; pairs: CastPair[]; most: number; /** 0 to 1: how far it is among those that are drawn, and what is left of it at this distance. */ rank: number; far: number };
type Column = { at: THREE.Vector3; wide: number; high: number; on: boolean };
type Held = CastBody & { mesh: THREE.Mesh; copy: number; /** Its middle, in the mesh's own measure. */ inside: THREE.Vector3; seen: number;
  /** The middle and half the width and height it goes over to; where that middle stood when it was set. */ goal: THREE.Vector3; half: number; up: number; from: THREE.Vector3 | null; /** Its thing is no longer there: its shade fades where it was. */ gone: boolean };
/** What a batch knows of its copies; three keeps it to itself (still-things.ts reads it too). */
type Batch = THREE.BatchedMesh & { _instanceInfo: { active: boolean; visible: boolean; geometryIndex: number }[] };
const isBatch = (mesh: THREE.Object3D): mesh is Batch => (mesh as THREE.BatchedMesh).isBatchedMesh === true;
const box = new THREE.Box3(), one = new THREE.Box3(), size = new THREE.Vector3(), scale = new THREE.Vector3(), middle = new THREE.Vector3(), ball = new THREE.Sphere(), matrix = new THREE.Matrix4(), back = new THREE.Matrix4();
const placeOf = (mesh: THREE.Mesh, copy: number) => { if (copy < 0) return mesh.matrixWorld; (mesh as THREE.InstancedMesh).getMatrixAt(copy, matrix); return matrix.premultiply(mesh.matrixWorld); };
/** The thing a mesh is a part of: the page's entity, or a body that floats. */
function thingOf(mesh: THREE.Object3D): THREE.Object3D { for (let o: THREE.Object3D | null = mesh; o; o = o.parent) if (o.userData.entity !== undefined || o.userData.bodyModel !== undefined) return o; return mesh; }
/** An egg that keeps off as much light from the side as these parts do in their box: its width against the box's. A ball: 1. */
export function coverOf(parts: readonly { shape: THREE.BufferGeometry; at: THREE.Matrix4 | null }[], round: THREE.Box3): number {
  const seen = new Uint8Array(2 * GRID * GRID), corner = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()], { min, max } = round, k = (v: number, a: number, b: number) => (v - a) / Math.max(b - a, 1e-6) * GRID, cell = (v: number) => Math.min(GRID - 1, Math.max(0, Math.floor(v)));
  let all = 0; for (const { shape } of parts) all += (shape.index ?? shape.attributes.position).count / 3;
  const step = Math.max(1, Math.ceil(all / LOOKED));
  for (const { shape, at } of parts) for (let i = 0, { index, attributes: { position } } = shape, n = (index ?? position).count; i + 2 < n; i += 3 * step) {
    for (let c = 0; c < 3; c++) { const p = corner[c].fromBufferAttribute(position, index ? index.getX(i + c) : i + c); if (at) p.applyMatrix4(at); p.set(k(p.x, min.x, max.x), k(p.y, min.y, max.y), k(p.z, min.z, max.z)); }
    const [a, b, c] = corner, wide = Math.max(1, Math.ceil(Math.max(a.distanceTo(b), a.distanceTo(c), b.distanceTo(c))));
    for (let u = 0; u <= wide; u++) for (let v = 0; u + v <= wide; v++) {
      const p = u / wide, q = v / wide, y = GRID * cell(a.y + (b.y - a.y) * p + (c.y - a.y) * q);
      seen[y + cell(a.x + (b.x - a.x) * p + (c.x - a.x) * q)] = 1; seen[GRID * GRID + y + cell(a.z + (b.z - a.z) * p + (c.z - a.z) * q)] = 1;
    }
  }
  let n = 0; for (const one of seen) n += one;
  return Math.min(1.13, Math.sqrt(n / seen.length * 4 / Math.PI));
}
/** The lowest metres of a thing too large for one egg, cut into columns: where each has its middle, in the shape's own measure, and half its width and height in the world. */
export function columnsOf(shape: THREE.BufferGeometry, place: THREE.Matrix4): Column[] {
  const { index, attributes: { position } } = shape, n = (index ?? position).count, cells = new Map<number, { of: number[]; round: THREE.Box3 }>(), a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), whole = one.copy(shape.boundingBox!).applyMatrix4(place), low = whole.min.y, x0 = whole.min.x, z0 = whole.min.z;
  for (let i = 0; i + 2 < n; i += 3) {
    const ia = index ? index.getX(i) : i, ib = index ? index.getX(i + 1) : i + 1, ic = index ? index.getX(i + 2) : i + 2;
    a.fromBufferAttribute(position, ia).applyMatrix4(place); if (a.y > low + TALL) continue;
    b.fromBufferAttribute(position, ib).applyMatrix4(place); c.fromBufferAttribute(position, ic).applyMatrix4(place);
    const key = Math.floor(((a.x + b.x + c.x) / 3 - x0) / COLUMN) * 1000 + Math.floor(((a.z + b.z + c.z) / 3 - z0) / COLUMN); let cell = cells.get(key); if (!cell) cells.set(key, cell = { of: [], round: new THREE.Box3() });
    cell.of.push(ia, ib, ic); cell.round.expandByPoint(a).expandByPoint(b).expandByPoint(c);
  }
  const out: Column[] = [], home = place.clone().invert(), part = new THREE.BufferGeometry(); part.setAttribute('position', position);
  for (const { of, round } of cells.values()) {
    round.getSize(size); part.setIndex(of); const fills = coverOf([{ shape: part, at: place }], round), wide = Math.max(size.x, size.z) / 2 * fills, high = size.y / 2 * fills;
    if (wide >= LEAST && high >= LEAST) out.push({ at: round.getCenter(new THREE.Vector3()).applyMatrix4(home), wide: Math.min(wide, COLUMN), high, on: round.max.y > low + TALL });
  }
  return out;
}
const fits = (long: number, wide: number, high: number) => wide >= LEAST && long <= WIDEST && high <= HIGHEST && high >= LEAST / 2;

/** The things near the eye that throw a shade, found anew now and then, and where they are now. */
export class CastBodies {
  private readonly held = new Map<string, Held>();
  private lookedAt = -Infinity; private round = 0; private until = 0; private came: Held[] = [];
  private readonly lookedFrom = new THREE.Vector3(Infinity, 0, 0);
  /** How much each shape, or thing of several parts, keeps off: worked out once, a few in a search. */
  private readonly covers = new WeakMap<object, number>();
  /** The shapes of a batch, by its list of corners: each as a shape of its own that shares the points. */
  private readonly shapes = new WeakMap<object, Map<number, THREE.BufferGeometry>>();
  private readonly columns = new WeakMap<object, Map<string, Column[]>>();
  /** How long the last search took, ms. */
  took = 0;
  get count() { return this.held.size; }
  /** `not`: something of a lamp, which is in nobody's way. `whole`: whatever time it takes. */
  look(scene: THREE.Object3D, eye: THREE.Vector3, not: (mesh: THREE.Mesh) => boolean, now: number, whole = false): void {
    // after a jump of the eye at once: else it would see the bodies of the place it left
    if (now - this.lookedAt < AGAIN_MS && eye.distanceTo(this.lookedFrom) < JUMP) return;
    this.lookedFrom.copy(eye);
    const from = performance.now(), things = new Map<THREE.Object3D, { box: THREE.Box3; meshes: THREE.Mesh[] }>(); this.lookedAt = now; this.round++; this.until = whole ? Infinity : from + COVER_MS;
    const mark = (mesh: THREE.Mesh) => {
      if (isBatch(mesh)) { mesh._instanceInfo.forEach(({ active, visible, geometryIndex }, i) => { if (active && visible) this.keep(mesh, i, eye, this.shapeOf(mesh, geometryIndex)); }); return; }
      const { geometry: g } = mesh; if (!g.boundingBox) g.computeBoundingBox(); if (!g.boundingSphere) g.computeBoundingSphere();
      if ((mesh as THREE.InstancedMesh).isInstancedMesh) { for (let i = 0, n = (mesh as THREE.InstancedMesh).count; i < n; i++) this.keep(mesh, i, eye); return; }
      if (ball.copy(g.boundingSphere!).applyMatrix4(mesh.matrixWorld).distanceToPoint(eye) >= LOOK) return;
      const thing = thingOf(mesh); let w = things.get(thing); if (!w) things.set(thing, w = { box: new THREE.Box3(), meshes: [] });
      w.box.union(one.copy(g.boundingBox!).applyMatrix4(mesh.matrixWorld)); w.meshes.push(mesh);
    };
    const walk = (o: THREE.Object3D) => {
      if (!o.visible) return;
      const mesh = o as THREE.Mesh; if (mesh.isMesh && mesh.castShadow && mesh.geometry?.attributes.position && !mesh.userData.undrawn && !not(mesh)) mark(mesh);
      for (const c of o.children) walk(c);
    };
    walk(scene);
    // a thing of many parts is one body; of one too large for that, each part that is small enough
    for (const { box: b, meshes } of things.values()) { b.getSize(size); if (meshes.length > 1 && fits(Math.max(size.x, size.z) / 2, Math.sqrt(size.x * size.z) / 2, size.y / 2)) this.keepAll(meshes, b); else for (const m of meshes) this.keep(m, -1, eye); }
    this.goOver();
    this.took = performance.now() - from;
  }
  /** What was found in another shape takes over from what stood there; what is no longer there fades. None comes or goes at once. */
  private goOver() {
    const left = new Map<string, Held>(); for (const [key, h] of this.held) if (h.seen !== this.round) left.set(key, h);
    for (const h of left.size ? this.came : []) {
      let by = '', near = SAME_BODY; for (const [key, o] of left) { const d = o.on === h.on ? o.at.distanceTo(h.at) : near; if (d < near) { near = d; by = key; } }
      const o = left.get(by); if (!o) continue; left.delete(by); this.held.delete(by);
      h.inside.copy(o.at).applyMatrix4(back.copy(placeOf(h.mesh, h.copy)).invert()); h.at.copy(o.at); h.wide = o.wide; h.high = o.high; h.here = o.here; h.alive = o.alive; h.lit = o.lit;
    }
    for (const h of left.values()) h.gone = true;
    this.came.length = 0;
  }
  private shapeOf(mesh: Batch, which: number): THREE.BufferGeometry {
    const { index, attributes: { position } } = mesh.geometry; let known = this.shapes.get(index ?? position); if (!known) this.shapes.set(index ?? position, known = new Map());
    let g = known.get(which); if (g) return g;
    const { start, count } = mesh.getGeometryRangeAt(which)!; g = new THREE.BufferGeometry(); g.setAttribute('position', position);
    if (index) g.setIndex(new THREE.BufferAttribute(index.array.subarray(start, start + count), 1)); else { const own = new Uint32Array(count); for (let i = 0; i < count; i++) own[i] = start + i; g.setIndex(new THREE.BufferAttribute(own, 1)); }
    g.boundingBox = mesh.getBoundingBoxAt(which, new THREE.Box3()); g.boundingSphere = mesh.getBoundingSphereAt(which, new THREE.Sphere()); known.set(which, g); return g;
  }
  /** Until there was time for it a thing counts as a ball; then it goes over to its own size. */
  private cover(of: object, look: () => number) { let c = this.covers.get(of); if (c === undefined) { if (performance.now() > this.until) return 1; this.covers.set(of, c = look()); } return c; }
  private keep(mesh: THREE.Mesh, copy: number, eye: THREE.Vector3, shape = mesh.geometry) {
    const place = placeOf(mesh, copy), own = shape.boundingBox!; if (copy >= 0 && ball.copy(shape.boundingSphere!).applyMatrix4(place).distanceToPoint(eye) >= LOOK) return;
    box.copy(own).applyMatrix4(place).getSize(size); const high = size.y / 2; if (!(high > 0)) return;
    // turned about its height a box is no wider for it: its own sides say what it holds, and so how wide it is
    let wide = Math.sqrt(size.x * size.z) / 2, long = Math.max(size.x, size.z) / 2; own.getSize(size).multiply(scale.setFromMatrixScale(place)); wide = Math.min(wide, Math.sqrt(size.x * size.y * size.z / (8 * high))); long = Math.min(long, Math.max(size.x, size.y, size.z) / 2);
    if (fits(long, wide, high)) { const fills = this.cover(shape, () => coverOf([{ shape, at: null }], own)); this.one(`${mesh.id}:${copy}:${shape.id}`, mesh, copy, own.getCenter(middle), wide * fills, high * fills); }
    else if (wide >= LEAST && long <= LARGEST / 2) this.cut(mesh, copy, place, shape);
  }
  /** The parts of one thing, and the box round all of them. */
  private keepAll(parts: readonly THREE.Mesh[], round: THREE.Box3) {
    const [mesh] = parts, fills = this.cover(thingOf(mesh), () => coverOf(parts.map((m) => ({ shape: m.geometry, at: m.matrixWorld })), round)); round.getSize(size);
    this.one(`${mesh.id}:-1`, mesh, -1, round.getCenter(middle).applyMatrix4(back.copy(mesh.matrixWorld).invert()), Math.sqrt(size.x * size.z) / 2 * fills, size.y / 2 * fills);
  }
  /** A large thing's columns: worked out once for a shape and size, one in a search. */
  private cut(mesh: THREE.Mesh, copy: number, place: THREE.Matrix4, shape: THREE.BufferGeometry) {
    let known = this.columns.get(shape); if (!known) this.columns.set(shape, known = new Map());
    const large = scale.setFromMatrixScale(place).toArray().map((v) => v.toPrecision(2)).join(); let all = known.get(large);
    if (!all) { if (performance.now() > this.until) return; known.set(large, all = columnsOf(shape, place.clone())); }
    all.forEach(({ at, wide, high, on }, i) => this.one(`${mesh.id}:${copy}:${shape.id}:${i}`, mesh, copy, at, wide, high, on));
  }
  /** `middle`: in the mesh's own measure. */
  private one(key: string, mesh: THREE.Mesh, copy: number, middle: THREE.Vector3, wide: number, high: number, on = false) {
    let h = this.held.get(key);
    if (!h) { this.held.set(key, h = { mesh, copy, inside: middle.clone(), goal: middle.clone(), at: middle.clone().applyMatrix4(placeOf(mesh, copy)), from: null, wide, high, on, here: 0, alive: false, seen: 0, half: 0, up: 0, lit: null, gone: false }); this.came.push(h); }
    if (!h.goal.equals(middle)) { h.goal.copy(middle); h.from = null; }
    h.half = wide; h.up = high; h.on = on; h.seen = this.round; h.gone = false;
  }
  /** Where they are in this frame. */
  now(dt: number): Iterable<CastBody> {
    const near = 1 - Math.exp(-dt / COME_S);
    for (const [key, h] of this.held) {
      if (h.gone ||= isBatch(h.mesh) && !h.mesh._instanceInfo[h.copy]?.active) { h.here -= dt / COME_S; if (!(h.here > 0)) this.held.delete(key); continue; }
      const place = placeOf(h.mesh, h.copy); middle.copy(h.goal).applyMatrix4(place);
      if (h.from) h.alive ||= h.from.distanceToSquared(middle) > STILL ** 2; else h.from = middle.clone();
      h.at.copy(h.inside.lerp(h.goal, near)).applyMatrix4(place); h.here = Math.min(1, h.here + dt / COME_S); h.wide += (h.half - h.wide) * near; h.high += (h.up - h.high) * near;
    }
    return this.held.values();
  }
}

/** One of four channels for each lamp, so that two lamps near each other have different ones. `kept`: those that have one already: given
 *  another, two shades that lie across each other would all at once count as one. */
export function lampChannels(lamps: readonly { x: number; y: number; z: number }[], kept: readonly (number | undefined)[] = []): number[] {
  const out = lamps.map((_, i) => kept[i] ?? -1);
  for (const [i, l] of lamps.entries()) {
    if (out[i] >= 0) continue; const near = new Array<number>(CHANNELS).fill(0);
    for (const [k, o] of lamps.entries()) if (out[k] >= 0) near[out[k]] += 1 / ((l.x - o.x) ** 2 + (l.y - o.y) ** 2 + (l.z - o.z) ** 2 + 0.01) ** 2;
    out[i] = near.indexOf(Math.min(...near));
  }
  return out;
}

const smooth = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
export type CastPair = { lamp: number; /** 0 to 1. */ much: number; /** This lamp's part of all the light there, 0 to 1. */ part: number };
const strongest = new Int32Array(LAMPS + 1), gives = new Float64Array(LAMPS + 1);
/** The lamps a body's shade comes from, by the volume's own law, and how much of each. `wide`: half the body's width. */
export function lampsFor(at: { x: number; y: number; z: number }, wide: number, lamps: readonly VolumeLamp[], law: LampLaw, out: CastPair[] = []): CastPair[] {
  let sum = 0; out.length = 0; strongest.fill(-1); gives.fill(0);
  for (let i = 0; i < lamps.length; i++) {
    const l = lamps[i], s = lampGives(law, l.weight, (l.x - at.x) ** 2 + (l.y - at.y) ** 2 + (l.z - at.z) ** 2); if (!(s > 0)) continue; sum += s;
    if (!(s > gives[LAMPS])) continue;
    let k = LAMPS; while (k > 0 && s > gives[k - 1]) { gives[k] = gives[k - 1]; strongest[k] = strongest[k - 1]; k--; } gives[k] = s; strongest[k] = i;
  }
  for (let k = 0; k < LAMPS && strongest[k] >= 0; k++) {
    const i = strongest[k], s = gives[k], l = lamps[i], d = Math.hypot(l.x - at.x, l.y - at.y, l.z - at.z), own = l.radius ?? SMALL;
    // none from a lamp it stands in, none from one well below it, whose shade goes up, and none that nobody would see
    const much = (1 - gives[LAMPS] / s) * smooth(0.03, 0.08, s / sum) * smooth(own, own + 0.5 * wide + 0.05, d) * (1 - smooth(0.1, 0.35, (at.y - l.y) / Math.max(d, 1e-3)));
    if (much > 0.01) out.push({ lamp: i, much, part: s / sum });
  }
  return out;
}

const cut = new THREE.Vector4(), corners = Array.from({ length: 16 }, () => new THREE.Vector4());
/** The part of the picture (left, low, right, high, each -1 to 1) that balls at `a` and `b` and all between them can cover;
 *  false: none of it. */
export function castRect(a: THREE.Vector3, ra: number, b: THREE.Vector3, rb: number, toScreen: THREE.Matrix4, out: THREE.Vector4): boolean {
  const near = 0.05; let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity, before = 0;
  const add = (x: number, y: number, w: number) => { x0 = Math.min(x0, x / w); y0 = Math.min(y0, y / w); x1 = Math.max(x1, x / w); y1 = Math.max(y1, y / w); };
  for (let i = 0; i < 16; i++) {
    const c = i < 8 ? a : b, r = i < 8 ? ra : rb, p = corners[i].set(c.x + (i & 1 ? r : -r), c.y + (i & 2 ? r : -r), c.z + (i & 4 ? r : -r), 1).applyMatrix4(toScreen);
    if (p.w > near) { before++; add(p.x, p.y, p.w); }
  }
  if (!before) return false;
  // what goes past the eye is cut where it does
  if (before < 16) for (const p of corners) if (p.w > near) for (const q of corners) if (q.w <= near) { cut.lerpVectors(p, q, (p.w - near) / (p.w - q.w)); add(cut.x, cut.y, near); }
  out.set(Math.max(-1, x0), Math.max(-1, y0), Math.min(1, x1), Math.min(1, y1));
  return out.x < out.z && out.y < out.w;
}

const VERT = /* glsl */`
attribute vec4 aRect, aBall, aLamp, aMore, aTo;
flat varying vec4 vBall, vLamp, vMore, vTo; varying vec2 vUv;
void main() { vBall = aBall; vLamp = aLamp; vMore = aMore; vTo = aTo; vec2 at = mix( aRect.xy, aRect.zw, position.xy ); vUv = at * 0.5 + 0.5; gl_Position = vec4( at, 0.0, 1.0 ); }`;
/** Behind the text that knows the small maps (CELLS in screen-shade.ts). */
const FRAG = /* glsl */`
// the body's middle and half its width; the lamp and its weight; width for height (below 0: it goes on above), the lamp's radius, how far the shade goes, how much; the channel
flat varying vec4 vBall, vLamp, vMore, vTo;
uniform sampler2D tSide; uniform sampler3D uVolume;
uniform vec3 uVolumeMin, uVolumeSize, uVolumePush, uVolumeLight, uLampFalls[ 2 ]; uniform float uLampLimit; // how a lamp's light falls off, in up to two parts: strength, metres it reaches, how blunt
void main() {
	ivec2 cell = ivec2( gl_FragCoord.xy ); float away = shadeAway( cell ); gl_FragColor = vec4( 0.0 ); if ( away > 1e5 ) return;
	// measured in half widths of the body, and squeezed until it is as high as it is wide
	vec3 here = lookWorld( shadeAt( cell, away ) ), v = vLamp.xyz - here, own = vec3( 1.0, abs( vMore.x ), 1.0 ) / vBall.w, to = v * own, q = ( here - vBall.xyz ) * own;
	float t = - dot( q, to ) / dot( to, to ), faint = 1.0;
	if ( vMore.x < 0.0 && q.y + to.y * t > 0.0 ) { t = - dot( q.xz, to.xz ) / max( dot( to.xz, to.xz ), 1e-6 ); faint = 1.0 - smoothstep( 0.0, 1.0, q.y + to.y * t ); q.y = - to.y * t; } // past its upper half: only how far to the side
	if ( t <= 0.0 || t >= 1.0 || faint <= 0.0 ) return; // the body is behind the point, or behind the lamp
	float d = length( v ), gone = t * d; if ( gone > vMore.z ) return;
	float w = max( vMore.y * t, 1.5 * away * shadeTexel() ) / vBall.w, past = length( q + to * t ); if ( past >= 1.0 + w ) return;
	float hidden = ( 1.0 - smoothstep( abs( 1.0 - w ), 1.0 + w, past ) ) * min( 1.0, 1.0 / ( w * w ) );
	hidden *= faint * smoothstep( 0.0, 0.4, t * length( to ) ) * ( 1.0 - smoothstep( 0.6, 1.0, gone / vMore.z ) ); // not on the body's own bright side
	vec3 side = mat3( uLookToWorld ) * texelFetch( tSide, cell, 0 ).xyz, p = ( here + side * uVolumePush - uVolumeMin ) / uVolumeSize;
	if ( any( notEqual( p, clamp( p, 0.0, 1.0 ) ) ) ) return;
	// this lamp's part of the light the volume gives here, by the law it is filled with
	vec4 all = textureLod( uVolume, p, 0.0 ); float lit = max( 0.0, 0.25 * all.w + 0.5 * dot( all.xyz, side ) ), its = 0.0;
	for ( int i = 0; i < 2; i ++ ) { float left = max( 0.0, 1.0 - d * d / ( uLampFalls[ i ].y * uLampFalls[ i ].y ) ); its += uLampFalls[ i ].x * left * left / ( d * d + uLampFalls[ i ].z * uLampFalls[ i ].z ); }
	its *= vLamp.w * max( 0.0, 0.25 + 0.5 * dot( v, side ) / d ) * max( 0.0, 1.0 - all.w / uLampLimit );
	float share = min( 1.0, its / max( lit, 1e-5 ) ); lit *= max( uVolumeLight.r, max( uVolumeLight.g, uVolumeLight.b ) );
	gl_FragColor = vTo * ( vMore.w * hidden * share * lit / ( lit + ELSEWHERE ) );
}`;

/** The map of it: in each channel the share of the soft light that is taken, 0 to 1. */
export class LampCast {
  readonly bodies = new CastBodies();
  /** Of the last frame: bodies that throw a shade, and shades drawn. */
  readonly stats = { bodies: 0, shades: 0 };
  private readonly scene = new THREE.Scene(); private readonly eye = new THREE.Camera(); private readonly material: THREE.ShaderMaterial; private readonly mesh: THREE.Mesh;
  private geometry = new THREE.InstancedBufferGeometry(); private room = 0; private parts: THREE.InstancedBufferAttribute[] = [];
  private lamps: VolumeLamp[] = []; private goals: VolumeLamp[] = []; private list: readonly VolumeLamp[] | null = null; private going = 0; private turn = 0; private channels: number[] = [];
  private readonly falls = { value: [new THREE.Vector3(0, 1, 1), new THREE.Vector3(0, 1, 1)] }; private readonly limit = { value: 1 };
  private readonly near: { body: CastBody; lit: CastLit; score: number }[] = [];
  private readonly toScreen = new THREE.Matrix4(); private readonly end = new THREE.Vector3(); private readonly ahead = new THREE.Vector3(); private readonly rect = new THREE.Vector4(); private readonly was = new THREE.Color();
  /** `text`: what the fragment shader builds on. */
  constructor(text: string, uniforms: Record<string, THREE.IUniform>) {
    this.material = new THREE.ShaderMaterial({ vertexShader: VERT, fragmentShader: text + FRAG, uniforms: { ...uniforms, uLampFalls: this.falls, uLampLimit: this.limit }, depthTest: false, depthWrite: false, toneMapped: false,
      blending: THREE.CustomBlending, blendEquation: THREE.MaxEquation, blendSrc: THREE.OneFactor, blendDst: THREE.OneFactor });
    this.mesh = new THREE.Mesh(this.geometry, this.material); this.mesh.frustumCulled = false; this.scene.add(this.mesh);
  }
  private space(n: number) {
    if (this.room >= n) return;
    this.geometry.dispose(); const g = this.mesh.geometry = this.geometry = new THREE.InstancedBufferGeometry(); this.room = n;
    g.setAttribute('position', new THREE.Float32BufferAttribute([0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 1, 0], 3));
    this.parts = ['aRect', 'aBall', 'aLamp', 'aMore', 'aTo'].map((name) => { const a = new THREE.InstancedBufferAttribute(new Float32Array(4 * n), 4); a.setUsage(THREE.DynamicDrawUsage); g.setAttribute(name, a); return a; });
  }
  /** Where the lamps are for the shades. One that was moved goes over, and its shades turn with it; one that is new comes up from
   *  nothing, and one that is gone fades before it is dropped. */
  private follow(list: readonly VolumeLamp[], ease: number) {
    if (list !== this.list) {
      const place = (l: VolumeLamp) => `${l.x} ${l.y} ${l.z}`, was = this.lamps, old = this.goals, first = this.list === null, free = new Set(old.keys()), at = new Map<string, number[]>();
      old.forEach((l, i) => { const k = place(l), all = at.get(k); if (all) all.push(i); else at.set(k, [i]); });
      const from = list.map((l) => { const i = at.get(place(l))?.shift() ?? -1; free.delete(i); return i; });   // nearly all stand where they stood
      list.forEach((l, i) => { if (from[i] >= 0) return; let near = SAME; for (const k of free) { const o = old[k], d = Math.hypot(o.x - l.x, o.y - l.y, o.z - l.z); if (o.weight > 0 && d < near) { near = d; from[i] = k; } } free.delete(from[i]); });
      const going = [...free].filter((i) => was[i].weight > 0.005); from.push(...going);
      this.list = list; this.goals = [...list, ...going.map((i) => ({ ...old[i], weight: 0 }))]; this.going = TURNS;
      this.lamps = this.goals.map((l, i) => { const o = was[from[i]]; return o ? { ...l, x: o.x, y: o.y, z: o.z, weight: o.weight } : { ...l, weight: first ? l.weight : 0 }; });
      this.channels = lampChannels(this.goals, from.map((i) => this.channels[i]));
    }
    if (!this.going) return;
    this.going--; this.turn = (this.turn + 1) % TURNS;
    this.lamps.forEach((l, i) => { const g = this.goals[i], far = Math.abs(g.x - l.x) + Math.abs(g.y - l.y) + Math.abs(g.z - l.z) + Math.abs(g.weight - l.weight), by = far < 0.005 ? 1 : ease; if (by < 1) this.going = TURNS; l.x += (g.x - l.x) * by; l.y += (g.y - l.y) * by; l.z += (g.z - l.z) * by; l.weight += (g.weight - l.weight) * by; });
  }
  /** Works out this frame's shades and says how many. `most`: bodies at once, those that would throw most shade into the picture. */
  plan({ camera, dt, shot, groundHeight }: Pick<LookPassContext, 'camera' | 'dt' | 'shot' | 'groundHeight'>, all: readonly VolumeLamp[], law: LampLaw, most: number): number {
    const step = shot ? Infinity : dt, ease = 1 - Math.exp(-step / COME_S); this.follow(all, 1 - Math.exp(-step / GOES_S)); const { lamps, going, turn } = this;
    this.space(LAMPS * (most + SPARE)); this.limit.value = law.limit; this.falls.value.forEach((v, i) => { const f = law.falls[i]; if (f) v.set(f.strength, f.reach, f.soft); else v.set(0, 1, 1); }); this.toScreen.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse);
    const { near, rect, end } = this, [rects, balls, from, more, to] = this.parts, eye = camera.position; near.length = 0; let n = 0, bodies = 0;
    const ahead = camera.getWorldDirection(this.ahead), P = camera.projectionMatrix.elements, corner = 1 / Math.hypot(1, 1 / P[0], 1 / P[5]); // how far from straight ahead the corners of the picture are, as a cosine
    let asks = 0;
    for (const body of this.bodies.now(step)) {
      const d = body.at.distanceTo(eye), lit = body.lit ??= { by: null, at: new THREE.Vector3(), pairs: [], most: 0, rank: shot ? 1 : 0, far: 0 };
      const went = lit.at.distanceToSquared(body.at) > STILL ** 2; if (lit.by !== lamps || went || going && (shot || lit.rank > 0 || asks++ % TURNS === turn)) { lit.by = lamps; lit.at.copy(body.at); lampsFor(body.at, body.wide, lamps, law, lit.pairs); lit.most = 0; for (const p of lit.pairs) lit.most = Math.max(lit.most, p.much * p.part); }
      lit.far = 1 - smooth(0.75 * LOOK, LOOK, d - body.wide);
      // beside the picture and behind the eye it takes nobody's place, unless its shade can reach in
      const turned = smooth(corner - 0.5, corner - 0.1, this.end.subVectors(body.at, eye).dot(ahead) / Math.max(d, 1e-3)), seen = turned + (1 - turned) * (1 - smooth(CAST_REACH, 1.5 * CAST_REACH, d));
      // how much shade it would throw into the picture: how large it looks, by how much of the light it takes; one that has just come counts little
      near.push({ body, lit, score: Math.max(body.wide, body.high) / Math.max(d, 1) * (body.alive ? ALIVE : 1) * lit.most * seen * body.here * lit.far });
    }
    near.sort((a, b) => b.score - a.score);
    // the shade of the last ones has run out where the first stands that is left out, and goes there in time: none comes or goes at once
    const out = near[most]?.score ?? 0; let k = 0;
    for (const { body: { at, wide, high, on, here }, lit, score } of near) {
      const goal = k++ < most && score > out ? out > 0 ? smooth(1, 1.3, score / out) : 1 : 0; lit.rank += (goal - lit.rank) * ease; if (goal === 0 && lit.rank < 0.02) lit.rank = 0;
      if (!(lit.rank > 0) || !(score > 0) || n > LAMPS * (most + SPARE - 1)) continue;
      const rank = lit.rank * lit.far, large = Math.max(wide, high), before = n;
      for (const { lamp, much } of lit.pairs) {
        const l = lamps[lamp], own = l.radius ?? SMALL, d = Math.hypot(at.x - l.x, at.y - l.y, at.z - l.z), down = (l.y - at.y) / d;
        // as far as the ground and a little more, for it may fall away
        const over = Math.max(high, at.y - (groundHeight(at.x, at.z) ?? at.y - high)), long = Math.min(CAST_REACH, down > 0.02 ? 1.3 * over / down + high + 1 : CAST_REACH);
        end.set(at.x - l.x, at.y - l.y, at.z - l.z).multiplyScalar(long / d).add(at);
        if (!castRect(at, large, end, large + (large + own) * long / d, this.toScreen, rect)) continue;
        const c = this.channels[lamp]; rects.setXYZW(n, rect.x, rect.y, rect.z, rect.w); balls.setXYZW(n, at.x, at.y, at.z, wide); from.setXYZW(n, l.x, l.y, l.z, l.weight);
        more.setXYZW(n, (on ? -wide : wide) / high, own, long, much * here * rank); to.setXYZW(n, +(c === 0), +(c === 1), +(c === 2), +(c === 3)); n++;
      }
      if (n > before) bodies++;
    }
    for (const a of this.parts) a.needsUpdate = true;
    this.geometry.instanceCount = n; this.stats.bodies = bodies; this.stats.shades = n; return n;
  }
  draw(renderer: THREE.WebGLRenderer, to: THREE.WebGLRenderTarget) {
    const { was } = this, alpha = renderer.getClearAlpha(), auto = renderer.autoClear; renderer.getClearColor(was);
    renderer.setRenderTarget(to); renderer.setClearColor(0x000000, 0); renderer.autoClear = true;
    try { renderer.render(this.scene, this.eye); } finally { renderer.setClearColor(was, alpha); renderer.autoClear = auto; }
  }
  dispose() { this.geometry.dispose(); this.material.dispose(); }
}
