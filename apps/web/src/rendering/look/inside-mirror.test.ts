import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, tiered, type LookFrameContext } from './index.ts';
import { InsideMirror, mirrorLevels } from './inside-mirror.ts';
import { chooseSubjects, mirrorStale } from './groups/reflections.ts';
import { lookPatches } from './registry.ts';
import { resolveLook, type WorldLookEntry } from './record.ts';
import { WORLD_LOOKS } from './worlds.ts';
import { GRADE_A } from '../../atmosphere/grade.ts';
import type { LookTier } from './tiered.ts';

const world: WorldLookEntry = { subjects: { glass: ['pane*'], orbs: ['ball*'], box: [-40, 0, -40, 40, 40, 40] }, reflections: { orbs: tiered(true, false) } };
const thing = (name: string, size: number, x = 10, more: THREE.MeshStandardMaterialParameters = {}) => { const m = new THREE.Mesh(new THREE.SphereGeometry(1, 8, 6), new THREE.MeshStandardMaterial({ name, ...more })); m.name = name; m.scale.setScalar(size); m.position.x = x; return m; };
function place() {
  const scene = new THREE.Scene(), tree = thing('tree', 4), wall = thing('wall', 60, 0), speck = thing('speck', 0.05), post = thing('post', 0.5, 0), pane = thing('pane-1', 30, 0, { transparent: true }), ball = thing('ball', 0.5, 6, { transparent: true });
  const sky = new THREE.Group(), dome = thing('dome', 400, 0); sky.name = 'atmosphere (test)'; sky.add(dome);
  scene.add(tree, wall, speck, post, pane, ball, sky); scene.updateMatrixWorld(true);
  return { scene, tree, wall, speck, post, pane, ball, dome };
}
/** A renderer that notes how the scene stood when it was drawn. */
function fake(seen: (scene: THREE.Scene) => void) {
  let target: unknown = 'page';
  const r = { toneMappingExposure: 1.4, autoClear: false, shadowMap: { autoUpdate: false, needsUpdate: true }, clear: 0x123456, alpha: 0.5, coordinateSystem: THREE.WebGLCoordinateSystem,
    renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) },
    copyTextureToTexture() {}, getPixelRatio: () => 1, getRenderTarget: () => target, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { target = t; },
    getClearColor(c: THREE.Color) { return c.setHex(this.clear); }, getClearAlpha() { return this.alpha; }, setClearColor(c: THREE.Color | number, a: number) { this.clear = typeof c === 'number' ? c : c.getHex(); this.alpha = a; },
    render: (scene: THREE.Scene) => { if (scene.children.length > 1) seen(scene); } };
  return r as unknown as typeof r & THREE.WebGLRenderer;
}

void test('the picture holds the large things and the round glass, not the panes, the sky, specks or what stands at its own point', () => {
  const { scene, tree, wall, speck, post, pane, dome } = place(), record = resolveLook('full', world); tree.onBeforeRender = () => {};
  const { left, still, key } = chooseSubjects(scene, record, new THREE.Vector3(0, 0, 0));
  assert.deepEqual(new Set(left.map((o) => o.name)), new Set([speck, post, pane, dome].map((o) => o.name))); assert.deepEqual(still.map((o) => o.name), ['tree']);
  assert.equal(key.split(' ').length, 2); assert.ok(key.includes(`${wall.id}:`));
  const other = thing('tree', 5); scene.add(other); other.updateMatrixWorld();
  assert.notEqual(chooseSubjects(scene, record, new THREE.Vector3()).key, key);
});

void test('one side a frame, and the page finds everything as it left it', () => {
  const { scene, tree, pane } = place(), own = () => assert.fail('a hook of the page ran'), mirror = new InsideMirror(64), sky = new THREE.CubeTexture();
  let drawn = 0;
  tree.onBeforeRender = own; scene.onBeforeRender = own; scene.fog = new THREE.FogExp2(0xffffff, 0.01); scene.background = new THREE.Color(1, 0, 0); GRADE_A.x = 0.7;
  const call = (o: THREE.Object3D) => (o.onBeforeRender as () => void)();
  const r = fake((s) => { drawn++; call(tree); call(s);
    assert.deepEqual([pane.layers.mask, r.shadowMap.needsUpdate, s.matrixWorldAutoUpdate, s.background, (s.fog as THREE.FogExp2).density, GRADE_A.x, r.alpha], [0, false, false, null, 0, 0, 0]); assert.ok(r.toneMappingExposure < 1.4); });
  mirror.begin(new THREE.Vector3(0, 5, 0));
  for (let i = 0; i < 6; i++) {
    assert.equal(mirror.busy, true); assert.equal(mirror.step(r, scene, sky, 1, [pane], [tree]), i === 5); assert.equal(drawn, i + 1);
    assert.deepEqual([pane.layers.mask, r.shadowMap.needsUpdate, r.shadowMap.autoUpdate, r.autoClear, scene.matrixWorldAutoUpdate, (scene.fog as THREE.FogExp2).density, GRADE_A.x, r.clear, r.alpha, r.toneMappingExposure, r.getRenderTarget() as unknown], [1, true, false, false, true, 0.01, 0.7, 0x123456, 0.5, 1.4, 'page']);
    assert.ok(tree.onBeforeRender === own && scene.onBeforeRender === own); assert.ok((scene.background as THREE.Color).equals(new THREE.Color(1, 0, 0)));
  }
  assert.equal(mirror.busy, false); assert.equal(mirrorLevels(128), 5); assert.equal((mirror.texture.mipmaps as unknown[]).length, mirrorLevels(64));
  const broken = fake(() => { throw Error('lost'); }); mirror.begin(new THREE.Vector3());
  assert.throws(() => mirror.step(broken, scene, sky, 1, [pane], [tree])); assert.deepEqual([pane.layers.mask, mirror.busy, GRADE_A.x], [1, false, 0.7]);
  GRADE_A.x = 0; mirror.dispose();
});

void test('a side that lacked a program is taken again, and the light is made only of whole ones', () => {
  const { scene, tree, pane } = place(), mirror = new InsideMirror(64), sky = new THREE.CubeTexture(); let drawn = 0, ready = false;
  const r = fake(() => { drawn++; }), whole = (draw: () => void) => { draw(); return ready; }, step = () => mirror.step(r, scene, sky, 1, [pane], [tree], undefined, whole);
  mirror.begin(new THREE.Vector3(0, 5, 0)); for (let i = 0; i < 9; i++) assert.equal(step(), false); assert.equal(drawn, 9); assert.equal(mirror.busy, true);
  ready = true; for (let i = 0; i < 6; i++) assert.equal(step(), i === 5, 'all six are still to come'); assert.equal(mirror.busy, false); GRADE_A.x = 0; mirror.dispose();
});

void test('taken again for another light or other things, not for a little', () => {
  const at = (deg: number, light = 2, night = 0, key = 'a', lamps = 0) => ({ sun: new THREE.Vector3(Math.cos(deg * Math.PI / 180), Math.sin(deg * Math.PI / 180), 0), light, night, key, lamps });
  assert.equal(mirrorStale(null, at(50), 4), true);
  assert.deepEqual([at(52), at(55), at(50, 2.1), at(50, 1.5), at(50, 2, 0.05), at(50, 2, 0.2), at(50, 2, 0, 'b')].map((n) => mirrorStale(at(50), n, 4)), [false, true, false, true, false, true, true]);
  assert.equal(mirrorStale(at(-30, 0), at(-60, 0), 4), false, 'a sun that gives no light may go where it likes');
});

const frame = (look: LookNext, seconds: number) => { const sun = new THREE.DirectionalLight(0xffffff, 2); sun.position.set(1, 2, 0); look.frame({ light: { sun, setSkyShare() {} }, daylight: 1, night: 0, seconds, shot: false } as unknown as LookFrameContext); };
void test('round glass gets the picture in place of the sky\'s light once it is whole; a phone takes none', () => {
  for (const tier of ['full', 'phone'] as const satisfies readonly LookTier[]) {
    const { scene, ball, pane } = place(); let drawn = 0; const sky = scene.environment = Object.assign(new THREE.CubeTexture(), { isPMREMTexture: true });
    const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer: fake(() => drawn++), scene, available: true, worlds: { w: world } });
    look.scan(scene); const map = () => (ball.material as THREE.MeshStandardMaterial).envMap;
    frame(look, 0); assert.equal(drawn, 0, 'not before what stands there has been the same twice');
    for (let i = 0; i < 6; i++) { frame(look, 3 + i / 60); assert.equal(map(), null); }
    frame(look, 3.11);
    if (tier === 'phone') { assert.equal(drawn, 0); assert.equal(map(), null); look.dispose(); continue; }
    assert.equal(drawn, 6); assert.equal(map()?.name, 'light of the inside'); assert.equal((pane.material as THREE.MeshStandardMaterial).envMap, null); assert.equal(scene.environment, sky);
    for (let i = 1; i < 20; i++) frame(look, 3 + i * 3);
    assert.equal(drawn, 6, 'the same light, the same things: no other picture');
    const shader = { vertexShader: '', fragmentShader: `${THREE.ShaderLib.physical.fragmentShader}`, uniforms: {} }, common = THREE.ShaderChunk.common;
    THREE.ShaderChunk.common = `${common}\nvarying vec3 vEdenNightWorld;`; try { (ball.material as THREE.Material).onBeforeCompile(shader as never, null as never); } finally { THREE.ShaderChunk.common = common; }
    assert.match(shader.fragmentShader, /envMapRotation \* mirrorMeet\( reflectVec \)/); const samplers = (t: string) => (t.match(/uniform sampler/g) ?? []).length; assert.equal(samplers(shader.fragmentShader), samplers(THREE.ShaderLib.physical.fragmentShader) + samplers(THREE.ShaderChunk.envmap_physical_pars_fragment));
    look.set(false); assert.equal(map(), null); look.dispose();
  }
});

void test('by night it is taken in the light of the lamps, and again when more of them have come', (t) => {
  const { scene, ball } = place(); let seconds = 0; const lit: number[] = [], lamp = (x: number) => { const l = thing('lamp', 0.5, x); scene.add(l); l.updateMatrixWorld(); };
  t.mock.method(performance, 'now', () => seconds * 1000); scene.environment = Object.assign(new THREE.CubeTexture(), { isPMREMTexture: true });
  const light = () => { const u = lookPatches().find((p) => p.id === 'volume')!.uniforms!; return u.uVolume.value && (u.uVolumeLight.value as THREE.Color).r > 0 ? ((u.uVolume.value as THREE.Data3DTexture).image.data as Uint16Array).reduce((a, b) => a + b, 0) * (u.uVolumeLight.value as THREE.Color).r : 0; };
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer: fake(() => lit.push(light())), scene, available: true, worlds: { w: { ...world, subjects: { ...world.subjects, lamps: ['lamp*'] }, volume: { strength: 10 } } } });
  const until = (end: number) => { const sun = new THREE.DirectionalLight(0xffffff, 0); for (; seconds < end; seconds += 1 / 30) look.frame({ light: { sun, setSkyShare() {} }, daylight: 0, night: 1, seconds, dt: 1 / 30, shot: false } as unknown as LookFrameContext); };
  lamp(5); look.scan(scene); until(8); assert.equal((ball.material as THREE.MeshStandardMaterial).envMap?.name, 'light of the inside'); assert.equal(lit.length, 6); const few = lit[5]; assert.ok(few > 0); assert.ok(lit.every((v) => v === few), 'in one light, and all of it');
  for (const x of [-20, -10, 15, 25]) lamp(x);
  until(40); assert.equal(lit.length, 12, 'once more'); assert.ok(lit[11] > few); assert.equal(lit[11], light()); until(80); assert.equal(lit.length, 12); look.dispose();
});

void test('off unless a world asks, and never on a phone', () => {
  assert.equal(resolveLook('full').reflections.orbs, false);
  for (const [id, w] of Object.entries(WORLD_LOOKS)) { const { reflections: r } = resolveLook('phone', w); assert.deepEqual([r.orbs, r.glass], [false, false], id); }
});
