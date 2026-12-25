// #10212: while the world is still being built, the programs of what stands already and will be seen are asked for, a few at a time.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { askAhead } from './ask-ahead.ts';
import { FirstPicture } from './first-picture.ts';
import { registerLookPatch } from './registry.ts';
import { LookNext } from './runtime.ts';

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
  const all = canvas(), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 1000), sun = new THREE.DirectionalLight(), state = { going: true, view: camera as THREE.Camera | null, dressed: [] as string[] };
  camera.position.z = 20; camera.updateMatrixWorld(); scene.add(sun);
  const run = askAhead({ renderer: all.renderer, scene, view: () => state.view, dress: (m) => { state.dressed.push(m.name); if (m.userData.dressed) return; m.userData.dressed = true; m.defines = { ...m.defines, LOOK: '' }; m.needsUpdate = true; }, going: () => state.going });
  t.after(() => { state.going = false; });
  return { ...all, scene, camera, sun, state, end: async () => { state.going = false; await run; } };
}
/** The page's first picture as the look draws it, until nothing is left out. */
function firstPicture({ renderer, scene, camera, make }: Pick<ReturnType<typeof begin>, 'renderer' | 'scene' | 'camera' | 'make'>) {
  const first = new FirstPicture(); assert.ok(first.attach(renderer) && first.start()); let n = 0;
  for (; n < 30 && first.waiting; n++) { first.frame(); first.drawing(scene); renderer.render(scene, camera); first.over(); make(); } assert.ok(n < 30); first.detach();
}

void test('what is built meanwhile is dressed and asked for once, a few at a time, nobody waits, and the first picture needs no other program', async (t) => {
  const w = begin(t), { seen, scene, make, line } = w;
  for (let i = 0; i < 10; i++) scene.add(thing(kind(i), i - 5)); await pause(200);
  assert.equal(line.length, 6, 'a few with the driver, however long it takes'); await pause(100); assert.equal(line.length, 6);
  make(2); await until(() => line.length === 6); assert.equal(seen.linked, 8, 'as many again as are through');
  const same = kind(99); scene.add(thing(same, 1), thing(same, 2), thing(kind(98), 0, 1)); for (let i = 0; i < 30 && seen.linked < 12; i++) { make(); await pause(40); } await pause(120);
  assert.deepEqual([seen.linked, seen.held, seen.drawn, seen.most <= 6], [12, 0, 0, true], 'each once'); make(); await w.end();
  firstPicture(w); assert.deepEqual([seen.linked, seen.held], [12, 0], 'asked for in vain: none; missing: none'); assert.ok(seen.drawn >= 13);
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
