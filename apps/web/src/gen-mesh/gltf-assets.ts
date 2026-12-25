// Loading content-addressed GLB assets for mesh halves, and playing their clips deterministically.
// Owner: L5 (spec <eden4>/29 WP1b). Used by mesh.mesh.ts (every `make: {kind:'mesh'}` def) and
// available to any lane that wants a pack model inside its own builder (L4: pack animals in herds):
//
//   import { loadAsset, instantiate, frameHook } from './gltf-assets.ts';
//   const gltf = await loadAsset(def.make.asset);              // cached per sha; Draco/meshopt/WebP decode
//   const m = instantiate(gltf, { height: def.size.box[1] });  // skinned-safe clone, base-centred, scaled
//   group.add(m.object);
//   m.play('Walk', Date.now() / 1000);                         // or 'Idle'; deterministic from world time
//   group.add(frameHook(() => m.play(moving ? 'Walk' : 'Idle', Date.now() / 1000)));  // per frame, only when drawn
//
// Clip names of the core pack animals: cow/horse/llama/pig/sheep/pug/dog/cat `Idle`, `Walk`; fox `Walk`;
// bird `Fly`; koi `Swim`. Every core pack model faces +z at yaw 0, stands on y = 0, real size in metres.
import * as THREE from 'three';
import { GLTFLoader, type GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { DRACOLoader } from 'three/addons/loaders/DRACOLoader.js';
import { MeshoptDecoder } from 'three/addons/libs/meshopt_decoder.module.js';
import { clone as cloneSkinned } from 'three/addons/utils/SkeletonUtils.js';
import { apiPath } from '../world-path.ts';
import { BASE } from '../base-path.ts';
import { mergeStatic } from './static-merge.ts';
import { preciseBounds } from './fast-geometry.ts';
import { addShadowProxy } from './shadow-proxy.ts';
import { captureTexturePreparation, compileModel, fitTextures, inWorker, texturesOf, uploadTextures } from './texture-budget.ts';
import { keepBytes, leavePicture, picturesBack, picturesForRoom, takePicture, type SharedPicture, wear } from './model-pictures.ts';
import { decodedImagesOf, fetchInWorker, warmAssetWorker } from './asset-fetch.ts';
import { levelSource, placeModel, type PlacedModel } from './placed-models.ts';

let shared: { loader: GLTFLoader } | null = null;
/** LiveWorld may hand over its own loader (download progress, one Draco worker pool). */
export function setAssetLoader(loader: GLTFLoader): () => void {
  const owner = { loader }; shared = owner; warmAssetWorker();
  return () => { if (shared === owner) shared = null; };
}
function loader(): GLTFLoader {
  return (shared ??= { loader: new GLTFLoader().setDRACOLoader(new DRACOLoader().setDecoderPath(BASE + '/mars-assets/draco/')).setMeshoptDecoder(MeshoptDecoder) }).loader;
}
/** GLB source identities select a mutable viewer representation; other stored objects retain their hash URL. */
/** 0.133 V1: a model the world does not serve itself (a v2 creator kind's upload, v2-engine/creator-kinds.ts), by its sha. */
const sources = new Map<string, string>();
export const setAssetSource = (sha: string, url: string) => { sources.set(sha, url); };
export const assetUrl = (sha: string, ext = 'glb') => (ext === 'glb' && sources.get(sha)) || apiPath(`/${ext === 'glb' ? 'asset-view' : 'assets'}/${sha}.${ext}`);

type Entry = { p: Promise<GLTF>; by: GLTFLoader | null; settled: boolean; card: WeakRef<THREE.WebGLRenderer> | null };
const cache = new Map<string, Entry>();
const cardOf = (r: THREE.WebGLRenderer | null | undefined) => (r ? new WeakRef(r) : null);
/** A file already loaded, for the view that is there now: another view's card gets the pictures anew, and their decoded
 *  copies were closed when the first one had them (model-pictures.ts). */
function forThisView(e: Entry): Promise<GLTF> {
  const r = captureTexturePreparation()?.renderer;   // none: a page that draws single pictures and does not say on which card (ContextView.ts, workbench.ts)
  if (!e.settled || (r && e.card?.deref() === r)) return e.p;
  e.card = cardOf(r);
  return e.p = e.p.then(async (g) => { await picturesBack(texturesOf(g)); return g; });
}
const failed = new Set<string>();
/** Load (once) and parse a GLB by sha. Rejects on 404 or a parse error; a failure is retried after 30 s.
 *  A load still in flight on a loader that has since been replaced (LiveWorld re-mounts its scene on a new welcome and
 *  aborts the old scene's LoadingManager) is not reused, and its abort is not a failure: the new scene loads it again. */
export function loadAsset(sha: string): Promise<GLTF> { return load(sha, prepare); }
/** Another level of detail of a file already shown (rendering/look/detail-levels.ts), by sha or address: loaded the same way, but its meshes stay as
 *  they are in the file (nothing merged, no shadow proxy, no pass over its vertices), and it is decoded off the main thread. */
const loadLevel = (file: string) => { if (!/^[0-9a-f]{64}$/.test(file)) setAssetSource(file, new URL(file, location.href).href); MeshoptDecoder.useWorkers(1); return load(file, dress); };
function load(sha: string, prepare: (g: GLTF) => void): Promise<GLTF> {
  const l = loader();
  const hit = cache.get(sha);
  if (hit && (hit.settled || hit.by === l)) return forThisView(hit);
  // lane PERF (texture-budget.ts): oversized textures are fitted before upload, and uploads are paced across frames
  const G = globalThis as unknown as { __assetStages?: Record<string, string>; __assetTimes?: Record<string, Record<string, number>> };
  const st = (G.__assetStages ??= {}), times: Record<string, number> = ((G.__assetTimes ??= {})[sha] = { start: performance.now() });   // probes (tools/speed)
  const stage = (s: string) => { st[sha] = s; times[s] = performance.now(); };
  // A download/resize may outlive its view. It may populate the shared asset cache, but must not prepare GPU work in
  // whichever unrelated world happens to be current when it finishes.
  const preparation = captureTexturePreparation();
  const entry: Entry = { card: cardOf(preparation?.renderer), p: download(l, assetUrl(sha)).then(async (g) => { stage('fit'); await fitTextures(g); await picturesForRoom(texturesOf(g)); stage('prepare'); prepare(g); stage('compile'); await compileModel(g, preparation); stage('upload'); await uploadTextures(g, preparation); stage('done'); return g; }), by: l, settled: false };
  cache.set(sha, entry);
  // Only pending requests need their loader identity. A settled cache entry must not retain the old view through
  // GLTFLoader.manager's progress callbacks; the shared parsed asset itself remains reusable.
  entry.p.then(() => { entry.settled = true; entry.by = null; }, (e: unknown) => {
    if (cache.get(sha) !== entry) return;
    if ((e as { name?: string })?.name === 'AbortError' || entry.by !== loader()) { cache.delete(sha); return; }
    entry.settled = true; entry.by = null; failed.add(sha); setTimeout(() => { if (cache.get(sha) === entry) cache.delete(sha); failed.delete(sha); }, 30_000);
  });
  return entry.p;
}
/** loadAsync, with the bytes downloaded in a worker when one is available (asset-fetch.ts); the loader's manager sees
 *  the same itemStart / itemEnd (and itemError) as FileLoader gives it. */
function download(l: GLTFLoader, url: string): Promise<GLTF> {
  const bytes = fetchInWorker(url, l.manager.abortController.signal);
  if (!bytes) return l.loadAsync(url);
  l.manager.itemStart(url);
  return bytes.then(
    (buffer) => parseWithImages(l, buffer, THREE.LoaderUtils.extractUrlBase(url)).then((g) => { l.manager.itemEnd(url); return g; }, (e: unknown) => { l.manager.itemError(url); l.manager.itemEnd(url); throw e; }),
    (e: { unavailable?: boolean }) => { l.manager.itemEnd(url); if (e?.unavailable) return l.loadAsync(url); l.manager.itemError(url); throw e; });
}
/** `l` for whoever loads whole models by address and keeps them itself (Souls' characters and bodies, #10667): `loadAsync`
 *  brings a model's pictures the way `loadAsset` does, shrunk, equal ones once, and not kept decoded. */
export function pictureLoader(l: GLTFLoader): GLTFLoader {
  const loadAsync = async (url: string) => { const g = await download(l, url); await fitTextures(g); await picturesForRoom(texturesOf(g)); return g; };
  return Object.create(l, { loadAsync: { value: loadAsync } }) as GLTFLoader;
}
// Phone arrival round 2 (lane L3): images the download worker already decoded (asset-fetch.ts) become the parser's image
// sources, as GLTFLoader's own ImageBitmapLoader path would make them (Texture(bitmap), needsUpdate, the source's extras
// and mimeType; one source shared as clones). Anything else, or a non-ImageBitmap loader, takes three's path.
type Parser = { json: { images?: { mimeType?: string; extras?: unknown; bufferView?: number }[]; bufferViews?: { byteOffset?: number; byteLength: number }[] }; extensions?: { KHR_binary_glTF?: { body: ArrayBuffer | null } }; sourceCache: Record<number, Promise<THREE.Texture>>; loadImageSource(i: number, loader: { isImageBitmapLoader?: boolean }): Promise<THREE.Texture> };
let pendingImages: Map<number, { picture: SharedPicture; shrunk?: number }> | null = null;
const withImagePlugin = new WeakSet<GLTFLoader>();
function parseWithImages(l: GLTFLoader, buffer: ArrayBuffer, path: string): Promise<GLTF> {
  const given = decodedImagesOf(buffer);
  if (!given) return l.parseAsync(buffer, path);
  const images = new Map<number, { picture: SharedPicture; shrunk?: number }>();
  for (const [i, bitmap, key, shrunk] of given) { const picture = takePicture(bitmap, key); if (picture) images.set(i, { picture, shrunk }); }
  if (!withImagePlugin.has(l)) {
    withImagePlugin.add(l);
    l.register((parser) => {
      const pre = pendingImages, p = parser as unknown as Parser;
      if (pre) {
        const own = p.loadImageSource.bind(p);
        p.loadImageSource = (i, loader) => {
          const its = pre.get(i);
          if (!its || loader.isImageBitmapLoader !== true) return own(i, loader);
          if (p.sourceCache[i] !== undefined) return p.sourceCache[i].then((t) => t.clone());
          const def = p.json.images![i];
          const t = wear(its.picture);
          const body = p.extensions?.KHR_binary_glTF?.body, view = p.json.bufferViews?.[def.bufferView!];
          if (body && view) keepBytes(t, () => new Blob([new Uint8Array(body, view.byteOffset ?? 0, view.byteLength)], { type: def.mimeType }), inWorker, its.shrunk);
          if (def.extras !== undefined && typeof def.extras === 'object') Object.assign(t.userData, def.extras);
          t.userData.mimeType = def.mimeType;
          return (p.sourceCache[i] = Promise.resolve(t));
        };
      }
      return { name: 'EDEN_worker_images' } as never;
    });
  }
  pendingImages = images;
  let parsed: Promise<GLTF>;
  try { parsed = l.parseAsync(buffer, path); } finally { pendingImages = null; }
  // bitmaps the parse did not take (an unused image, a texture through another loader) are released
  const release = () => { for (const { picture } of images.values()) leavePicture(picture); images.clear(); };
  return parsed.then((g) => { release(); return g; }, (e: unknown) => { release(); throw e; });
}
export function assetFailed(sha: string) { return failed.has(sha); }
/** W1: shot readiness includes parsing, texture upload and attached GLBs, without a fixed delay. */
export async function whenAssetsSettled() {
  for (;;) {
    const pending = [...cache.values()].filter(e => !e.settled).map(e => e.p);
    if (!pending.length) return;
    await Promise.allSettled(pending);
  }
}

/** Shadows, and the vertex-coloured CC0 packs get a matte look (glTF defaults metalness to 1). */
function dress(g: GLTF) {
  g.scene.traverse((o) => {
    const m = o as THREE.Mesh; if (!m.isMesh) return;
    m.castShadow = true; m.receiveShadow = true;
    for (const mat of (Array.isArray(m.material) ? m.material : [m.material]) as THREE.MeshStandardMaterial[]) {
      if (!mat || mat.userData.edenAsset) continue;
      mat.userData.edenAsset = true;
      if (m.geometry.attributes.color) { mat.vertexColors = true; if (!mat.metalnessMap) mat.metalness = 0; if (!mat.roughnessMap) mat.roughness = Math.max(mat.roughness, 0.8); mat.needsUpdate = true; }
    }
  });
}
/** Once per loaded file. */
function prepare(g: GLTF) {
  dress(g);
  // lane PERF: a static model's many nodes/materials become a few merged meshes (static-merge.ts)
  try { const r = mergeStatic(g.scene, g.animations.length > 0); if (r) g.userData.merged = r; } catch (e) { console.warn('static merge skipped', e); }
  const box = preciseBounds(g.scene) ?? new THREE.Box3().setFromObject(g.scene, true);   // same box, typed-array loop (fast-geometry.ts)
  g.userData.bounds = box.isEmpty() ? new THREE.Box3(new THREE.Vector3(-0.5, 0, -0.5), new THREE.Vector3(0.5, 1, 0.5)) : box;
  // lane PERF2: and its opaque casters become one shadow-only proxy (shadow-proxy.ts); after the bounds, which fit the model
  if (!g.animations.length) try { g.userData.shadowCasters = addShadowProxy(g.scene); } catch (e) { console.warn('shadow proxy skipped', e); }
}

export type ModelInstance = {
  /** Base-centred and scaled: add this to your entity group. */
  object: THREE.Group;
  /** The clone's own root (inside `object`), for traversal. */
  model: THREE.Object3D;
  clips: string[];
  /** Show clip `name` (or the closest: Walk→Fly/Swim→first) at time `t` seconds, phase-shifted by `phase`. Cheap; call per frame. */
  play(name: string, t: number, opts?: { rate?: number; phase?: number }): string | null;
  dispose(): void;
};

/**
 * A clone of a loaded asset (SkeletonUtils clone, so skinned meshes animate independently), fitted to the
 * def's frame: bounds centred on x/z, standing on y = 0, uniformly scaled so its height is `height`
 * (or, with `box`, so its largest extent matches the box on that axis). Materials and geometry are shared with the source.
 */
export function instantiate(gltf: GLTF, opts: { height?: number; box?: [number, number, number] } = {}): ModelInstance {
  const src = gltf.userData.bounds as THREE.Box3;
  const size = src.getSize(new THREE.Vector3());
  // With a box, fit the model's LARGEST extent to the box on that axis: defs clamp every side to ≥ 5 cm,
  // so a flat thing (a rug 2 cm thick, a plate) scaled by height came out 1.5–2.5× too big.
  const ext = [size.x, size.y, size.z], a = opts.box && opts.height === undefined ? ext.indexOf(Math.max(...ext)) : 1;
  const want = opts.height ?? opts.box?.[a] ?? ext[a];
  const k = ext[a] > 1e-6 ? want / ext[a] : 1;
  const model = cloneSkinned(gltf.scene);
  const centre = src.getCenter(new THREE.Vector3());
  model.position.set(-centre.x, -src.min.y, -centre.z);
  const object = new THREE.Group(); object.name = 'asset'; object.scale.setScalar(k); object.add(model);
  if (!gltf.animations.length) { levelSource.load ??= loadLevel; placeModel(placedOf(object, { gltf, object, model })); }   // not at the top of the module: a bundle that only names an asset would then carry the loaders
  const clips = gltf.animations.map((a) => a.name);
  let mixer: THREE.AnimationMixer | null = null;
  const actions = new Map<string, THREE.AnimationAction>();
  let current: string | null = null;
  const pick = (name: string): string | null => {
    if (!clips.length) return null;
    const lower = name.toLowerCase(), byName = (n: string) => clips.find((c) => c.toLowerCase() === n);
    return byName(lower) ?? (lower === 'walk' ? byName('fly') ?? byName('swim') ?? byName('run') : lower === 'idle' ? byName('swim') ?? byName('fly') ?? null : null) ?? clips[0];
  };
  return {
    object, model, clips,
    play(name, t, o = {}) {
      const clip = pick(name); if (!clip) return null;
      mixer ??= new THREE.AnimationMixer(model);
      let act = actions.get(clip);
      if (!act) { act = mixer.clipAction(gltf.animations.find((a) => a.name === clip)!); act.play(); act.setEffectiveWeight(0); actions.set(clip, act); }
      if (current !== clip) { for (const [n, a] of actions) a.setEffectiveWeight(n === clip ? 1 : 0); current = clip; }
      const dur = act.getClip().duration || 1;
      act.time = (((t * (o.rate ?? 1) + (o.phase ?? 0)) % dur) + dur) % dur;
      mixer.update(0);
      return clip;
    },
    dispose() { mixer?.stopAllAction(); if (mixer) mixer.uncacheRoot(model); object.removeFromParent(); },
  };
}

/** The record lives as long as its object: placed-models.ts holds it weakly. */
const placedOf = (object: THREE.Group, placed: PlacedModel) => { placedBy.set(object, placed); return placed; };
const placedBy = new WeakMap<THREE.Group, PlacedModel>();

const hookGeo = new THREE.BufferGeometry(); hookGeo.setAttribute('position', new THREE.Float32BufferAttribute([0, 0, 0, 0, 0, 0, 0, 0, 0], 3)); hookGeo.setDrawRange(0, 0);
const hookMat = new THREE.MeshBasicMaterial({ colorWrite: false, depthWrite: false });
/** An invisible, never-culled object whose `onBeforeRender` runs `fn` once per frame while its parent is drawn (no triangles). */
export function frameHook(fn: (camera: THREE.Camera) => void): THREE.Mesh {
  const hook = new THREE.Mesh(hookGeo, hookMat); hook.name = 'asset frame hook'; hook.frustumCulled = false; hook.renderOrder = -1;
  let last = -1;
  hook.onBeforeRender = (renderer, _scene, camera) => { const f = renderer.info.render.frame; if (f === last) return; last = f; fn(camera); };
  return hook;
}
