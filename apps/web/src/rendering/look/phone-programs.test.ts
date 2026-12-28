// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/rendering/look/phone-programs.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { arrivalMark } from '../../arrival-marks.ts';
import { comesNew, takesPlace } from '../newly-come.ts';
import { CARD_WAITS_MS, ON_A_COMPUTER, PhonePrograms } from './phone-programs.ts';

/** three's own renderer over a canvas that only keeps count: programs linked, how often the page was held for one that was not ready, draws. */
function canvas(parallel = true) {
  const seen = { linked: 0, held: 0, drawn: 0, ready: false, askedGone: 0 }, ready = new WeakSet<object>(), gone = new WeakSet<object>(), PARALLEL = { COMPLETION_STATUS_KHR: 0x91b1 };
  const known: Record<string, unknown> = {
    getContextAttributes: () => ({ alpha: true, depth: true }), getExtension: (name: string) => name === 'KHR_parallel_shader_compile' ? parallel ? PARALLEL : null : name === 'EXT_color_buffer_float' ? {} : null, getInternalformatParameter: () => new Int32Array([4]), isContextLost: () => false,
    getParameter: (what: number) => what === 0x1f02 ? 'WebGL 2.0' : what === 0x8b8c ? 'WebGL GLSL ES 3.00' : what === 0x0c10 || what === 0x0ba2 ? new Int32Array(4) : 16,
    getShaderPrecisionFormat: () => ({ precision: 23, rangeMin: 127, rangeMax: 127 }), getShaderInfoLog: () => '', getProgramInfoLog: () => '', getError: () => 0, checkFramebufferStatus: () => 0x8cd5,
    linkProgram: () => { seen.linked++; }, getAttribLocation: () => 0,
    deleteProgram: (p: object) => { gone.add(p); },
    getProgramParameter: (p: object, what: number) => { if (gone.has(p)) { seen.askedGone++; return null; } if (what === 0x91b1) { if (seen.ready) ready.add(p); return ready.has(p); } if (what === 0x8b82) { if (!ready.has(p) && !seen.ready) seen.held++; ready.add(p); return true; } return 0; },
    drawElements: () => { seen.drawn++; }, drawArrays: () => { seen.drawn++; }, drawElementsInstanced: () => { seen.drawn++; },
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


/** A page's frame: the draw between `before` and `after`. False: nothing was drawn. */
const framesOf = (p: PhonePrograms, renderer: THREE.WebGLRenderer, scene: THREE.Scene, camera: THREE.Camera) => () => { if (p.before()) return false; renderer.render(scene, camera); p.after(); return true; };

void test('behind the card no draw waits for a program; the card waits for the first whole picture, and goes with it', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), frame = framesOf(p, renderer, scene, camera), draw = renderer.renderBufferDirect;
  assert.equal(p.waiting, false, 'before its start the card waits for nothing here'); assert.equal(p.start(), true);
  for (let i = 0; i < 4; i++) frame(); assert.ok(seen.linked >= 3, 'all asked for'); assert.deepEqual([seen.held, seen.drawn, p.waiting], [0, 0, true]);
  seen.ready = true; let n = 0; while (p.waiting && n < 12) { frame(); n++; } assert.ok(n < 6, `${n} frames`); assert.equal(seen.held, 0, 'nobody ever waited');
  p.dispose(); assert.equal(renderer.renderBufferDirect, draw); assert.equal(p.waiting, false);
});

void test('a program that never comes holds the card for so long at most, and then the page goes on', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now); t.mock.method(console, 'warn', () => {});
  const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), frame = framesOf(p, renderer, scene, camera); p.start();
  const from = now; while (p.waiting && now < 60_000) { frame(); now += 50; } assert.ok(now - from <= CARD_WAITS_MS + 200, `${now - from} ms`); assert.ok(seen.drawn > 0, 'with a whole picture'); p.dispose();
});

void test('a second start behind the same card: a computer counts from the first one, a phone anew', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now); t.mock.method(console, 'warn', () => {});
  for (const [what, options, again, most] of [['a computer', ON_A_COMPUTER, 7000, ON_A_COMPUTER.longest + 500], ['a phone', {}, 2500, 2500 + CARD_WAITS_MS + 200]] as const) {
    const { renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera, undefined, options), frame = framesOf(p, renderer, scene, camera), from = now; p.start();
    while (now - from < again) { frame(); now += 50; } assert.equal(p.waiting, true, what); p.start();
    while (p.waiting && now - from < 60_000) { frame(); now += 50; } assert.ok(now - from <= most, `${what}: ${now - from} ms`); if (what === 'a phone') assert.ok(now - from > again + CARD_WAITS_MS, `${now - from} ms`); p.dispose();
  }
});

void test('the card stays a moment more for Souls who are still plain markers, so long at most, and for nobody once it was let go', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  for (const dressMs of [0, 1000]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera, undefined, { dressMs }), frame = framesOf(p, renderer, scene, camera); assert.equal(p.holds(3), false, 'before its start'); p.start(); assert.equal(p.holds(0), true, 'the picture is not whole');
    seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame(); assert.equal(p.waiting, false); assert.equal(p.holds(3), dressMs > 0); assert.equal(p.bodies, dressMs ? 4 : 1, 'more bodies a frame while the card waits for them'); now += 900; assert.equal(p.holds(1), dressMs > 0); now += 101; assert.equal(p.holds(1), false); assert.equal(p.bodies, 1); assert.equal(p.holds(5), false); p.dispose();
  }
});

void test('after the card a thing that comes new appears when its program is there, and holds nothing up; what was seen stays', () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), frame = framesOf(p, renderer, scene, camera); p.start(); seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame(); assert.equal(p.waiting, false);
  seen.ready = false; seen.drawn = 0; frame(); const before = seen.drawn; assert.ok(before > 0);
  const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); comesNew(o); scene.add(o); seen.drawn = 0; frame(); assert.deepEqual([seen.drawn, seen.held], [before, 0], 'the others are drawn, it is not');
  seen.ready = true; let most = 0; for (let i = 0; i < 6; i++) { seen.drawn = 0; frame(); most = Math.max(most, seen.drawn); } assert.equal(most, before + 1); assert.equal(seen.held, 0); p.dispose();
});

/** A second place, 60 m on, with things of six makes that nobody marked. */
function second(scene: THREE.Scene) {
  const make = [THREE.MeshPhongMaterial, THREE.MeshToonMaterial, THREE.MeshMatcapMaterial, THREE.MeshNormalMaterial, THREE.MeshBasicMaterial, THREE.MeshPhysicalMaterial], all = make.map((M) => new THREE.Mesh(new THREE.BoxGeometry(), new M()));
  for (const o of all) { o.position.z = 60; scene.add(o); } return all;
}
void test('a cut to a place never seen: no frame waits for a program, one at most begins in each, and all of it comes', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  const { seen, renderer } = canvas(), { scene, camera } = world(), all = second(scene), p = new PhonePrograms(renderer, scene, camera), draw = framesOf(p, renderer, scene, camera), frame = () => { draw(); now += 50; };
  camera.far = 20; (camera as THREE.PerspectiveCamera).updateProjectionMatrix(); p.start(); seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame(); assert.equal(p.waiting, false);
  seen.ready = false; camera.position.z = 65; seen.drawn = 0; for (let i = 0; i < 10; i++) frame(); assert.deepEqual([seen.drawn, seen.held], [0, 0], 'left out while their programs are made');
  seen.ready = true; let had = 0; for (let i = 0; i < 40 && had < all.length; i++) { seen.drawn = 0; frame(); assert.ok(seen.drawn - had <= 2, `${seen.drawn - had} came in one frame`); had = seen.drawn; } assert.equal(had, all.length); assert.equal(seen.held, 0);
  seen.ready = false; all[0].material = new THREE.MeshLambertMaterial({ fog: false, flatShading: true, side: THREE.BackSide }) as never; seen.drawn = 0; frame(); assert.equal(seen.held, 1, 'what was seen there is never left out'); p.dispose();
});
void test('without a cut the page waits for what nobody marked, and after one for what takes the place of something seen', () => {
  for (const cut of [false, true]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), frame = framesOf(p, renderer, scene, camera); p.start(); seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame();
    seen.ready = false; const o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); if (cut) { takesPlace(o); camera.position.z = 14; } scene.add(o); frame(); assert.equal(seen.held, 1); p.dispose();
  }
});

void test('after a cut nothing that was seen goes: what is put in its place later is waited for', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  for (const cut of [false, true]) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), draw = framesOf(p, renderer, scene, camera), frame = () => { seen.drawn = 0; draw(); now += 100; return seen.drawn; };
    p.start(); seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame(); if (cut) camera.position.z = 14; frame(); const whole = frame();
    const old = scene.children.find((o) => (o as THREE.Mesh).isMesh)!, merged = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); seen.ready = false; old.visible = false; scene.add(merged); // nobody marked it
    for (let i = 0; i < 5; i++) assert.equal(frame(), whole, `cut ${cut}, frame ${i}`); assert.equal(seen.held, 1); p.dispose();
  }
});
void test('cut after cut: what waits is left out for six seconds at most, once, and a Soul never', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now);
  for (const [soul, marked, most] of [[false, false, 6200], [false, true, 6200], [true, false, 0]] as const) {
    const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), draw = framesOf(p, renderer, scene, camera), frame = () => { seen.drawn = 0; draw(); now += 100; return seen.drawn; };
    p.start(); seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame(); const whole = frame(); seen.ready = false;
    const body = new THREE.Group(), o = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshPhongMaterial()); if (soul) body.userData.bodyModel = 'someone'; if (marked) comesNew(body); body.add(o); scene.add(body);
    const from = now; let gone = 0; for (let k = 0; k < 300; k++) { if (k % 40 === 0) camera.position.z = camera.position.z === 5 ? 14 : 5; if (frame() === whole) gone = now - from; } // its program never comes, a cut every 4 s
    assert.ok(gone <= most, `left out for ${gone} ms`); assert.ok(soul || gone > 5000); assert.equal(seen.held, 1); p.dispose();
  }
});

// here the card goes, once for a page: tests of what happens behind it stand above
void test('four bodies a frame only while the card covers the page on a computer: never before its start, on a phone, once the Souls are dressed, or when the card went some other way', () => {
  const of = (options: { dressMs?: number }) => { const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera, undefined, options); return { seen, p, frame: framesOf(p, renderer, scene, camera) }; };
  const phone = of({}); phone.p.start(); assert.equal(phone.p.waiting, true); assert.equal(phone.p.bodies, 1, 'a phone'); phone.p.dispose();
  const dressed = of({ dressMs: 60_000 }); assert.equal(dressed.p.bodies, 1, 'before its start'); dressed.p.start(); assert.equal(dressed.p.bodies, 4);
  dressed.seen.ready = true; for (let i = 0; i < 12 && dressed.p.waiting; i++) dressed.frame(); assert.equal(dressed.p.holds(1), true); assert.equal(dressed.p.bodies, 4);
  assert.equal(dressed.p.holds(0), false, 'the card may go'); for (let i = 0; i < 5; i++) { assert.equal(dressed.p.bodies, 1, 'from this very frame on'); dressed.frame(); assert.equal(dressed.p.holds(9), false); } dressed.p.dispose();
  const other = of({ dressMs: 60_000 }); other.p.start(); assert.equal(other.p.waiting, true); assert.equal(other.p.bodies, 4);
  arrivalMark('card-done'); assert.equal(other.p.waiting, true); assert.equal(other.p.bodies, 1, 'the page shows'); other.p.dispose();
});

void test('once the card is gone what was out of the picture is linked beside the page, until the page ends', async () => {
  const { seen, renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera), frame = framesOf(p, renderer, scene, camera), behind = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial()); behind.position.z = 50; scene.add(behind);
  p.start(); seen.ready = true; for (let i = 0; i < 12 && p.waiting; i++) frame(); const { linked } = seen; arrivalMark('card-done'); await new Promise((r) => { setTimeout(r, 300); }); assert.ok(seen.linked > linked); assert.equal(seen.held, 0); p.dispose();
});

void test('a browser that cannot tell whether a program is ready: nothing is changed, the scene is linked as ever', () => {
  const { renderer } = canvas(false), { scene, camera } = world(), draw = renderer.renderBufferDirect, p = new PhonePrograms(renderer, scene, camera);
  assert.equal(p.start(), false); assert.equal(renderer.renderBufferDirect, draw); assert.equal(p.waiting, false); assert.equal(p.before(), false); p.after();
});

void test('a computer: a start once the card is gone (the scene changed) counts anew, not from behind the card long ago', (t) => {
  let now = 1000; t.mock.method(performance, 'now', () => now); t.mock.method(console, 'warn', () => {}); arrivalMark('card-done');
  const { renderer } = canvas(), { scene, camera } = world(), p = new PhonePrograms(renderer, scene, camera, undefined, ON_A_COMPUTER), frame = framesOf(p, renderer, scene, camera);
  const waits = () => { const from = now; p.start(); while (p.waiting && now - from < 60_000) { frame(); now += 50; } return now - from; };
  const first = waits(); now += 30_000; scene.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshToonMaterial())); const second = waits(); p.dispose(); assert.ok(first > ON_A_COMPUTER.longest && second >= first - 100, `${first} ms, then ${second} ms`);
});

void test('the page: a phone has it where the look is off, and a computer with a graphics card whose page opens on the overview, with its own times; a picture for a tool never', () => {
  const page = readFileSync(new URL('../../LiveWorld.tsx', import.meta.url), 'utf8').split('\n').filter((l) => !/^\s*\/\//.test(l)).join('\n'), made = page.split('\n').find((l) => l.includes('new m.PhonePrograms('))!;
  assert.ok(made.includes("const askInPictures=()=>{if(newWorld&&!shotMode&&!phoneOff.has('programs'))")); assert.ok(made.includes("quality.tier==='phone'?{}:m.ON_A_COMPUTER")); assert.ok(made.trimEnd().endsWith("if(quality.tier==='phone')askInPictures();"));
  // a computer: only once the world's records say that the camera will travel. Every other computer never has it, so it links the scene behind the card as it did
  const line = page.split('\n').find((l) => l.includes('entityLayer.travels='))!; assert.equal(line.trim(), "entityLayer.travels=()=>{if(quality.tier==='phone'||!travels(entityLayer,camera.aspect))return false;if(!shotMode&&!lookNext.coming)post?.ask(renderer);if(!softwareRenderer(rendererName(renderer)))askInPictures();return true;};");
  assert.equal(page.split('askInPictures(').length - 1, 2); assert.equal(page.split('post?.ask(').length - 1, 1); assert.equal(page.split('new m.PhonePrograms(').length - 1, 1);
  assert.ok(page.includes("if(!shotMode&&!eyes&&(lookNext.asksItself()||!lookNext.coming&&phonePrograms?.start()))return;"), 'without it the scene is linked, whether or not the live data is there'); assert.match(page, /!phonePrograms\?\.holds\([^;]*initialGate\.firstFrame\(/, 'the card waits for it');
  assert.ok(page.includes("mergeClock.due(stillRevision(),now,quality.tier!=='phone'&&!!phonePrograms?.waiting)"), 'merged behind the card'); assert.ok(page.includes('const rigBudget={remaining:phonePrograms?.bodies??1};'));
  assert.match(page, /:!!phonePrograms\?\.before\(\)\)/); assert.match(page, /phonePrograms\?\.after\(\)/);
  assert.ok(page.indexOf('entityLayer.travels=') < page.indexOf('entityLayer.start(abort.signal)') && page.includes('entityLayer.awake=()=>soulsAt(buildNodes());'));
});
