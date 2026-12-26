// #10212: while the world is still being built, the programs of what stands already and will be seen are asked for, a few at a time.
import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { MotionInstancer } from '../../MotionInstancer.ts';
import { aheadNotes, askAhead } from './ask-ahead.ts';
import { FirstPicture } from './first-picture.ts';
import { Strewn } from './ground/strewn.ts';
import './groups/ground.ts';
import { lookFrames, registerLookPatch } from './registry.ts';
import { LookNext } from './runtime.ts';
import { adoptInstance } from '../../gen-mesh/glb-instances.ts';
import { assetShown, modelPlace, modelRead, planEager } from '../../gen-mesh/lazy-assets.ts';

const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4 };
/** three's own renderer on a canvas that counts. A program is ready once `make` has made it. */
function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, most: 0 }, line: object[] = [], ready = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const make = (n = Infinity) => { while (n-- > 0 && line.length) ready.add(line.shift()!); };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: (p: object) => { seen.linked++; line.push(p); seen.most = Math.max(seen.most, line.length); }, getAttribLocation: () => 0,
    getProgramParameter: (p: object, what: number) => { if (what === 0x91b1) return ready.has(p); if (what === 0x8b82) { if (!ready.has(p)) seen.held++; return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, make, line, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const box = new THREE.BoxGeometry(), kind = (i: number) => { const m = new THREE.MeshStandardMaterial(); m.defines = { ...m.defines, KIND: i }; return m; };
const thing = (m: THREE.Material, x = 0, y = 0, z = 0) => { const o = new THREE.Mesh(box, m); o.position.set(x, y, z); return o; };
const pause = (ms: number) => new Promise((r) => { setTimeout(r, ms); });
const until = async (done: () => boolean) => { for (let i = 0; i < 60 && !done(); i++) await pause(20); };
function begin(t: { after(fn: () => void): void }) {
  const all = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), sun = new THREE.DirectionalLight(), state = { going: true, view: camera as THREE.Camera | null, dressed: [] as string[], round: 0, instead: (_m: THREE.Material): THREE.Material | null => null };
  camera.position.z = 20; camera.updateMatrixWorld(); scene.add(sun); const notes = aheadNotes();
  const run = askAhead({ renderer: all.renderer, scene, view: () => state.view, dress: (m) => { state.dressed.push(m.name); if (m.userData.dressed) return; m.userData.dressed = true; m.defines = { ...m.defines, LOOK: '' }; m.needsUpdate = true; }, going: () => state.going, round: () => state.round, notes, instead: (m) => state.instead(m) });
  t.after(() => { state.going = false; });
  return { ...all, scene, camera, sun, state, notes, end: async () => { state.going = false; await run; } };
}
/** The page's first picture as the look draws it, until nothing is left out. */
function firstPicture({ renderer, scene, camera, make }: Pick<ReturnType<typeof begin>, 'renderer' | 'scene' | 'camera' | 'make'>) {
  const first = new FirstPicture(); assert.ok(first.attach(renderer) && first.start()); let n = 0;
  for (; n < 30 && first.waiting; n++) { first.frame(); first.drawing(scene); renderer.render(scene, camera); first.over(); make(); } assert.ok(n < 30); first.detach();
}

void test('what is built meanwhile is dressed and asked for once, some at a time, nobody waits, and the first picture needs no other program', async (t) => {
  const w = begin(t), { seen, scene, make, line } = w;
  for (let i = 0; i < 20; i++) scene.add(thing(kind(i), i / 2 - 5)); await until(() => line.length >= 16); await pause(100);
  assert.equal(line.length, 16, 'some with the driver, however long it takes'); await pause(100); assert.equal(line.length, 16);
  make(2); await until(() => line.length === 16); assert.equal(seen.linked, 18, 'as many again as are through');
  const same = kind(99); scene.add(thing(same, 1), thing(same, 2), thing(kind(98), 0, 1)); for (let i = 0; i < 30 && seen.linked < 22; i++) { make(); await pause(40); } await pause(120);
  assert.deepEqual([seen.linked, seen.held, seen.drawn, seen.most <= 16], [22, 0, 0, true], 'each once'); make(); await w.end();
  firstPicture(w); assert.deepEqual([seen.linked, seen.held], [22, 0], 'asked for in vain: none; missing: none'); assert.ok(seen.drawn >= 23);
});

void test('only what the first view shows is asked for: not what is beside or behind it, hidden, or a pool without a thing in view; and nothing before the view is known', async (t) => {
  const w = begin(t), { seen, scene, state, make } = w; state.view = null;
  const pool = new THREE.InstancedMesh(box, kind(7), 4), at = new THREE.Matrix4(); pool.frustumCulled = false; pool.count = 1; pool.setMatrixAt(0, at.makeTranslation(500, 0, 0)); const empty = new THREE.InstancedMesh(box, kind(8), 4); empty.frustumCulled = false; empty.count = 0;
  const unused = new THREE.InstancedMesh(box, kind(9), 4); unused.frustumCulled = false; unused.setMatrixAt(0, at.makeScale(0, 0, 0)); unused.count = 1;
  const hidden = new THREE.Group(); hidden.visible = false; hidden.add(thing(kind(3))); scene.add(thing(kind(0)), thing(kind(1), 300), thing(kind(2), 0, 0, 60), hidden, pool, empty, unused);
  await pause(150); assert.equal(seen.linked, 0); state.view = w.camera; await until(() => seen.linked > 0); await pause(120); assert.equal(seen.linked, 1);
  pool.count = 2; pool.setMatrixAt(1, at.makeTranslation(2, 0, 0)); hidden.visible = true; await until(() => seen.linked === 3); assert.equal(seen.linked, 3, 'one of them is in view now'); make(); await w.end();
  const far = thing(kind(4)); scene.add(far); await pause(100); assert.equal(seen.linked, 3, 'the world stands: nothing more');
});

void test('a thing is looked for where it stands now, and nothing is written to it: its size is not known for good while it is being built', async (t) => {
  const w = begin(t), { seen, scene } = w, group = new THREE.Group(), still = thing(kind(0)), geometry = new THREE.BoxGeometry(); still.geometry = geometry; group.add(still);
  group.position.x = 500; group.updateMatrixWorld(); for (const o of [group, still]) o.matrixAutoUpdate = false; group.matrix.makeTranslation(3, 0, 0); group.matrixWorldNeedsUpdate = true; // moved while frozen: what three last worked out for it is out of date
  const pool = new THREE.InstancedMesh(geometry, kind(1), 2); pool.setMatrixAt(0, new THREE.Matrix4()); group.add(pool); scene.add(group); await until(() => seen.linked === 2); assert.equal(seen.linked, 2); await w.end();
  assert.deepEqual([geometry.boundingSphere, geometry.boundingBox, pool.boundingSphere], [null, null, null]); assert.deepEqual([group.matrixWorldNeedsUpdate, still.matrixWorld.elements[12]], [true, 500], 'three works that out itself');
});

void test('what changes meanwhile gets the program it needs, the early one was in vain and is counted; a light more asks for all of them again', async (t) => {
  const w = begin(t), { seen, scene, make } = w, a = kind(0), b = kind(1); scene.add(thing(a), thing(b, 1)); await until(() => seen.linked === 2); make();
  a.map = new THREE.DataTexture(new Uint8Array(4), 1, 1); a.needsUpdate = true; await until(() => seen.linked === 3); assert.equal(seen.linked, 3); make();
  scene.add(new THREE.PointLight()); await until(() => seen.linked === 5); assert.equal(seen.linked, 5); make(); await w.end();
  b.map = a.map; b.needsUpdate = true; firstPicture(w); assert.equal(seen.held, 0); assert.equal(seen.linked, 6, 'the picture asks for the one that changed last');
  const now = new Set([a, b].map((m) => (w.renderer.properties as unknown as { get(m: object): { currentProgram: object } }).get(m).currentProgram)), early = (w.renderer.info.programs as object[]).slice(0, 5);
  assert.equal(early.filter((p) => !now.has(p)).length, 4, 'of five asked for early four were in vain: for a picture more, and for a light more');
});

void test('the look asks ahead until the first frame begins, also while a world that stands waits for its data; then every material is looked at anew, for some patches go by what came to it later', async (t) => {
  const off = registerLookPatch({ id: 'test-late', order: 1, applies: (m) => !!(m as THREE.MeshStandardMaterial).map, patch: (s) => { s.fragmentShader += '//late'; return true; } });
  try {
    for (const [tier, on] of [['full', true], ['phone', true], ['full', false]] as const) {
      const { seen, make, renderer } = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), m = new THREE.MeshStandardMaterial(); let views = 0; camera.position.z = 20; camera.updateMatrixWorld();
      const look = new LookNext({ worldId: 'w', tier, search: '', renderer, scene, available: true, on, worlds: { w: {} }, firstView: () => { views++; return camera; } }); const sun = new THREE.DirectionalLight(); scene.add(sun, thing(m)); t.after(() => look.dispose());
      if (!on || tier === 'phone') { await pause(150); assert.deepEqual([seen.linked, views], [0, 0], 'phones and pages without the look: nothing changes'); look.dispose(); continue; }
      await until(() => seen.linked > 0); make(); assert.equal(seen.linked, 1); m.map = new THREE.DataTexture(new Uint8Array(4), 1, 1); // and nobody says so: needsUpdate comes with the dress
      look.scan(scene); const next = thing(kind(5), 1); scene.add(next); await until(() => seen.linked === 2); assert.equal(seen.linked, 2, 'it stands, and its first data are still to come'); make();
      look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); renderer.render(scene, camera); look.collect();
      assert.match(m.customProgramCacheKey(), /test-late/, 'dressed as if for the first time'); assert.doesNotMatch((next.material as THREE.Material).customProgramCacheKey(), /test-late/);
      const { linked } = seen; assert.equal(linked, 3, 'the one that was dressed too early is asked for once more, by the draw'); scene.add(thing(kind(6))); await pause(160); assert.equal(seen.linked, linked, 'from here on the frames ask'); look.dispose();
    }
  } finally { off(); }
});

void test('a pool that got its places later is looked at again, and when the world stands everything that was out of the picture; what only throws a shadow is never asked for', async (t) => {
  const w = begin(t), { seen, scene, state, make } = w, at = new THREE.Matrix4(), pool = new THREE.InstancedMesh(box, kind(0), 8), late = thing(kind(1)), proxy = thing(kind(2)); proxy.userData.shadowProxy = true;
  pool.count = 1; pool.setMatrixAt(0, at.makeScale(0, 0, 0)); late.scale.setScalar(0); scene.add(pool, late, proxy); await pause(200); assert.equal(seen.linked, 0, 'nothing has a size yet');
  pool.setMatrixAt(0, at.makeTranslation(1, 0, 0)); pool.instanceMatrix.needsUpdate = true; late.scale.setScalar(1); await until(() => seen.linked > 0); await pause(120); assert.equal(seen.linked, 1, 'the pool, at the same count'); make();
  state.round++; await until(() => seen.linked > 1); await pause(120); assert.equal(seen.linked, 2, 'and what grew to its size'); make(); await w.end();
});

void test('where the look will put its own material on a thing, that one is asked for and not the page\'s; the copy made later finds the program', async (t) => {
  const w = begin(t), { seen, scene, state, make } = w, page = kind(0), copy = () => { const m = page.clone(); m.defines = { ...m.defines, OWN: '' }; return m; }, o = thing(page); let copies = 0; state.instead = (m) => m === page ? (copies++, copy()) : null;
  scene.add(o); await until(() => seen.linked > 0); await pause(150); make(); assert.deepEqual([seen.linked, copies], [1, 1], 'once'); await w.end();
  o.material = copy(); o.material.defines = { ...o.material.defines, LOOK: '' }; firstPicture(w); assert.deepEqual([seen.linked, seen.held], [1, 0], 'no other program');
});

void test('the ground: a copy as the look will wear it is asked for before the first frame, the page\'s own stays as it is and may still get its picture', async (t) => {
  const { seen, make, renderer } = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), m = new THREE.MeshStandardMaterial(), o = thing(m), sun = new THREE.DirectionalLight(); m.name = 'x:ground'; camera.position.z = 20; camera.updateMatrixWorld(); scene.add(sun, o);
  const gone: string[] = [], look = new LookNext({ worldId: 'w', tier: 'full', search: '', renderer, scene, available: true, on: true, worlds: { w: { ground: { of: ['x:ground'] } } }, firstView: () => camera }); t.after(() => look.dispose());
  const own = () => (renderer.info.programs as unknown as { type: string; cacheKey: string }[]).filter((p) => p.type === 'MeshStandardMaterial'); await until(() => own().length > 0); make(); await pause(150); make(); assert.equal(own().length, 1, 'once'); assert.match(own()[0].cacheKey, /ground/); assert.equal(seen.held, 0); assert.equal(o.material, m, 'not swapped'); assert.doesNotMatch(m.customProgramCacheKey(), /ground/, 'and not dressed');
  const ground = lookFrames().find((f) => f.id === 'ground')!, ctx = { record: look.record, tier: 'full' as const }, trial = ground.ahead!(m, o, ctx)!; trial.addEventListener('dispose', () => { gone.push('trial'); });
  assert.notEqual(trial, m); assert.equal(trial.name, 'look ground'); assert.equal(ground.ahead!(trial, o, ctx), null, 'nor a copy of a copy'); assert.equal(ground.ahead!(kind(3), thing(kind(3)), ctx), null, 'nor anything else'); assert.equal(ground.ahead!(m, o, { ...ctx, tier: 'phone' }), null);
  look.dispose(); assert.deepEqual(gone, ['trial'], 'the look goes, and the copies with it');
});

void test('#10877: behind the cover, while the driver is at the last programs and no frame is drawn, a model that comes is dressed and asked for at once; what a frame has asked for is not asked for again; and nothing more once the picture is whole', async (t) => {
  const { seen, make, line, renderer } = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), sun = new THREE.DirectionalLight(), dressed: string[] = []; camera.position.z = 20; camera.updateMatrixWorld(); scene.add(sun);
  const off = registerLookPatch({ id: 'test-model', order: 1, applies: (m) => m.name === 'model', enter: (m) => { dressed.push(m.name); }, patch: (s) => { s.fragmentShader += '//model'; return true; } }); let done = true;
  Object.assign(renderer.getContext(), { SYNC_STATUS: 1, UNSIGNALED: 2, fenceSync: () => ({}), getSyncParameter: () => done ? 3 : 2 });
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '', renderer, scene, available: true, on: true, worlds: { w: {} }, firstView: () => camera }), first = (look as unknown as { first: FirstPicture }).first; t.after(() => { off(); look.dispose(); });
  const frame = () => { look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); if (look.rest()) return false; first.drawing(scene); renderer.render(scene, camera); look.collect(); return true; };
  scene.add(thing(kind(0)), thing(kind(1), 1)); assert.ok(first.start()); frame(); assert.equal(seen.linked, 2, 'the first frame asks'); await pause(160); assert.equal(seen.linked, 2, 'and nobody a second time');
  make(); done = false; frame(); assert.equal(frame(), false, 'the driver is at them: no frame');
  const m = kind(2); m.name = 'model'; const model = thing(m, 2); scene.add(model); await until(() => line.length > 0); assert.equal(frame(), false); assert.deepEqual([seen.linked, dressed.length > 0, seen.held], [3, true, 0], 'asked for all the same, dressed'); assert.match(m.customProgramCacheKey(), /test-model/);
  camera.position.x = 200; frame(); scene.add(thing(kind(7), 4), thing(kind(8), 200)); await until(() => line.length > 1); await pause(160); assert.equal(seen.linked, 4, 'the camera has begun to follow someone: what is there now is in the picture, and not what was'); camera.position.x = 0; scene.remove(...scene.children.slice(-2));
  make(); done = true; for (let i = 0; i < 20 && look.waiting; i++) { frame(); make(); await pause(30); } assert.equal(look.waiting, false); assert.deepEqual([seen.linked, seen.held], [4, 0], 'and that was the right one');
  scene.add(thing(kind(3), 3)); await pause(160); assert.equal(seen.linked, 4);
});

void test('#10877: a model of the first view whose pictures are still on their way is asked for as it will stand: under the name of its thing, or as the pool of its equals; when it stands nothing is asked for again, and the look decides anew', async (t) => {
  const { seen, make, renderer } = canvas(), scene = new THREE.Scene(), world = new THREE.Group(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), sun = new THREE.DirectionalLight(); camera.position.z = 20; camera.updateMatrixWorld(); scene.add(sun, world);
  const under = (o: THREE.Object3D | null) => { for (; o; o = o.parent) if (o.name === 'mesh tower') return true; return false; }, off = registerLookPatch({ id: 'test-tower', order: 1, applies: (_m, o) => under(o), patch: (s) => { s.fragmentShader += '//tower'; return true; } });
  const TOWER = 'a'.repeat(64), CUP = 'b'.repeat(64), SHED = 'c'.repeat(64), def = (ref: string) => ({ ref, make: { kind: 'mesh', asset: ref }, size: { box: [1, 1, 1] } }) as never;
  mock.timers.enable({ apis: ['setTimeout'] }); planEager({ entities: [TOWER, CUP, SHED].map((id) => ({ id, def: id })) as never, assetBytes: { [TOWER]: 1, [CUP]: 1, [SHED]: 1 } }, def, () => [0, 0]); mock.timers.reset(); // it is to wait for nobody's half minute
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '', renderer, scene, available: true, on: true, worlds: { w: {} }, firstView: () => camera }), { first } = look as unknown as { first: FirstPicture }; t.after(() => { off(); look.dispose(); mock.timers.enable({ apis: ['setTimeout'] }); planEager({ entities: [] }, () => undefined, () => null); mock.timers.reset(); });
  const holder = (name: string) => { const g = new THREE.Group(); g.name = `mesh ${name}`; world.add(g); return g; }, file = (m: THREE.Material) => { const g = new THREE.Group(); g.add(thing(m)); return g; }, glaze = kind(1), clay = kind(2);
  const tower = holder('tower'), cups = [holder('cup'), holder('cup')], ofTower = file(glaze), ofCup = file(clay); modelPlace(TOWER, tower, [1, 1, 1], true); for (const c of cups) modelPlace(CUP, c, [1, 1, 1], true); await pause(120); const own = () => (renderer.info.programs as unknown as { type: string }[]).filter((p) => p.type === 'MeshStandardMaterial').length; assert.equal(own(), 0, 'no file yet');
  const shed = holder('shed'); shed.position.x = 300; modelPlace(SHED, shed, [1, 1, 1], true); modelRead(SHED, file(kind(3)), true); // out of the picture: never asked for
  modelRead(TOWER, ofTower, true); modelRead(CUP, ofCup, true); await until(() => own() === 2); await pause(160); assert.deepEqual([own(), seen.held, ofTower.parent, ofCup.parent], [2, 0, null, null], 'each once'); assert.match(glaze.customProgramCacheKey(), /test-tower/); make();
  tower.add(ofTower); assetShown(TOWER); for (const [i, c] of cups.entries()) { const copy = i ? ofCup.clone() : ofCup; c.add(copy); assetShown(CUP); adoptInstance(CUP, c, copy); } await pause(160);
  const frame = () => { look.frame({ camera, light: { sun, hemi: new THREE.HemisphereLight(), baked: null, setSkyShare() {}, setLookScale() {} } as never, daylight: 1, night: 0, hour: 12, dt: 0.1, seconds: 0, target: new THREE.Vector3(), shot: false, groundHeight: () => null }); if (look.rest()) return; first.drawing(scene); renderer.render(scene, camera); look.collect(); };
  assert.ok(first.start()); for (let i = 0; i < 20 && look.waiting; i++) { frame(); make(); await pause(20); } assert.equal(look.waiting, false); assert.ok(scene.getObjectByProperty('isInstancedMesh', true)); assert.deepEqual([own(), seen.held], [2, 0], 'the picture needs no other program');
  tower.name = 'mesh well'; look.values({}); frame(); assert.doesNotMatch(glaze.customProgramCacheKey(), /test-tower/, 'by where it stands');
});

void test('strewn rocks: the stone that the look puts in their place is asked for, once for all of them, and not what the page gave them; the first frame finds the program', async (t) => {
  const { seen, make, renderer } = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), at = new THREE.Matrix4(); camera.position.z = 20; camera.updateMatrixWorld();
  const pools = [0, 1].map((k) => { const pool = new THREE.InstancedMesh(box, kind(k), 3); pool.name = `scatter:rocks:${k}`; for (let i = 0; i < 3; i++) { pool.setMatrixAt(i, at.makeTranslation(i * 2, k * 2, 0)); pool.setColorAt(i, new THREE.Color(0.8, 0.5, 0.4)); } return pool; }), worn = pools.map((p) => p.material); scene.add(new THREE.DirectionalLight(), ...pools);
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '', renderer, scene, available: true, on: true, worlds: { w: { ground: { of: ['x:ground'], rocks: ['scatter:rocks*'] } } }, firstView: () => camera }); t.after(() => look.dispose());
  const own = () => (renderer.info.programs as unknown as { type: string; cacheKey: string }[]).filter((p) => p.type === 'MeshStandardMaterial'); await until(() => own().length > 0); make(); await pause(150); make(); assert.equal(own().length, 1, 'one for both'); assert.deepEqual(pools.map((p) => p.material), worn, 'and nobody wears it yet');
  const strewn = new Strewn(); t.after(() => strewn.dispose()); assert.equal(strewn.dress(pools, [], ['#805030']), false); look.scan(scene); assert.equal((pools[0].material as THREE.Material).name, 'look ground strewn'); // as the first frame does
  const { linked } = seen; renderer.compile(scene, camera); assert.deepEqual([seen.linked, own().length, seen.held], [linked, 1, 0], 'no other program');
});

void test('what moves is drawn by a pool that gets its places with the first frame: the pool\'s program is asked for where its originals are, and not the originals\'', async (t) => {
  const w = begin(t), { seen, scene, make } = w, pools = new MotionInstancer(), moving = thing(kind(0)), beside = thing(kind(1), 500); scene.add(pools.group, moving, beside); assert.deepEqual([pools.track(moving), pools.track(beside)], [1, 1]);
  await until(() => seen.linked > 0); await pause(150); make(); assert.equal(seen.linked, 1, 'one: nothing for the original, nor for what is out of the picture'); await w.end();
  pools.sync(); firstPicture(w); assert.deepEqual([seen.linked, seen.held], [1, 0], 'and the first frame needs no other'); assert.ok(seen.drawn > 0);
});

void test('one request does not go through the whole scene for its lights, and has them all the same', async (t) => {
  const w = begin(t), { seen, scene, notes, make } = w, far = new THREE.Object3D(); let reads = 0; Object.defineProperty(far, 'visible', { get: () => { reads++; return true; } });
  scene.add(far, new THREE.PointLight()); for (let i = 0; i < 5; i++) scene.add(thing(kind(i), i - 2)); await until(() => seen.linked === 5); await pause(120); make(); await w.end();
  assert.deepEqual([notes.asked, notes.made], [5, 5]); assert.equal(reads, notes.turns, 'once a turn, by the walk'); assert.ok(!Object.hasOwn(scene, 'traverseVisible'), 'the scene is as it was');
  firstPicture(w); assert.deepEqual([seen.linked, seen.held], [5, 0], 'the programs are those of the sun and the lamp');
});
