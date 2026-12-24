import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { Unhurried } from './unhurried.ts';
import { ScenePasses } from './scene-passes.ts';
import { LookNext, registerLookPatch } from './index.ts';
import { insertShaderText } from './material-hooks.ts';
import { WorldPost } from '../WorldLook.ts';
import { arrivalMark } from '../../arrival-marks.ts';
import { setTextureRenderer } from '../../gen-mesh/texture-budget.ts';
import { setTimeout as pause } from 'node:timers/promises';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
function canvas() {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false }, ready = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? PARALLEL : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0,
    getProgramParameter: (p: object, what: number) => { if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p)) seen.held++; ready.add(p); return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; },
  };
  const gl = new Proxy(known, { get: (all, k: string) => k in all ? all[k] : k in GL ? GL[k as keyof typeof GL] : /^[A-Z]/.test(k) ? 0 : /^create/.test(k) ? () => ({}) : () => null, has: () => true });
  const dom = { width: 64, height: 64, style: {}, addEventListener() {}, removeEventListener() {}, getContext: () => gl };
  return { seen, renderer: new THREE.WebGLRenderer({ canvas: dom as unknown as HTMLCanvasElement, context: gl as unknown as WebGL2RenderingContext }) };
}
const GL = { VERSION: 0x1f02, SHADING_LANGUAGE_VERSION: 0x8b8c, SCISSOR_BOX: 0x0c10, VIEWPORT: 0x0ba2, LINK_STATUS: 0x8b82, FRAMEBUFFER_COMPLETE: 0x8cd5, ACTIVE_UNIFORMS: 0x8b86, ACTIVE_ATTRIBUTES: 0x8b89, TRIANGLES: 4 };
/** Three things of three makes, one of them seen through and drawn from both sides, in a sun that casts shadows. */
function world() {
  const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100), sun = new THREE.DirectionalLight(); camera.position.z = 5; sun.position.set(1, 3, 2); sun.castShadow = true; scene.add(sun, sun.target);
  const pane = new THREE.MeshStandardMaterial({ transparent: true, side: THREE.DoubleSide }); pane.forceSinglePass = false;
  for (const m of [new THREE.MeshStandardMaterial(), new THREE.MeshLambertMaterial(), pane]) { const o = new THREE.Mesh(new THREE.BoxGeometry(), m); o.castShadow = o.receiveShadow = true; scene.add(o); }
  return { scene, camera };
}

void test('three itself holds the page for every program in the frame that needs it first; unhurried, no draw does, and no program is linked twice', () => {
  const own = canvas(), a = world(); own.renderer.shadowMap.enabled = true; own.renderer.render(a.scene, a.camera);
  assert.ok(own.seen.held >= 4, `${own.seen.held}`); const { linked, drawn } = own.seen;

  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(), before = { draw: renderer.renderBufferDirect }; renderer.shadowMap.enabled = true;
  const frame = () => { calm.begin(scene); try { renderer.render(scene, camera); } finally { calm.end(); } return calm.count(); };
  assert.equal(calm.start(renderer), true); const left = frame(), shadows = seen.held;
  assert.equal(left, 4, 'the pane is drawn twice'); assert.ok(shadows > 0 && shadows <= 2, 'the map of the shadows is drawn whole at once'); assert.equal(seen.linked, linked, 'and all are asked for at once');
  assert.equal(frame(), 4); assert.equal(seen.held, shadows, 'nobody waits');
  seen.ready = true; seen.drawn = 0; assert.equal(frame(), 0); assert.equal(seen.drawn, drawn, 'then all of it is drawn'); assert.equal(seen.linked, linked, 'none is linked twice'); assert.equal(seen.held, shadows);

  // afterwards only what is named is left out; the rest is three's own again, and so is everything once it has ended
  const add = () => { const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); o.material.defines = { A: scene.children.length }; scene.add(o); return o.material; };
  seen.ready = false; const late = add(), at = seen.held; calm.only = new Set([late]); assert.equal(frame(), 1); assert.equal(seen.held, at);
  add(); assert.equal(frame(), 1); assert.equal(seen.held, at + 1, 'not named: waited for, and drawn');
  calm.stop(); assert.equal(renderer.renderBufferDirect, before.draw); assert.ok(!Object.hasOwn(renderer.info.programs!, 'push')); assert.equal(frame(), 0); assert.equal(seen.held, at + 2);
});

void test('what is drawn once and kept is never left out, and a renderer that cannot tell is left alone', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), calm = new Unhurried(); calm.start(renderer);
  renderer.render(scene, camera); assert.equal(calm.count(), 0); assert.ok(seen.held > 0, 'outside a turn');
  const kept = world(); calm.begin(scene); renderer.render(kept.scene, kept.camera); calm.end(); assert.equal(calm.count(), 0, 'another scene');
  calm.stop(); assert.equal(new Unhurried().start({ info: { programs: [] }, extensions: { has: () => false }, renderBufferDirect() {} } as unknown as THREE.WebGLRenderer), false);
});

void test('the passes of the picture wait for nothing either, and only while the scene is drawn is it unhurried', () => {
  const told: unknown[] = [], calm = { begin: (s: unknown) => told.push(s), end: () => told.push('end') } as unknown as Unhurried, scene = new THREE.Scene(), passes = new ScenePasses(scene, calm);
  passes.begin(); passes.end(); assert.deepEqual(told, [scene, 'end']); passes.dispose();
});

void test('the first picture: its cover stays until it is whole, nothing was held up for it, and what is not in it is asked for afterwards', async () => {
  const undo = registerLookPatch({ id: 'test-mark', order: 1, applies: () => true, patch: (shader) => insertShaderText(shader, 'fragmentShader', '#include <common>', '// marked') });
  try {
    const { seen, renderer } = canvas(), { scene, camera } = world(), post = new WorldPost(), draw = renderer.renderBufferDirect, options = { worldId: 'w', renderer, scene, available: true, worlds: { w: { bloom: { strength: 1 }, occlusion: { strength: 1 } } } };
    const behind = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); behind.position.z = 50; scene.add(behind);
    const off = new LookNext({ ...options, tier: 'full', search: '' }); assert.equal(off.asksItself(), false); assert.equal(renderer.renderBufferDirect, draw, 'without the look nothing is touched');
    const phone = new LookNext({ ...options, tier: 'phone', search: '?look=next' }); assert.equal(phone.asksItself(), false); phone.dispose();
    const look = new LookNext({ ...options, tier: 'full', search: '?look=next' }), light = { sun: scene.children[0], hemi: new THREE.HemisphereLight(), setLookScale() {} };
    const frame = () => { look.frame({ camera, light, shot: false, daylight: 1, night: 0, hour: 12, dt: 0.016, seconds: 1, target: new THREE.Vector3(), groundHeight: () => 0 } as unknown as Parameters<LookNext['frame']>[0]); post.render(renderer, scene, camera); look.collect(); };
    look.scan(scene); assert.equal(look.asksItself(), true); assert.equal(look.waiting, true);
    frame(); const { linked, held } = seen; assert.ok(linked > 8, `${linked}: the scene's and the passes'`); assert.equal(look.waiting, true);
    frame(); assert.deepEqual([seen.linked, seen.held], [linked, held], 'the second frame asks for nothing new and waits for nothing'); assert.equal(look.waiting, true);
    seen.ready = true; frame(); assert.equal(look.waiting, false); assert.deepEqual([seen.linked, seen.held], [linked, held], 'none is linked twice');
        seen.ready = false; const release = setTextureRenderer(renderer, scene, camera); arrivalMark('card-done'); await pause(60); assert.equal(seen.linked, linked + 1, 'what stands behind the camera is asked for now');
    behind.position.z = 0; frame(); frame(); assert.deepEqual([seen.linked, seen.held], [linked + 1, held], 'in view before its program is there: it isn\'t drawn yet, and nobody waits');
    seen.ready = true; seen.drawn = 0; await pause(60); assert.equal(renderer.renderBufferDirect, draw, 'all there: three\'s own again'); frame(); assert.deepEqual([seen.linked, seen.held], [linked + 1, held]); release();
    assert.equal(look.asksItself(), false, 'only once'); look.dispose(); off.dispose(); assert.equal(post.failed, false);
  } finally { undo(); }
});
