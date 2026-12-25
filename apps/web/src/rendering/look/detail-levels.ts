/** Levels of detail of an uploaded asset, each a file of its own, drawn by how large its triangles are on screen (#9606).
 *
 *  Give an asset its levels:
 *   1. Export every level as a GLB in the coordinates of the file the world places (same origin, axes and units; its nodes
 *      may differ). Keep one mesh per material: a level's meshes are not merged for it.
 *   2. Put each file where the page can fetch it: a stored asset, or an address that other pages may read (CORS). The world
 *      itself need not name it. An ordinary upload takes at most 80,000 triangles and 3 MB, and strips a file's `extras`:
 *      that is why the levels are named here and not in the file.
 *   3. Name them, finer and coarser in any order, in the world's look record (worlds.ts), by a pattern of the asset's
 *      material, mesh, thing or entity (groups/subjects.ts):
 *        detail: { levels: [{ of: 'dome-clay', levels: [{ file: '<sha or address>', triangles: 600000 }] }] }
 *  A level's mesh that has no maps and no vertex colours wears the placed file's material of the same name; any other
 *  keeps its own, with its maps fitted as every model's are: 1024 px for colour, 512 for the rest (gen-mesh/texture-budget.ts).
 *
 *  Which level: the coarsest whose usual triangle edge covers at most `edgePx` CSS pixels at the nearest part of the asset.
 *  The placed file's edge is measured, a level's follows from its triangle count. "Nearest part" is the distance to the
 *  cells of a coarse grid its triangles touch, not to its centre: a large hollow thing is near when one wall of it is.
 *
 *  What does not change: picking, camera and cover rays meet the placed file's triangles whatever is drawn, and the
 *  world's physical shape is the engine's own. The placed file throws the shadow too, whatever is drawn: a kept sun shadow
 *  stays as it is when the level changes, however often that is while somebody walks. So place the level whose shadow is
 *  good enough from near by, or mark the one that is (`shadow`). Panes throw none.
 *
 *  A level is fetched after the first picture, one at a time, decoded in a worker, given to the GPU a buffer a frame,
 *  linked in the background, and only then drawn. The whole asset switches at once: to have only its near part fine, upload
 *  it in parts, each an asset with its own levels. An asset placed twice shares one instanced draw and keeps its own file. */
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { clone as cloneSkinned } from 'three/addons/utils/SkeletonUtils.js';
import { transformPoints } from '../../gen-mesh/fast-geometry.ts';
import { arrivalGate } from '../../gen-mesh/lazy-assets.ts';
import { drawnInstead, levelSource, placedModels, placedVersion, type PlacedModel } from '../../gen-mesh/placed-models.ts';
import { shadowOf, trackShadowProxies } from '../../gen-mesh/shadow-proxy.ts';
import { compileObject } from '../../gen-mesh/texture-budget.ts';
import { lookMatches } from './groups/subjects.ts';
import { lookProbe, type LookFrame, type LookFrameContext } from './registry.ts';

/** `file`: a stored asset's sha, or an address. `edge`: its usual triangle edge, in the file's units, where that is known. */
export type LevelFile = { file: string; triangles: number; edge?: number;
  /** Once it is there, it throws the asset's shadow in the placed file's stead, at every level, for good. */ shadow?: true };
export type AssetLevels = { of: string; levels: readonly LevelFile[] };
type Rule = { edgePx: number; hysteresis: number };

/** The level to draw: `edges` are the levels' triangle edges in pixels, finest first. */
export function pickLevel(edges: readonly number[], current: number, { edgePx, hysteresis }: Rule): number {
  let pick = 0;
  for (let i = edges.length - 1; i > 0; i--) if (edges[i] <= (i > current ? edgePx * (1 - hysteresis) : edgePx)) { pick = i; break; }
  return pick;
}

/** Pixels of a length of one, seen from a distance of one. */
export const pixelsAtOne = (renderer: THREE.WebGLRenderer, camera: THREE.PerspectiveCamera) => renderer.domElement.clientHeight / (2 * Math.tan(camera.fov * Math.PI / 360)) * (camera.zoom || 1);

const CELLS = 32, SAMPLES = 4000;
export type AssetShape = { triangles: number; edge: number; cell: number; boxes: Float32Array };
/** A model in its own coordinates: its triangle count, its usual (median) triangle edge, and the grid cells its triangles touch. */
export function measureShape(model: THREE.Object3D): AssetShape {
  const parts: { p: Float32Array; index: ArrayLike<number> | null; n: number }[] = [], box = new THREE.Box3(), v = new THREE.Vector3();
  model.updateMatrixWorld(true);
  const inverse = new THREE.Matrix4().copy(model.matrixWorld).invert(), m = new THREE.Matrix4();
  model.traverse((o) => {
    const mesh = o as THREE.Mesh; if (!mesh.isMesh || mesh.userData.shadowProxy) return;
    const position = mesh.geometry.attributes.position as THREE.BufferAttribute, index = mesh.geometry.index, p = new Float32Array(position.count * 3);
    m.multiplyMatrices(inverse, mesh.matrixWorld);
    if (!transformPoints(position, m, p, 0)) return;
    parts.push({ p, index: index?.array ?? null, n: Math.floor((index?.count ?? position.count) / 3) });
    for (let i = 0; i < p.length; i += 3) box.expandByPoint(v.set(p[i], p[i + 1], p[i + 2]));
  });
  const triangles = parts.reduce((n, x) => n + x.n, 0), size = box.isEmpty() ? new THREE.Vector3() : box.getSize(new THREE.Vector3());
  const cell = Math.max(size.x, size.y, size.z) / CELLS || 1, nx = Math.floor(size.x / cell) + 1, ny = Math.floor(size.y / cell) + 1, nz = Math.floor(size.z / cell) + 1;
  const touched = new Uint8Array(nx * ny * nz), edges: number[] = [], every = Math.max(1, Math.floor(triangles / SAMPLES));
  let seen = 0;
  for (const { p, index, n } of parts) for (let t = 0; t < n; t++) {
    const a = (index ? index[t * 3] : t * 3) * 3, b = (index ? index[t * 3 + 1] : t * 3 + 1) * 3, c = (index ? index[t * 3 + 2] : t * 3 + 2) * 3;
    if (seen++ % every === 0) edges.push(Math.hypot(p[a] - p[b], p[a + 1] - p[b + 1], p[a + 2] - p[b + 2]), Math.hypot(p[b] - p[c], p[b + 1] - p[c + 1], p[b + 2] - p[c + 2]), Math.hypot(p[c] - p[a], p[c + 1] - p[a + 1], p[c + 2] - p[a + 2]));
    const x1 = Math.floor((Math.max(p[a], p[b], p[c]) - box.min.x) / cell), y1 = Math.floor((Math.max(p[a + 1], p[b + 1], p[c + 1]) - box.min.y) / cell), z1 = Math.floor((Math.max(p[a + 2], p[b + 2], p[c + 2]) - box.min.z) / cell);
    for (let x = Math.floor((Math.min(p[a], p[b], p[c]) - box.min.x) / cell); x <= x1; x++) for (let y = Math.floor((Math.min(p[a + 1], p[b + 1], p[c + 1]) - box.min.y) / cell); y <= y1; y++) for (let z = Math.floor((Math.min(p[a + 2], p[b + 2], p[c + 2]) - box.min.z) / cell); z <= z1; z++) touched[(x * ny + y) * nz + z] = 1;
  }
  const boxes = new Float32Array(touched.reduce((n, x) => n + x, 0) * 3); let o = 0;
  for (let x = 0; x < nx; x++) for (let y = 0; y < ny; y++) for (let z = 0; z < nz; z++) if (touched[(x * ny + y) * nz + z]) { boxes[o++] = box.min.x + x * cell; boxes[o++] = box.min.y + y * cell; boxes[o++] = box.min.z + z * cell; }
  return { triangles, edge: edges.sort((x, y) => x - y)[edges.length >> 1] ?? 0, cell, boxes };
}
/** Distance from a point to the nearest touched cell, in the model's units; 0 inside one. */
export function distanceTo({ boxes, cell }: AssetShape, { x, y, z }: { x: number; y: number; z: number }): number {
  let best = Infinity;
  for (let i = 0; i < boxes.length; i += 3) {
    const dx = Math.max(boxes[i] - x, 0, x - boxes[i] - cell), dy = Math.max(boxes[i + 1] - y, 0, y - boxes[i + 1] - cell), dz = Math.max(boxes[i + 2] - z, 0, z - boxes[i + 2] - cell), d = dx * dx + dy * dy + dz * dz;
    if (d < best) best = d;
  }
  return Math.sqrt(best);
}

type Level = LevelFile & { edge: number; object: THREE.Object3D | null; state: 'waiting' | 'coming' | 'ready' | 'failed' };
/** One asset with levels, finest first. It outlives the look being switched off, so switching back on loads nothing again. */
type Subject = { placed: PlacedModel; shape: AssetShape; own: number; levels: Level[]; drawn: number; distance: number; /** Gives the placed file its shadow back; null: it has it. */ giveBack: (() => void) | null; /** Has a level throw the shadow. */ throwBy: ((level: Level) => void) | null; thrower: Level | null };
/** Buffers handed to the GPU in one frame, at least one buffer whatever its size. */
const FEED_BYTES = 3e6, FEED_TURNS = 16;
/** Frames the look has drawn, past the arrival card, before anything is fetched. */
const FIRST_FRAMES = 60;

export const eachMesh = (root: THREE.Object3D, f: (m: THREE.Mesh) => void) => root.traverse((o) => { if ((o as THREE.Mesh).isMesh && !o.userData.shadowProxy) f(o as THREE.Mesh); });
const materialsOf = (m: THREE.Mesh) => (Array.isArray(m.material) ? m.material : [m.material]) as THREE.MeshStandardMaterial[];

function declared(p: PlacedModel, record: readonly AssetLevels[]): readonly LevelFile[] {
  if (p.levels) return p.levels.files;
  let found: AssetLevels | undefined;
  if (record.length) eachMesh(p.model, (m) => { found ??= record.find((r) => materialsOf(m).some((x) => lookMatches([r.of], x, m))); });
  return found?.levels ?? [];
}
/** Draws one level in the asset's place. Its thing is told that nothing else changed (`takesPlace`), or it would be let go and
 *  held again, and with it all still things' shadow drawn anew (WorldEntityLayer.freeze). */
function draw(s: Subject, index: number) {
  if (index === s.drawn) return;
  const { object, model } = s.placed;
  (s.levels[s.drawn].object ?? model).removeFromParent();
  s.drawn = index;
  const next = s.levels[index].object ?? model;
  next.userData.takesPlace = true; object.add(next); delete next.userData.takesPlace; next.updateWorldMatrix(true, true);
}
/** From now on the placed file's shadow hangs beside what is drawn, for the shadow pass alone, and no level throws one. The
 *  thing is told, by three's own event that a child came. */
function hold(s: Subject) {
  const { object, model } = s.placed, beside = new THREE.Group(), inverse = new THREE.Matrix4(), own = model.children.filter((o) => o.userData.shadowProxy), quiet: THREE.Mesh[] = [];
  beside.name = 'shadow of the placed file'; beside.position.copy(model.position); beside.quaternion.copy(model.quaternion); beside.scale.copy(model.scale);
  model.updateWorldMatrix(true, true); inverse.copy(model.matrixWorld).invert();
  eachMesh(model, (m) => {
    if (!m.castShadow) return;
    m.castShadow = false; m.userData.shadowProxied = true; quiet.push(m);
    if (!m.geometry.attributes._pane) beside.add(shadowOf(m, inverse.clone().multiply(m.matrixWorld)));
  });
  s.throwBy = (level) => {
    const by = level.object!; s.thrower = level; beside.removeFromParent(); beside.clear();
    by.updateMatrixWorld(true); inverse.copy(by.matrixWorld).invert();
    eachMesh(by, (m) => { if (m.userData.throws) beside.add(shadowOf(m, inverse.clone().multiply(m.matrixWorld))); });
    object.add(beside); beside.updateWorldMatrix(true, true); trackShadowProxies(beside);
  };
  for (const o of own) beside.add(o);
  object.userData.drawsLevels = true; object.add(beside); beside.updateWorldMatrix(true, true); trackShadowProxies(beside);
  s.giveBack = () => {
    s.giveBack = s.throwBy = s.thrower = null; drawnInstead(s.placed, null); delete object.userData.drawsLevels;
    (s.levels[s.drawn].object ?? model).removeFromParent(); s.drawn = s.own; beside.removeFromParent();
    for (const o of own) model.add(o); for (const m of quiet) { m.castShadow = true; delete m.userData.shadowProxied; }
    object.add(model); model.updateWorldMatrix(true, true); trackShadowProxies(model);
  };
  drawnInstead(s.placed, s.giveBack);
}
/** One mesh, one draw, or none out of view: StaticBatchOwner merges no mesh that has a hook. */
export const apart = () => {};
/** A level's copy for this asset: in the model's place, wearing its materials where it has none, answering rays as it does. */
function levelObject(gltf: GLTF, { object, model, levels }: PlacedModel): THREE.Object3D {
  const level = cloneSkinned(gltf.scene), own = new Map<string, THREE.Material>();
  level.position.copy(model.position); level.name = 'detail level';
  eachMesh(model, (m) => { for (const x of materialsOf(m)) if (x.name) own.set(x.name, x); });
  let first = true;
  eachMesh(level, (m) => {
    const [x, ...more] = materialsOf(m), bare = !more.length && !m.geometry.attributes.color && !Object.values(x).some((v) => (v as THREE.Texture | null)?.isTexture);
    if (bare && own.has(x.name)) m.material = own.get(x.name)!;
    m.userData.throws = m.castShadow && !m.geometry.attributes._pane; m.castShadow = false;
    m.userData.keepDetail = true;   // WorldMeshLod and WorldDistanceDetail leave it alone
    if (levels) { m.onBeforeRender = apart; return; }   // no level is before the others: rays meet the one that is seen, by its cells
    m.raycast = first ? (ray, hits) => {
      const from = hits.length;
      model.matrixWorld.multiplyMatrices(object.matrixWorld, model.matrix); for (const c of model.children) c.updateMatrixWorld(true);
      eachMesh(model, (b) => b.raycast(ray, hits));
      for (let i = from; i < hits.length; i++) hits[i].object = m;
    } : () => {};
    first = false;
  });
  return level;
}

/** Empty groups named as `wearer` and all it is in, up to its entity: what stands in `inner` is to the look's patterns
 *  (lookMatches) as if it stood in `wearer`. */
export function namedAs(wearer: THREE.Object3D): { top: THREE.Object3D; inner: THREE.Object3D } {
  const inner = new THREE.Group(); let top = inner;
  for (let o: THREE.Object3D | null = wearer; o; o = o.parent) { const g = new THREE.Group(); g.name = o.name; g.add(top); top = g; if (o.userData.entity !== undefined) { g.userData.entity = o.userData.entity; break; } }
  return { top, inner };
}

/** Never disposed of: its program would be linked again with every level. */
const DOT = new THREE.MeshBasicMaterial();
/** Gives a level's buffers to the GPU a few a frame, then shows its materials to the look for one frame, on nothing, so that
 *  they are patched before they are linked; the last not without a `wearer`. */
export class Feeder {
  /** three uploads whatever a drawn geometry carries: this one is a dot in a scene of its own, and carries the buffers. */
  private readonly carrier = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute(new Float32Array(9), 3));
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.OrthographicCamera();
  private readonly target = new THREE.WebGLRenderTarget(1, 1);
  private queue: { buffer: THREE.BufferAttribute; index: boolean }[] = [];
  private guises: THREE.Object3D | null = null;
  private geometries = new Set<THREE.BufferGeometry>();
  constructor() { this.carrier.setDrawRange(0, 0); const dot = new THREE.Mesh(this.carrier, DOT); dot.frustumCulled = false; this.scene.add(dot); }
  start(level: THREE.Object3D, wearer: THREE.Object3D | null) {
    const as = wearer && namedAs(wearer); this.guises = as && as.top;
    const seen = new Set<unknown>(), add = (buffer: THREE.BufferAttribute, index: boolean) => { const store = (buffer as unknown as THREE.InterleavedBufferAttribute).data ?? buffer; if (!seen.has(store)) { seen.add(store); this.queue.push({ buffer, index }); } };
    level.traverse((o) => {
      const m = o as THREE.Mesh; if (!m.isMesh) return;
      if (as) { const guise = new THREE.Mesh(m.geometry, m.material); guise.name = m.name; guise.frustumCulled = false; guise.raycast = () => {}; as.inner.add(guise); this.geometries.add(m.geometry); }
      for (const a of Object.values(m.geometry.attributes)) add(a as THREE.BufferAttribute, false);
      if (m.geometry.index) add(m.geometry.index, true);
    });
  }
  /** One frame's share; true when the level is on the GPU and its materials have been seen. */
  step({ renderer, scene }: LookFrameContext): boolean {
    if (!this.queue.length) { this.end(); return true; }
    const was = renderer.getRenderTarget(); renderer.setRenderTarget(this.target);
    // a carrier takes one index: many small meshes are many turns of the same frame
    for (let bytes = 0, turn = 0; turn < FEED_TURNS && this.queue.length && (!turn || bytes + this.queue[0].buffer.array.byteLength <= FEED_BYTES); turn++) {
      for (let n = 0; this.queue.length && (!n || bytes + this.queue[0].buffer.array.byteLength <= FEED_BYTES); n++) {
        const { buffer, index } = this.queue.shift()!; bytes += buffer.array.byteLength;
        if (index) { this.carrier.setIndex(buffer); break; }
        this.carrier.setAttribute(`feed${n}`, buffer);
      }
      renderer.render(this.scene, this.camera); this.empty();
    }
    renderer.setRenderTarget(was);
    if (!this.queue.length && this.guises) { for (const g of this.geometries) g.setDrawRange(0, 0); scene.add(this.guises); }
    return false;
  }
  /** Before the carrier is disposed of, too: that would take its buffers off the GPU. */
  private empty() { for (const name of Object.keys(this.carrier.attributes)) if (name !== 'position') this.carrier.deleteAttribute(name); this.carrier.setIndex(null); }
  end() {
    this.queue = []; this.guises?.removeFromParent(); this.guises = null;
    for (const g of this.geometries) g.setDrawRange(0, Infinity); this.geometries.clear();
  }
  dispose() { this.end(); this.empty(); this.carrier.dispose(); this.target.dispose(); }
}

export function detailLevels(): LookFrame {
  const subjects = new Map<PlacedModel, Subject>(), asked = new WeakMap<PlacedModel, string>(), eye = new THREE.Vector3(), inverse = new THREE.Matrix4();
  let version = -1, frames = 0, feeder: Feeder | null = null, busy: Level | null = null, feeding: { level: Level; subject: Subject } | null = null, life = {};

  const find = (ctx: LookFrameContext) => {
    const all = placedModels(), copies = new Map<GLTF, number>();
    for (const p of all) if (inScene(p.object, ctx.scene)) copies.set(p.gltf, (copies.get(p.gltf) ?? 0) + 1);
    for (const [p, s] of subjects) if (!all.includes(p) || !p.object.parent) { s.giveBack?.(); subjects.delete(p); asked.delete(p); }
    for (const p of all) {
      if (!inScene(p.object, ctx.scene)) continue;
      const files = copies.get(p.gltf) === 1 && !p.model.getObjectByName('roof') ? declared(p, ctx.record.detail.levels) : [], key = JSON.stringify(files), had = subjects.get(p);
      if (asked.get(p) === key) { if (had && !had.giveBack) hold(had); continue; }
      asked.set(p, key);
      if (had) { had.giveBack?.(); subjects.delete(p); }
      if (!files.length) continue;
      const shape = p.levels?.shape ?? measureShape(p.model); if (!shape.triangles || !shape.edge) continue;
      const own: Level = { file: '', triangles: shape.triangles, edge: shape.edge, object: null, state: 'ready' };
      const levels = [own, ...files.map((f): Level => ({ ...f, edge: f.edge ?? shape.edge * Math.sqrt(shape.triangles / f.triangles), object: null, state: 'waiting' }))].sort((a, b) => a.edge - b.edge);
      const s: Subject = { placed: p, shape, own: levels.indexOf(own), levels, drawn: levels.indexOf(own), distance: Infinity, giveBack: null, throwBy: null, thrower: null }; subjects.set(p, s); hold(s);
    }
  };
  const fetch = (level: Level, subject: Subject) => {
    const load = levelSource.load; if (!load) return;
    const mine = life; busy = level; level.state = 'coming';
    load(level.file).then((gltf) => {
      if (mine !== life) { level.state = 'waiting'; return; }
      level.object = levelObject(gltf, subject.placed); feeding = { level, subject }; (feeder ??= new Feeder()).start(level.object, subject.placed.object);
    }).catch((e: unknown) => { level.state = 'failed'; if (busy === level) busy = null; console.warn('look: a detail level did not load, the others stay:', e); });
  };

  return {
    id: 'detail-levels',
    start() {
      life = {}; frames = 0; version = -1;
      const unask = lookProbe('__detailLevels', () => [...subjects.values()].map((s) => ({ name: s.placed.object.parent?.name, drawn: s.drawn, own: s.own, distance: s.distance, edge: s.shape.edge * s.placed.object.matrixWorld.getMaxScaleOnAxis(), levels: s.levels.map(({ file, triangles, state }) => ({ file, triangles, state })) })));
      return () => {
        unask(); life = {}; if (feeding) { feeding.level.state = 'waiting'; feeding.level.object = null; } feeder?.dispose(); feeder = null; feeding = null; busy = null;
        for (const s of subjects.values()) s.giveBack?.();
      };
    },
    frame(ctx) {
      const { record: { detail }, camera, renderer } = ctx;
      if (ctx.changed || version !== placedVersion() || frames % 120 === 0) { version = placedVersion(); find(ctx); }
      if (!arrivalGate.pending()) frames++;
      if (feeding && feeder?.step(ctx)) {
        const { level } = feeding, mine = life; feeding = null;
        void compileObject(level.object!).then(() => { if (mine !== life) { level.state = 'waiting'; level.object = null; return; } level.state = 'ready'; busy = null; });
      }
      if (!subjects.size) return;
      const ppu = pixelsAtOne(renderer, camera);
      let next: { level: Level; subject: Subject; px: number } | null = null, throwerComes = false;
      for (const s of subjects.values()) {
        const { object, model } = s.placed; if (!inScene(object, ctx.scene)) continue;
        // in the model's own units, where its cells are; the scale drops out of edge over distance
        inverse.multiplyMatrices(object.matrixWorld, model.matrix).invert();
        const d = Math.max(distanceTo(s.shape, eye.copy(camera.position).applyMatrix4(inverse)), s.levels[0].edge), edges = s.levels.map((l) => l.edge * ppu / d), first = detail.finer || s.placed.levels ? 0 : s.own;
        s.distance = d * object.matrixWorld.getMaxScaleOnAxis();
        const want = Math.max(first, pickLevel(edges, s.drawn, detail)), soon = Math.max(first, pickLevel(edges.map((e) => e * detail.ahead), s.drawn, detail));
        // the nearest to the wanted one that is ready, the finer of two
        let best = s.own; for (let i = first; i < s.levels.length; i++) if (s.levels[i].state === 'ready' && Math.abs(i - want) < Math.abs(best - want)) best = i;
        draw(s, best);
        // what is in view goes before what is not, what is to be drawn now before what may be soon, then the one whose edges look longest
        const by = s.levels.findIndex((l) => l.shadow), ask = by >= soon ? [want, soon, by] : [want, soon];   // whoever is drawn so fine throws the marked level's shadow
        if (ask.some((i) => i === by && /waiting|coming/.test(s.levels[i].state))) throwerComes = true;
        if (!busy) for (const i of ask) if (s.levels[i].state === 'waiting') { const px = edges[s.own] + (inView(s, camera) ? 2e6 : 0) + (i === want ? 1e6 : 0); if (!next || px > next.px) next = { level: s.levels[i], subject: s, px }; break; }
      }
      // the shadows change hands once no more of them are on their way: many parts then make one new map
      if (!throwerComes) for (const s of subjects.values()) { const by = s.levels.find((l) => l.shadow && l.state === 'ready' && l.object); if (by && by !== s.thrower) s.throwBy?.(by); }
      if (next && !busy && frames > FIRST_FRAMES) fetch(next.level, next.subject);
    },
  };
}
const _box = new THREE.Box3(), _frustum = new THREE.Frustum(), _at = new THREE.Matrix4();
/** Does the camera see where the asset is? */
function inView({ placed: { object, model }, shape: { boxes, cell } }: Subject, camera: THREE.Camera): boolean {
  _box.setFromArray(boxes); _box.max.addScalar(cell); _box.applyMatrix4(_at.multiplyMatrices(object.matrixWorld, model.matrix));
  return _frustum.setFromProjectionMatrix(_at.multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse)).intersectsBox(_box);
}
export function inScene(o: THREE.Object3D, scene: THREE.Scene): boolean { for (let p: THREE.Object3D | null = o; p; p = p.parent) if (p === scene) return true; return false; }
