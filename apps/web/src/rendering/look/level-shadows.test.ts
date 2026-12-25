// The page's own layer of things, its two kept sun shadows and the levels of detail together (#9606, #10211): whoever walks
// changes levels all the time, and no shadow may be drawn anew for that.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import * as THREE from 'three';
import type { GLTF } from 'three/addons/loaders/GLTFLoader.js';
import { addShadowProxy, trackShadowProxies } from '../../gen-mesh/shadow-proxy.ts';
import { levelSource, placeModel } from '../../gen-mesh/placed-models.ts';
import { SunShadowCache } from '../SunShadowCache.ts';
import { detailLevels } from './detail-levels.ts';
import type { LookFrameContext } from './registry.ts';
import { StillSun, SUN_STEP } from './still-sun.ts';

const BOX = [-60, -3, -60, 60, 40, 60] as const, NEAR = 24, FAR = 900, MIDDLE = 260;
const clay = new THREE.MeshStandardMaterial({ name: 'clay' }), rim = new THREE.MeshStandardMaterial({ name: 'rim' }), glass = new THREE.MeshStandardMaterial({ name: 'glass', transparent: true });
/** A wall of n x n squares, as the page prepares a loaded file: all of it throws a shadow, the opaque parts as one. */
function wall(n: number, ...of: THREE.Material[]): GLTF {
  const scene = new THREE.Group();
  of.forEach((material, i) => { const g = new THREE.PlaneGeometry(20, 20, n, n); if (material === glass) g.setAttribute('_pane', new THREE.Float32BufferAttribute(new Float32Array(g.attributes.position.count), 1)); const m = new THREE.Mesh(g, material); m.position.set(0, 10, i); m.castShadow = true; scene.add(m); });
  addShadowProxy(scene);
  return { scene, scenes: [scene], animations: [], userData: {} } as unknown as GLTF;
}
async function page(t: import('node:test').TestContext, { whole = true, of = [clay, rim] as THREE.Material[], by = '' } = {}) {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('../../gen-mesh/index.ts', import.meta.url).href, hooks = registerHooks({ load: (url, context, next) => url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, context) });
  const { WorldEntityLayer } = await import('../../WorldEntityLayer.ts').finally(() => hooks.deregister()), layer = new WorldEntityLayer((p) => p); layer.active = layer.freezeSettled = true;
  const scene = new THREE.Scene(), sun = new THREE.DirectionalLight(), baked = new THREE.DirectionalLight(), camera = new THREE.PerspectiveCamera(45, 1, 0.1, 5000); scene.add(layer.group, sun, sun.target, baked, baked.target); sun.castShadow = baked.castShadow = true;
  Object.assign(sun.shadow.camera, { left: -48, right: 48, top: 48, bottom: -48 }); baked.shadow.autoUpdate = false; let up = 60;
  /** What each shadow pass draws: every caster by its triangles and place. */
  const passes: { still: boolean; drawn: string[] }[] = [], shadowMap = { autoUpdate: false, needsUpdate: false, render(lights: THREE.DirectionalLight[], root: THREE.Object3D) {
    if (!this.needsUpdate) return;
    for (const l of lights) { if (!l.shadow.autoUpdate && !l.shadow.needsUpdate) continue; const drawn: string[] = []; l.shadow.needsUpdate = false; l.shadow.updateMatrices(l);
      const walk = (o: THREE.Object3D) => { if (!o.visible) return; const m = o as THREE.Mesh; if (m.isMesh && m.castShadow) { m.onBeforeShadow(renderer, scene, camera, camera, m.geometry, m.material as THREE.Material, null as never); if (m.name !== 'shadow-proxy hook') drawn.push(`${m.geometry.index!.count / 3} ${new THREE.Vector3().setFromMatrixPosition(m.matrixWorld).toArray().join()}`); } o.children.forEach(walk); };
      walk(root); passes.push({ still: l !== sun, drawn: drawn.sort() }); }
    this.needsUpdate = false;
  } };
  let target: unknown = null; const renderer = { shadowMap, clear() {}, capabilities: { maxTextureSize: 8192 }, domElement: { clientHeight: 1000 }, getRenderTarget: () => target, setRenderTarget: (x: unknown) => { target = x; }, render() {} } as unknown as THREE.WebGLRenderer;
  const cache = new SunShadowCache(renderer, scene, sun, baked, { enabled: () => true, statics: () => layer.shadowStatics([]), revision: () => layer.shadowRevision }), keeper = whole ? new StillSun(renderer, baked) : null;
  const levels = detailLevels(), record = { detail: { levels: of.map((m) => ({ of: m.name, levels: [{ file: 'near', triangles: 2 * 40 * 40 * of.length, ...(by === 'near' && { shadow: true as const }) }, { file: 'far', triangles: 2 * 2 * 2 * of.length, ...(by === 'far' && { shadow: true as const }) }] })), edgePx: 40, hysteresis: 0.1, ahead: 1.2, finer: true } }, ctx = { renderer, scene, camera, record, changed: true } as unknown as LookFrameContext;
  levelSource.load = async (file) => wall(file === 'near' ? 40 : 2, ...of); const stop = levels.start!(ctx) as () => void; t.after(() => { stop(); levelSource.load = null; });
  const inner = layer as unknown as { drawn: Map<string, { obj: THREE.Object3D; frozen?: unknown; settled: boolean }>; thingsGroup: THREE.Group };
  const thing = (id: string) => { const obj = new THREE.Group(), p = new THREE.Vector3(); obj.userData.entity = id; inner.thingsGroup.add(obj); inner.drawn.set(id, { settled: true, obj, from: { p, s: 1 }, to: { p, s: 1 }, t0: 0, dur: 0.001, defHash: id } as never); return obj; };
  const arrives = (obj: THREE.Object3D) => { const gltf = wall(10, ...of), object = new THREE.Group(), model = gltf.scene; object.add(model); placeModel({ gltf, object, model }); obj.add(object); trackShadowProxies(object); return { object, model }; };
  let now = 1000;
  const frames = async (n = 60, distance = camera.position.z) => { camera.position.set(0, 10, distance);
    for (let i = 0; i < n; i++) { now += 16; layer.update(0.016, now); scene.updateMatrixWorld(); const r = up * Math.PI / 180; sun.position.set(0, Math.sin(r), Math.cos(r)).multiplyScalar(80); levels.frame!(ctx); ctx.changed = false; keeper?.aim(BOX, sun, now); shadowMap.needsUpdate = true; cache.prepare(true, now); shadowMap.render([sun, baked], scene); if (i % 10 === 0) await new Promise((r) => setTimeout(r)); } };
  /** Maps of the still things drawn whole, and changes the page was told of. */
  const maps = () => keeper ? keeper.stats.rounds : cache.stats.bakes, told = () => layer.shadowRevision;
  const drawn = (object: THREE.Object3D) => { let n = 0; object.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && !m.userData.shadowProxy) n += m.geometry.index!.count / 3; }); return n / of.length; };
  return { scene, layer, inner, thing, arrives, frames, maps, told, drawn, passes, turn: () => { up += SUN_STEP * 1.5; } };
}
const LEVELS = [[NEAR, 3200], [MIDDLE, 200], [FAR, 8]] as const;

for (const whole of [true, false]) void test(`a part changes its level: no new map${whole ? '' : ', also in a world that keeps the square about the camera'}, and nobody lets the thing go`, async (t) => {
  const p = await page(t, { whole }), obj = p.thing('part'), { object } = p.arrives(obj); for (const [distance] of LEVELS) await p.frames(120, distance); await p.frames(60, MIDDLE);
  const maps = p.maps(), told = p.told(), { frozen } = p.inner.drawn.get('part')!; assert.ok(frozen && maps > 0);
  for (const [distance, triangles] of [...LEVELS, ...LEVELS]) { await p.frames(20, distance); assert.equal(p.drawn(object), triangles); assert.equal(p.maps(), maps, `${distance} m`); assert.equal(p.told(), told); assert.equal(p.inner.drawn.get('part')!.frozen, frozen); }
  assert.deepEqual(p.layer.staticBatchRoots(), [], 'its meshes come and go without a word: nobody merges them');
});

void test('at each level the shadow is the placed file\'s own', async (t) => {
  const p = await page(t), object = p.arrives(p.thing('part')).object; await p.frames(3, MIDDLE); const own = p.passes.filter((x) => x.still).at(-1)!.drawn; assert.deepEqual(own, ['400 0,0,0'], 'both opaque parts as one');
  for (const [distance] of LEVELS) await p.frames(120, distance);
  for (const [distance, triangles] of LEVELS) { await p.frames(20, distance); p.passes.length = 0; p.turn(); await p.frames(4); assert.equal(p.drawn(object), triangles); assert.deepEqual(p.passes.filter((x) => x.still).map((x) => x.drawn), [own], `${distance} m`); }
});

void test('a part that really comes, or goes, has one map drawn', async (t) => {
  const p = await page(t); p.arrives(p.thing('first')); const obj = p.thing('second'); await p.frames(200, MIDDLE); let maps = p.maps();
  p.arrives(obj); await p.frames(120); assert.equal(p.maps(), ++maps, 'it came');
  p.inner.drawn.delete('second'); obj.removeFromParent(); (p.layer as unknown as { staticRevision: number }).staticRevision++; await p.frames(120); assert.equal(p.maps(), ++maps, 'it went');
});

void test('panes throw no shadow at any level, and a change of theirs asks for nothing', async (t) => {
  const p = await page(t, { of: [glass] }), object = p.arrives(p.thing('panes')).object; await p.frames(3, MIDDLE);
  const casts = () => { let n = 0; p.scene.traverse((o) => { const m = o as THREE.Mesh; if (m.isMesh && m.castShadow && m.geometry.attributes._pane) n++; }); return n; }; assert.equal(casts(), 0);
  for (const [distance] of LEVELS) await p.frames(120, distance); const told = p.told();
  for (const [distance, triangles] of LEVELS) { await p.frames(20, distance); assert.equal(p.drawn(object), triangles); assert.equal(casts(), 0); assert.equal(p.told(), told); }
});

void test('a level marked for it throws the shadow from when it is there, at every level: one map for all the parts, and no other', async (t) => {
  const p = await page(t, { by: 'near', of: [clay] }), a = p.arrives(p.thing('a')).object, b = p.arrives(p.thing('b')).object; await p.frames(120, FAR); const maps = p.maps(), before = p.told();
  await p.frames(300, NEAR); assert.equal(p.drawn(a), 3200); assert.equal(p.drawn(b), 3200); assert.equal(p.maps(), maps + 1); assert.ok(p.told() > before); const told = p.told();
  for (const [distance, triangles] of [...LEVELS, ...LEVELS]) { await p.frames(20, distance); assert.equal(p.drawn(a), triangles); assert.equal(p.maps(), maps + 1); assert.equal(p.told(), told); }
  p.passes.length = 0; p.turn(); await p.frames(6); assert.deepEqual(p.passes.filter((x) => x.still).flatMap((x) => x.drawn), ['3200 0,10,0', '3200 0,10,0']);
});

void test('a part drawn finer than the level marked for its shadow fetches that one too', async (t) => {
  const p = await page(t, { by: 'far', of: [clay] }), a = p.arrives(p.thing('a')).object; await p.frames(300, NEAR); assert.equal(p.drawn(a), 3200);
  p.passes.length = 0; p.turn(); await p.frames(6); assert.deepEqual(p.passes.filter((x) => x.still).flatMap((x) => x.drawn), ['8 0,10,0']);
});
