// Lane PERF: textures of imported models, sized and uploaded so a world fills in without hitches.
// Measured on littlemartians-two (432 things, ~100 photogrammetry scans): 456 textures, 586 Mpx (2048² colour, normal,
// roughness and AO maps), ~3 GB of GPU memory with mipmaps, and 1.5 s of main-thread texSubImage2D in the first 15 s,
// most of it in single frames of 0.2–1.4 s as each batch of scans arrived.
//
//   - fit: colour maps are capped at 1024 px, the other PBR maps (normal, roughness, metalness, AO) at 512 px, resized
//     off the main thread by createImageBitmap before anything is uploaded (a 1024 map over a 5 m scan is ~200 px/m,
//     more than the screen shows from the usual 20+ m);
//   - compile: the model's shader programs are compiled in the background before it is shown;
//   - pace: textures are uploaded (renderer.initTexture) a few per frame within a small time budget, before the model is
//     added, so no frame takes the whole batch.
//   - raise: a world's look may name subjects whose maps keep more of their size (raiseMaps, #9609); nothing else calls it.
// `?tex=full` keeps the original sizes; the pacing still applies. Old worlds never come here (gen-mesh is the entity layer).
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { arrivalGate } from './lazy-assets.ts';

const FULL = typeof location !== 'undefined' && new URLSearchParams(location.search).get('tex') === 'full';
const CAP: Record<string, number> = { map: 1024, emissiveMap: 1024, normalMap: 512, roughnessMap: 512, metalnessMap: 512, aoMap: 512, bumpMap: 512, alphaMap: 1024 };
const SLOTS = Object.keys(CAP);

/** One LiveWorld mount. Released tokens deliberately lose their scene and renderer references, even when an asset
 * download still holds the token. A replacement is a new lifetime, including when it uses the same renderer. */
export type TexturePreparation = {
  renderer: THREE.WebGLRenderer | null;
  scene: THREE.Scene | null;
  camera: THREE.Camera | null;
  abort: AbortController;
};
let current: TexturePreparation | null = null;
export function captureTexturePreparation(): TexturePreparation | null { return current; }
/** LiveWorld hands over its renderer (and scene and camera, for shader compiles) so uploads and compiles can be paced;
 *  without one, three uploads and compiles on first draw as before. Release before disposing the renderer. */
export function setTextureRenderer(r: THREE.WebGLRenderer | null, s: THREE.Scene | null = null, c: THREE.Camera | null = null): () => void {
  if (current) releaseTexturePreparation(current);
  const owner: TexturePreparation | null = r ? { renderer: r, scene: s, camera: c, abort: new AbortController() } : null;
  current = owner;
  return () => { if (owner) releaseTexturePreparation(owner); };
}
function releaseTexturePreparation(owner: TexturePreparation) {
  if (current === owner) current = null;
  owner.renderer = null; owner.scene = null; owner.camera = null;
  owner.abort.abort();
  for (let i = queue.length - 1; i >= 0; i--) if (queue[i].owner === owner) queue.splice(i, 1)[0].done();
  if (!queue.length && scheduled !== null) { cancelAnimationFrame(scheduled); scheduled = null; }
}

/** Compile a model's shader programs in the background (KHR_parallel_shader_compile) before it is first drawn: a new
 *  material variant otherwise blocks the frame that first draws it (~0.3 s over LM's load). Not three's compileAsync: its
 *  readiness poll reads `properties.get(material).currentProgram.isReady()` in its own timer and threw an uncaught
 *  TypeError on production when LiveWorld re-mounted (the old renderer disposed, its properties gone) mid-compile. */
export async function compileModel(g: GLTF, owner = captureTexturePreparation()): Promise<void> {
  const r = owner?.renderer; if (!r || !owner.scene || !owner.camera) return;
  try { r.compile(g.scene, owner.camera, owner.scene); } catch { return; /* compiled on first draw instead */ }
  const mats = new Set<THREE.Material>();
  g.scene.traverse((o) => { const m = (o as THREE.Mesh).material; if (m) for (const x of Array.isArray(m) ? m : [m]) mats.add(x); });
  await waitForPrograms(r, mats, () => current === owner, 3000, owner.abort.signal);
}
/** Same for a loose object (not in the scene; compiled against the scene's lights), e.g. a new InstancedMesh pool whose
 *  USE_INSTANCING variant would otherwise compile on the frame that first draws it (lane PERF2). */
export async function compileObject(o: THREE.Object3D): Promise<void> {
  const owner = current, r = owner?.renderer; if (!r || !owner.scene || !owner.camera) return;
  try { r.compile(o, owner.camera, owner.scene); } catch { return; }
  const mats = new Set<THREE.Material>();
  o.traverse((x) => { const m = (x as THREE.Mesh).material; if (m) for (const y of Array.isArray(m) ? m : [m]) mats.add(y); });
  await waitForPrograms(r, mats, () => current === owner, 3000, owner.abort.signal);
}
type ProgramsOf = { properties: { get(m: object): unknown } };
/** Resolve once every material's program reports ready, or when it cannot tell (no program: a disposed renderer), when
 *  the renderer is no longer current, or after `timeoutMs`. Never throws, never waits forever. */
export function waitForPrograms(r: ProgramsOf, mats: Set<object>, current: () => boolean, timeoutMs = 3000, signal?: AbortSignal): Promise<void> {
  const t0 = performance.now();
  return new Promise((resolve) => {
    let timer: ReturnType<typeof setTimeout> | undefined, finished = false;
    const finish = () => { if (finished) return; finished = true; clearTimeout(timer); signal?.removeEventListener('abort', finish); resolve(); };
    const check = () => {
      if (finished) return;
      try {
        if (signal?.aborted || !current() || performance.now() - t0 > timeoutMs) return finish();
        for (const m of mats) {
          const p = (r.properties.get(m) as { currentProgram?: { isReady?: () => boolean } } | undefined)?.currentProgram;
          if (finished) return;
          const ready = !p || typeof p.isReady !== 'function' || p.isReady();
          if (finished) return;
          if (ready) mats.delete(m);
        }
      } catch { return finish(); }
      if (!mats.size) finish(); else timer = setTimeout(check, 16);
    };
    signal?.addEventListener('abort', finish, { once: true });
    check();
  });
}

/** Downscale a loaded model's oversized textures (each texture once, even when shared by several materials). */
export async function fitTextures(g: GLTF): Promise<void> {
  if (FULL || typeof createImageBitmap === 'undefined') return;
  const want = new Map<THREE.Texture, number>();
  g.scene.traverse((o) => {
    const m = o as THREE.Mesh; if (!m.isMesh) return;
    for (const mat of (Array.isArray(m.material) ? m.material : [m.material]) as unknown as Record<string, THREE.Texture | null>[]) {
      for (const k of SLOTS) { const t = mat[k]; if (t?.isTexture) want.set(t, Math.max(want.get(t) ?? 0, CAP[k])); }
    }
  });
  await Promise.all([...want].map(async ([t, cap]) => {
    const im = t.image as ImageBitmap | HTMLImageElement | undefined;
    const w = im?.width ?? 0, h = im?.height ?? 0;
    if (!w || !h || Math.max(w, h) <= cap) return;
    const k = cap / Math.max(w, h);
    const rw = Math.max(1, Math.round(w * k)), rh = Math.max(1, Math.round(h * k));
    try {
      const small = im instanceof ImageBitmap && worker() ? await resizeInWorker(im, rw, rh) : await createImageBitmap(im as ImageBitmap, { resizeWidth: rw, resizeHeight: rh, resizeQuality: 'high', premultiplyAlpha: 'none' });
      if (im !== small && typeof (im as ImageBitmap).close === 'function') { try { (im as ImageBitmap).close(); } catch { /* transferred */ } }
      t.image = small; t.needsUpdate = true;
      remember(t, g);
    } catch { /* keep the original */ }
  }));
}

// premultiplyAlpha 'none' as GLTFLoader's own bitmaps: a premultiplied bitmap makes every texSubImage2D un-premultiply
// on the CPU (it doubled the upload time). The resize runs in a worker: on the main thread createImageBitmap(bitmap, {resize…}) cost ~0.9 s over LM's load.
let w: Worker | null | undefined;
const pending = new Map<number, (b: ImageBitmap | null) => void>(); let nextId = 0;
function worker(): Worker | null {
  if (w !== undefined) return w;
  try {
    const src = `onmessage=async(e)=>{const{id,file,cap}=e.data;let{bmp,rw,rh}=e.data;try{if(file){bmp=await createImageBitmap(file,{premultiplyAlpha:'none',colorSpaceConversion:'none'});const k=cap/Math.max(bmp.width,bmp.height);if(k>=1){postMessage({id,bmp},[bmp]);return;}rw=Math.max(1,Math.round(bmp.width*k));rh=Math.max(1,Math.round(bmp.height*k));}const s=await createImageBitmap(bmp,{resizeWidth:rw,resizeHeight:rh,resizeQuality:'high',premultiplyAlpha:'none'});bmp.close();postMessage({id,bmp:s},[s]);}catch(err){postMessage({id,bmp:null});}}`;
    w = new Worker(URL.createObjectURL(new Blob([src], { type: 'text/javascript' })));
    w.onmessage = (e: MessageEvent<{ id: number; bmp: ImageBitmap | null }>) => { const f = pending.get(e.data.id); pending.delete(e.data.id); f?.(e.data.bmp); };
  } catch { w = null; }
  return w;
}
function inWorker(job: { bmp: ImageBitmap; rw: number; rh: number } | { file: Blob; cap: number }): Promise<ImageBitmap> {
  return new Promise((resolve, reject) => {
    const id = nextId++;
    pending.set(id, (b) => (b ? resolve(b) : reject(new Error('resize failed'))));
    worker()!.postMessage({ id, ...job }, 'bmp' in job ? [job.bmp] : []);
  });
}
const resizeInWorker = (bmp: ImageBitmap, rw: number, rh: number) => inWorker({ bmp, rw, rh });

// ---- larger maps for named subjects (#9609) ----
/** Largest side in pixels by material slot ({ map: 2048, roughnessMap: 2048 }); a slot not named keeps what it has. */
export type MapSizes = Readonly<Partial<Record<'map' | 'emissiveMap' | 'normalMap' | 'roughnessMap' | 'metalnessMap' | 'aoMap' | 'bumpMap' | 'alphaMap', number>>>;
type Maps = Record<string, THREE.Texture | null>;
/** The file a shrunk texture came from, to decode it again from. A loaded asset's file stays in memory anyway
 *  (gltf-assets.ts keeps the parsed GLTF); a floating head's would not, so it is held until something may ask for it, and
 *  for good only once something has (`asked`). */
const files = new WeakMap<THREE.Texture, { file: WeakRef<GLTF>; held: GLTF | null }>();
const HOLD_MS = 120_000;
let asked = false;
function remember(t: THREE.Texture, g: GLTF) {
  const entry: { file: WeakRef<GLTF>; held: GLTF | null } = { file: new WeakRef(g), held: g }; files.set(t, entry);
  if (!asked) (setTimeout(() => { if (!asked) entry.held = null; }, HOLD_MS) as { unref?: () => void }).unref?.();
}
/** Someone here raises maps: from now on the files of shrunk textures are kept. */
export function keepMapFiles() { asked = true; }
/** The picture a texture was made from, as its file holds it. */
async function pictureOf(t: THREE.Texture, g: GLTF): Promise<Blob | null> {
  const { json, associations } = g.parser, index = associations.get(t)?.textures, def = index === undefined ? null : json.textures?.[index];
  const image = def && json.images?.[def.extensions?.EXT_texture_webp?.source ?? def.extensions?.EXT_texture_avif?.source ?? def.source];
  return image?.bufferView === undefined ? null : new Blob([await g.parser.getDependency('bufferView', image.bufferView) as ArrayBuffer], { type: image.mimeType });
}
/** One larger copy of a texture: made once however many materials wear it, gone when the last lets go. */
type Raised = { small: THREE.Texture; size: number; big: THREE.Texture | null; users: Set<() => void> };
const raisedOf = new WeakMap<THREE.Texture, Raised>(), smallOf = new WeakMap<THREE.Texture, THREE.Texture>();
async function decodeLarger(r: Raised, g: GLTF) {
  const file = await pictureOf(r.small, g); if (!file || !r.users.size) return;
  const image = await inWorker({ file, cap: r.size }), now = r.small.image as { width: number; height: number };
  if (!r.users.size || Math.max(image.width, image.height) <= Math.max(now.width, now.height)) { image.close(); return; }
  const big = r.small.clone(); big.source = new THREE.TextureSource(image); big.needsUpdate = true;
  smallOf.set(big, r.small);
  const drop = () => { big.dispose(); image.close(); };
  const owner = current;
  if (owner?.renderer) await new Promise<void>((done) => { queue.push({ owner, tex: big, done }); if (scheduled === null) scheduled = requestAnimationFrame(pump); });
  if (!r.users.size) return drop();
  r.big = big;
  for (const show of r.users) show();
  r.small.dispose();   // its place on the card; whoever still draws it, or draws it again, uploads it again
}
/** Gives a material its maps at up to `sizes`, never less than it has. They are decoded in the worker from the bytes the
 *  file holds and uploaded a few a frame, and only then drawn. The undo puts the usual ones back and frees these. */
export function raiseMaps(material: THREE.Material, sizes: MapSizes): (() => void) | undefined {
  if (FULL || typeof createImageBitmap === 'undefined' || !worker()) return undefined;
  const maps = material as unknown as Maps, want = new Map<THREE.Texture, { size: number; slots: string[] }>(), undo: (() => void)[] = [];
  for (const [slot, size] of Object.entries(sizes)) {
    const worn = maps[slot], small = worn && (smallOf.get(worn) ?? worn); if (!small || !size) continue;   // a clone of a raised material wears the large copy already
    const w = want.get(small) ?? { size: 0, slots: [] }; w.size = Math.max(w.size, size); w.slots.push(slot); want.set(small, w);
  }
  for (const [small, { size, slots }] of want) {
    const entry = files.get(small), g = entry && (entry.held ?? entry.file.deref()), image = small.image as { width: number; height: number } | undefined;
    if (!g || !image || size <= Math.max(image.width, image.height)) continue;
    entry.held = g;
    let r = raisedOf.get(small);
    if (!r || r.size !== size) { raisedOf.set(small, r = { small, size, big: null, users: new Set() }); const fresh = r; queueMicrotask(() => { decodeLarger(fresh, g).catch(() => { /* the usual size stays */ }); }); }
    const mine = r, show = () => { for (const slot of slots) if (maps[slot] && (maps[slot] === small || smallOf.get(maps[slot]) === small)) maps[slot] = mine.big; };
    mine.users.add(show); if (mine.big) show();
    undo.push(() => {
      for (const slot of slots) if (maps[slot] && smallOf.get(maps[slot]) === small) maps[slot] = small;
      mine.users.delete(show); if (mine.users.size) return;
      if (raisedOf.get(small) === mine) raisedOf.delete(small);
      if (mine.big) { mine.big.dispose(); (mine.big.image as ImageBitmap).close(); mine.big = null; }
    });
  }
  return undo.length ? () => { for (const u of undo) u(); } : undefined;
}

// ---- paced upload ----
const queue: { owner: TexturePreparation; tex: THREE.Texture; done: () => void }[] = [];
let scheduled: number | null = null;
// per frame: ~1 Mpx of texture (one 1024² map) and 6 ms of main thread, 4x that while the arrival card is up. The
// upload's real cost is in the GPU process (~5 ms/Mpx here), so a pixel budget is what keeps frames even.
const BUDGET_MS = 6, BUDGET_PX = 1.1e6;
function pump() {
  scheduled = null;
  const owner = current, t0 = performance.now(), k = arrivalGate.pending() ? 4 : 1;
  let px = 0;
  while (queue.length && queue[0].owner === owner && performance.now() - t0 < BUDGET_MS * k && px < BUDGET_PX * k) {
    const { owner, tex, done } = queue.shift()!;
    const im = tex.image as { width?: number; height?: number } | undefined; px += (im?.width ?? 0) * (im?.height ?? 0);
    try { owner.renderer?.initTexture(tex); } catch { /* uploaded on first draw instead */ }
    done();
  }
  // Texture.onUpdate can synchronously replace this owner and schedule the new mount's work.
  if (queue.length && scheduled === null) scheduled = requestAnimationFrame(pump);
}
/** Upload a model's textures a few per frame; resolves when all are on the GPU (immediately without a renderer). */
export function uploadTextures(g: GLTF, owner = captureTexturePreparation()): Promise<void> {
  if (!owner?.renderer) return Promise.resolve();
  const set = new Set<THREE.Texture>();
  g.scene.traverse((o) => {
    const m = o as THREE.Mesh; if (!m.isMesh) return;
    for (const mat of (Array.isArray(m.material) ? m.material : [m.material]) as unknown as Record<string, unknown>[]) for (const v of Object.values(mat)) if ((v as THREE.Texture)?.isTexture) set.add(v as THREE.Texture);
  });
  // Traversal/material access can invoke user callbacks. Do not enqueue after such a callback releases this mount.
  if (!set.size || !owner.renderer || current !== owner) return Promise.resolve();
  return new Promise((resolve) => {
    let left = set.size;
    for (const tex of set) queue.push({ owner, tex, done: () => { if (--left === 0) resolve(); } });
    if (scheduled === null) scheduled = requestAnimationFrame(pump);
  });
}

/** A whole scene's programs linked in parallel, as three's compileAsync, but through waitForPrograms: three's own poll
 *  threw `reading 'isReady'` from its timer when a material was disposed mid-compile (on 3.32/3.33 phones ~1 in 3 loads of
 *  a new world: the early layer replaces near-ring materials while LiveWorld compiles) and then never resolved, so the
 *  arrival waited for its 3 s fallback, or for good where there was none. Every whole-scene compile goes through this. */
export function compileSceneAsync(r: THREE.WebGLRenderer, scene: THREE.Object3D, camera: THREE.Camera, timeoutMs = 3000, signal?: AbortSignal): Promise<void> {
  if (signal?.aborted) return Promise.resolve();
  let mats: unknown;
  try { mats = r.compile(scene, camera); } catch { return Promise.resolve(); }
  return waitForPrograms(r, mats instanceof Set ? mats as Set<object> : new Set(), () => true, timeoutMs, signal);
}

// Three's runtime WebGLProgram has isReady, but its declaration currently omits it.
type MetadataProgram = NonNullable<THREE.WebGLRenderer['info']['programs']>[number] & { isReady?: () => boolean };
const BUSY_MS = 20;
/** Linking does not populate Three's uniform/attribute locations. Its first getUniforms call builds both caches;
 *  spread that work over separate tasks before the initial live draw. Only touch ready, still-owned programs: a
 *  compile timeout must not turn into a forced link. Without KHR, isReady is unconditionally true, so leave the
 *  ordinary first-use path alone. Native metadata creation for one program is atomic, not a millisecond guarantee.
 *  #8116: on a busy page each task waits its turn behind others, and with 200 Souls the arrival card waited a minute for
 *  its few hundred programs: a task that waited over BUSY_MS goes on with the next programs for as long as it waited, at
 *  most 100 ms. On a quiet page it is one program a task, as before. */
export async function warmReadyProgramMetadata(r: THREE.WebGLRenderer, isCurrent: () => boolean, signal?: AbortSignal): Promise<void> {
  const active = () => !signal?.aborted && isCurrent();
  if (!active()) return;
  let programs: MetadataProgram[];
  try {
    if (!r.extensions.has('KHR_parallel_shader_compile') || !active()) return;
    programs = [...new Set(r.info.programs ?? [])];
  } catch { return; /* ordinary first use remains available */ }
  let until = -Infinity;
  for (const program of programs) {
    if (!active()) return;
    if (performance.now() >= until) {
      const from = performance.now();
      await metadataTask(signal);
      const now = performance.now(), waited = now - from;
      until = waited > BUSY_MS ? now + Math.min(100, waited) : -Infinity;
    }
    if (!active()) return;
    try {
      if (!r.info.programs?.includes(program) || !program.program || typeof program.isReady !== 'function' || !program.isReady()) continue;
      // Readiness can call user/driver code that releases this mount or destroys a program.
      if (!active()) return;
      if (!r.info.programs?.includes(program) || !program.program) continue;
      program.getUniforms();
    } catch { /* one failed program does not strand the rest; first draw keeps its normal failure path */ }
  }
}
function metadataTask(signal?: AbortSignal): Promise<void> {
  return new Promise(resolve => {
    if (signal?.aborted) { resolve(); return; }
    let channel: MessageChannel | undefined, timer: ReturnType<typeof setTimeout> | undefined, finished = false;
    const closeChannel = () => { channel?.port1.close(); channel?.port2.close(); channel = undefined; };
    const finish = () => {
      if (finished) return;
      finished = true;
      signal?.removeEventListener('abort', finish);
      closeChannel(); clearTimeout(timer);
      resolve();
    };
    signal?.addEventListener('abort', finish, { once: true });
    if (typeof MessageChannel === 'undefined') timer = setTimeout(finish, 0);
    else try {
      channel = new MessageChannel();
      if (finished) { closeChannel(); return; }
      channel.port1.onmessage = finish; channel.port2.postMessage(null);
    } catch {
      closeChannel();
      if (!finished) timer = setTimeout(finish, 0);  // optional warmup never makes a failed channel an arrival failure
    }
  });
}

/** Link, in parallel, the programs a change to the scene will need before any frame draws it: `add` puts the change in
 *  (e.g. a light, which changes the program of every lit material), the whole scene is compiled against it, `remove` takes
 *  it out again at once, and the promise resolves once those programs have linked (or at `timeoutMs`). Adding it for real
 *  afterwards then links nothing on the frame. True when warmed; false without a renderer (nothing compiled). */
export function warmSceneChange(add: () => void, remove: () => void, timeoutMs = 10_000): Promise<boolean> {
  const owner = current, r = owner?.renderer, s = owner?.scene, c = owner?.camera; if (!r || !s || !c) return Promise.resolve(false);
  let mats: unknown = null;
  add(); try { if (owner.renderer === r) mats = r.compile(s, c); } catch { /* compiled on first draw instead */ } finally { remove(); }
  if (!(mats instanceof Set)) return Promise.resolve(false);
  return waitForPrograms(r, mats as Set<object>, () => current === owner, timeoutMs, owner.abort.signal).then(() => current === owner);
}
