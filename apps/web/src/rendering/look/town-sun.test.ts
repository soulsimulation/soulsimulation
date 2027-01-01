import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { arrivalMark } from '../../start/arrival-marks.ts';
import { pickQualityTier } from '../../drawing/quality-tier.ts';
import { SunShadowCache, stillMap } from '../SunShadowCache.ts';
import { NEAR_MOST, townShadePatch, townSun, townUniforms } from './town-shade.ts';
import { builtBox, placesOf, TownSun, turnFor } from './town-sun.ts';

/** A renderer that only notes which shadow map is drawn and what is handed to it. */
function rig() {
  const passes: { light: string; drawn: string[]; half: number }[] = [], names = new Map<THREE.Light, string>();
  const renderer = { capabilities: { maxTextureSize: 8192 }, clear() {} } as unknown as THREE.WebGLRenderer;
  const map = { autoUpdate: false, needsUpdate: false, render(lights: THREE.DirectionalLight[], root: THREE.Object3D) {
    if (!this.autoUpdate && !this.needsUpdate) return;
    for (const l of lights) {
      if (!l.shadow.autoUpdate && !l.shadow.needsUpdate) continue;
      const drawn: string[] = []; passes.push({ light: names.get(l) ?? 'town', drawn, half: l.shadow.camera.right }); l.shadow.updateMatrices(l); l.shadow.needsUpdate = false;
      const walk = (o: THREE.Object3D) => { if (!o.visible) return; if ((o as THREE.Mesh).isMesh && o.castShadow) drawn.push(o.name); for (const c of o.children) walk(c); }; walk(root);
    }
    this.needsUpdate = false;
  } };
  Object.assign(renderer, { shadowMap: map });
  const scene = new THREE.Scene(), sun = new THREE.DirectionalLight(), baked = new THREE.DirectionalLight(); names.set(sun, 'sun'); names.set(baked, 'near'); baked.shadow.autoUpdate = false; baked.shadow.needsUpdate = false;
  scene.add(sun, sun.target, baked, baked.target);
  const mesh = (name: string, x: number, z: number) => { const m = new THREE.Mesh(new THREE.BoxGeometry(4, 6, 4)); m.name = name; m.position.set(x, 3, z); m.castShadow = true; scene.add(m); m.updateMatrixWorld(true); return m; };
  const still = [mesh('house', 0, 0), mesh('mill', 200, 60), mesh('chair', 20, 0)], state = { revision: 1, up: 60, enabled: true, half: 24 }; mesh('Soul', 5, 5);
  const cache = new SunShadowCache(renderer, scene, sun, baked, { enabled: () => state.enabled, statics: () => still, revision: () => state.revision, uncover: () => { still[2].castShadow = true; return () => { still[2].castShadow = false; }; } });
  const town = new TownSun(renderer, baked);
  const frame = (now: number) => {
    passes.length = 0; const u = state.up * Math.PI / 180; sun.position.set(Math.cos(u), Math.sin(u), 0).multiplyScalar(80); Object.assign(sun.shadow.camera, { left: -state.half, right: state.half, top: state.half, bottom: -state.half });
    town.aim(sun, now); still[2].castShadow = false;   // as the page does with what is small and far from the camera
    map.needsUpdate = true; cache.prepare(true, now); map.render([sun, baked], scene); still[2].castShadow = true;
    return passes.map((p) => ({ ...p }));
  };
  const drawn = (of: ReturnType<typeof frame>, light: string) => of.filter((p) => p.light === light).flatMap((p) => p.drawn).sort();
  return { frame, drawn, town, state, still, scene, baked, sun, mesh };
}

void test('the whole town is in its map, whatever the camera hides, and is not in the sun\'s own', () => {
  const { frame, drawn, town, baked } = rig(), first = frame(0);
  assert.deepEqual(drawn(first, 'town'), ['chair', 'house', 'mill']); assert.ok(town.ready);
  assert.deepEqual(drawn(first, 'sun'), ['Soul']); assert.ok(stillMap(baked) === town.shadow);
  for (const [x, z] of [[0, 0], [200, 60], [212, 60]]) { const p = new THREE.Vector3(x, 0, z).applyMatrix4(town.shadow!.matrix); assert.ok([p.x, p.y, p.z].every((v) => v > 0 && v < 1), `${x}, ${z} lies in the map`); }
  assert.deepEqual(drawn(frame(20), 'town'), [], 'nothing changed: nothing is drawn');
});

void test('near by the fine square holds small things too, along the same light; from high up it is not drawn', () => {
  const { frame, drawn, state, town, baked } = rig(); frame(0);
  const near = frame(40); assert.deepEqual(drawn(near, 'near'), ['chair', 'house', 'mill']);
  const along = baked.position.clone().sub(baked.target.position).normalize(); assert.ok(along.angleTo(town.dir) < 1e-6);
  state.up = 60.02; assert.deepEqual(drawn(frame(60), 'near'), [], 'a turn the town\'s map does not follow yet');
  state.half = NEAR_MOST + 8; state.up = 61; const high = frame(80); assert.deepEqual(drawn(high, 'near'), []); assert.deepEqual(drawn(high, 'sun'), ['Soul']); assert.deepEqual(drawn(high, 'town'), ['chair', 'house', 'mill']);
  state.half = 24; assert.deepEqual(drawn(frame(100), 'near'), ['chair', 'house', 'mill'], 'back at the ground, with the new light');
});

void test('when somebody sets the clock the near shadows go with the sun and do not wait for the town\'s map', () => {
  const { frame, drawn, state, sun, baked } = rig(), along = () => baked.position.clone().sub(baked.target.position).angleTo(sun.position.clone().sub(sun.target.position)); frame(0); frame(40);
  for (const up of [58, 55, 51]) { state.up = up; assert.deepEqual(drawn(frame(60 + 60 - up), 'near'), ['chair', 'house', 'mill'], `${up}`); assert.ok(along() < 1e-6, `${up}: in the picture that has the new sun`); }
  assert.deepEqual(drawn(frame(90), 'near'), [], 'the town\'s map has come after: nothing to draw again');
});
void test('what comes is taken up once it has been quiet for a while; what stands still but is not enabled yet waits', () => {
  const { frame, drawn, state, still, mesh, town } = rig(); state.enabled = false; assert.deepEqual(drawn(frame(0), 'town'), []); assert.equal(town.ready, false);
  state.enabled = true; frame(3000); still.push(mesh('barn', -30, 0)); state.revision++;
  assert.deepEqual(drawn(frame(3100), 'town'), []); frame(11100); assert.deepEqual(drawn(frame(11120), 'town'), ['barn', 'chair', 'house', 'mill']);
});

void test('a world where something always stirs does not draw its map again as long as nothing that casts has changed', () => {
  const { frame, state, town, drawn, still } = rig(); frame(0); for (let t = 100; t < 30_000; t += 100) { state.revision++; assert.deepEqual(drawn(frame(t), 'town'), []); } assert.ok(town.stats.gathers > 2); assert.ok(town.since > 10_000 && town.since < 30_000, 'what was looked for and found the same counts as held');
  still[1].position.x += 1; still[1].updateMatrixWorld(); state.revision++; let again = 0; for (let t = 30_000; t < 40_000; t += 100) again += drawn(frame(t), 'town').length; assert.equal(again, 3); assert.ok(town.since >= 30_000 && town.since < 40_000);
});

void test('from high up a new still thing is in the sun\'s own map until the town\'s has it', () => {
  const { frame, drawn, state, still, mesh } = rig(); state.half = NEAR_MOST + 8; frame(0); frame(20); still.push(mesh('barn', -30, 0)); state.revision++;
  assert.deepEqual(drawn(frame(100), 'sun'), ['Soul', 'barn']); frame(8100); assert.deepEqual(drawn(frame(8120), 'sun'), ['Soul']);
});

void test('what is built farther out is taken in a while later, and in one picture with nothing else', () => {
  const { frame, still, mesh, state, town, drawn } = rig(); frame(0); const box = town.stats.box; still.push(mesh('farm', 400, 0)); state.revision++;
  frame(8100); frame(8120); assert.equal(town.stats.box, box); const seen = town.stats.gathers; const late = frame(61000); assert.equal(town.stats.gathers, seen); assert.ok(town.stats.box![3] > 400); assert.ok(drawn(late, 'town').includes('farm'));
});

void test('a low sun is followed in smaller steps', () => {
  assert.ok(turnFor(Math.sin(10 * Math.PI / 180)) < turnFor(Math.sin(30 * Math.PI / 180))); assert.ok(turnFor(0.05) > 0); assert.ok(turnFor(1) < 0.5 * Math.PI / 180, 'never coarser than the page\'s own square');
});

void test('where a world is built: strays do not widen it, small changes do not move it, and a world too wide has none', () => {
  const town: number[] = []; for (let i = 0; i < 400; i++) town.push(i % 20 * 10, Math.floor(i / 20) * 8, 0, 6, 3);
  const box = builtBox(town)!; assert.ok(box[0] <= -3 && box[3] >= 193 && box[2] <= -3 && box[5] >= 155); assert.deepEqual([box[1], box[4]], [0, 6]);
  assert.deepEqual(builtBox([...town, 900, 900, 0, 6, 3]), box, 'a boat house far out');
  assert.equal(builtBox([...town, 60, 60, 0, 6, 3], box), box); assert.notDeepEqual(builtBox([...town, 60, 60, 0, 30, 3], box), box, 'a tower is taken in');
  assert.equal(builtBox([]), null); assert.equal(builtBox(town.map((v, i) => i % 5 < 2 ? v * 9 : v)), null);
});

void test('every copy counts where it stands', () => {
  const many = new THREE.InstancedMesh(new THREE.BoxGeometry(1, 1, 1), new THREE.MeshBasicMaterial(), 3), at = new THREE.Matrix4(); many.setMatrixAt(0, at.makeTranslation(10, 0, 5)); many.setMatrixAt(1, at.makeTranslation(-20, 0, 7)); many.setMatrixAt(2, at.makeScale(0, 0, 0)); many.position.set(100, 0, 0); many.updateMatrixWorld();
  const p = placesOf([{ mesh: many }]); assert.equal(p.length, 10); assert.deepEqual([p[0], p[1], p[5], p[6]], [110, 5, 80, 7]);
});

void test('the shader has the coarse map in one short text, its place from the vertices', () => {
  const { vertexShader, fragmentShader } = THREE.ShaderLib.standard, shader = { vertexShader, fragmentShader, uniforms: {} } as unknown as Parameters<NonNullable<typeof townShadePatch.patch>>[0];
  assert.equal(townShadePatch.patch!(shader, {} as never), true); const { vertexShader: v, fragmentShader: f } = shader;
  assert.ok(v.indexOf('varying vec3 vTown') < v.indexOf('void main') && v.indexOf('#include <worldpos_vertex>') < v.indexOf('vTown =') && v.indexOf('#include <shadowmap_vertex>') < v.indexOf('vTown ='));
  assert.equal(f.split('varying vec3 vTown').length, 2); assert.equal(f.split('texture( tTown').length - 1, 4); assert.ok(f.length - fragmentShader.length < 2200, 'a first visit waits for the driver\'s work on it');
});

void test('the maps are drawn by code that comes when the card is gone, once; until there is a map nothing is different', async () => {
  townUniforms.tTown.value = null; townUniforms.uTown.value.set(0, 1, 1, 0.2); let asked = 0; const feature = townSun(async () => { asked++; return { TownSun } as unknown as typeof import('./town-sun.ts'); }), sun = new THREE.DirectionalLight(0xffffff, 0), baked = new THREE.DirectionalLight(0x000000, 0);
  const ctx = { renderer: { capabilities: { maxTextureSize: 4096 } }, camera: new THREE.PerspectiveCamera(), target: new THREE.Vector3(), light: { sun, baked }, daylight: 1, tier: 'full', shot: false, dt: 0.1, record: { light: { townShadows: 2880, wholeShadows: false }, subjects: { box: null } } } as unknown as Parameters<NonNullable<typeof feature.frame>>[0];
  feature.frame!(ctx); assert.equal(asked, 0, 'behind the card it is not asked for'); arrivalMark('card-done');
  for (let i = 0; i < 3; i++) { feature.frame!(ctx); await new Promise((r) => { setImmediate(r); }); } assert.equal(asked, 1); assert.ok(baked.userData.townShadow, 'then it is at work'); assert.deepEqual(townUniforms.uTown.value.toArray().slice(0, 2), [0, 1]); assert.equal(townUniforms.tTown.value, null);
  const lost = townSun(() => Promise.reject(new Error('offline'))); lost.frame!(ctx); await new Promise((r) => { setImmediate(r); }); lost.frame!(ctx); assert.equal(townUniforms.uTown.value.x, 0, 'the page goes on without it');
});

void test('the page\'s two maps are read where the page reads them: sixteen places on a disc, each a golden angle further', () => {
  const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; assert.ok(townShadePatch.patch!(shader as never, {} as never)); const text = shader.fragmentShader;
  const [, c, s] = /d = vec2\( - ([\d.]+) \* d\.x - ([\d.]+) \* d\.y/.exec(text)!.map(Number), golden = 2.399963229728653, phi = 1.234, d = [Math.cos(phi), Math.sin(phi)];
  assert.ok(THREE.ShaderChunk.shadowmap_pars_fragment.includes(`goldenAngle = ${golden}`)); assert.ok(!/getShadow\(/.test(text.slice(text.indexOf('float townRead'), text.indexOf('#include <', text.indexOf('float townRead')))));
  for (let k = 0; k < 16; k++) { assert.ok(Math.hypot(d[0] - Math.cos(k * golden + phi), d[1] - Math.sin(k * golden + phi)) < 1e-6, `read ${k}`); [d[0], d[1]] = [-c * d[0] - s * d[1], s * d[0] - c * d[1]]; }
  assert.ok(pickQualityTier({ search: '', coarsePointer: false, screen: [1600, 900] }).shadowMapSize >= 2048, 'from there on the page itself reads sixteen times');
});
