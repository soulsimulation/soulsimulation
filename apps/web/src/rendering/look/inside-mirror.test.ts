import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { pageTarget, sceneFinish } from '../WorldLook.ts';
import { LookNext, tiered, type LookFrameContext } from './index.ts';
import { InsideMirror, mirrorLevels } from './inside-mirror.ts';
import { arrivalMark } from '../../arrival-marks.ts';
import { chooseSubjects, mirrorPlace, mirrorStale } from './groups/reflections.ts';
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
  const r = { getPixelRatio: () => 1, toneMappingExposure: 1.4, autoClear: false, shadowMap: { autoUpdate: false, needsUpdate: true }, clear: 0x123456, alpha: 0.5, coordinateSystem: THREE.WebGLCoordinateSystem,
    renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) },
    getRenderTarget: () => target, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, setRenderTarget: (t: unknown) => { target = t; },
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
  const page = (half: boolean) => pageTarget({ getPixelRatio: () => 1 } as THREE.WebGLRenderer, 8, 8, half), kind = (t: unknown) => { const { samples, texture: { type, internalFormat, colorSpace }, depthTexture } = t as THREE.WebGLRenderTarget; return [samples, type, internalFormat, colorSpace, depthTexture?.type]; };
  const r = fake((s) => { assert.deepEqual(kind(r.getRenderTarget()), kind(page(sceneFinish.has(s))), 'no program is finished anew for it'); drawn++; call(tree); call(s);
    assert.deepEqual([pane.layers.mask, r.shadowMap.needsUpdate, s.matrixWorldAutoUpdate, s.background, (s.fog as THREE.FogExp2).density, GRADE_A.x, r.alpha], [0, false, false, null, 0, 0, 0]); assert.ok(r.toneMappingExposure < 1.4); });
  mirror.begin(new THREE.Vector3(0, 5, 0));
  for (let i = 0; i < 6; i++) {
    if (i === 3) sceneFinish.set(scene, {} as never);
    assert.equal(mirror.busy, true); assert.equal(mirror.step(r, scene, sky, 1, [pane], [tree]), i === 5); assert.equal(drawn, i + 1);
    assert.deepEqual([pane.layers.mask, r.shadowMap.needsUpdate, r.shadowMap.autoUpdate, r.autoClear, scene.matrixWorldAutoUpdate, (scene.fog as THREE.FogExp2).density, GRADE_A.x, r.clear, r.alpha, r.toneMappingExposure, r.getRenderTarget() as unknown], [1, true, false, false, true, 0.01, 0.7, 0x123456, 0.5, 1.4, 'page']);
    assert.ok(tree.onBeforeRender === own && scene.onBeforeRender === own); assert.ok((scene.background as THREE.Color).equals(new THREE.Color(1, 0, 0)));
  }
  assert.equal(mirror.busy, false); assert.equal(mirrorLevels(128), 5); assert.equal((mirror.texture.mipmaps as unknown[]).length, mirrorLevels(64));
  const broken = fake(() => { throw Error('lost'); }); mirror.begin(new THREE.Vector3());
  assert.throws(() => mirror.step(broken, scene, sky, 1, [pane], [tree])); assert.deepEqual([pane.layers.mask, mirror.busy, GRADE_A.x], [1, false, 0.7]);
  GRADE_A.x = 0; mirror.dispose();
});

void test('taken again for another light or other things, not for a little', () => {
  const at = (deg: number, light = 2, night = 0, key = 'a') => ({ sun: new THREE.Vector3(Math.cos(deg * Math.PI / 180), Math.sin(deg * Math.PI / 180), 0), light, night, key });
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

void test('off unless a world asks, and never on a phone', () => {
  assert.equal(resolveLook('full').reflections.orbs, false);
  for (const [id, w] of Object.entries(WORLD_LOOKS)) { const { reflections: r } = resolveLook('phone', w); assert.deepEqual([r.orbs, r.glass], [false, false], id); }
});

void test('once the page shows the world, the first picture comes up over a second in the map that is mirrored, from the sky\'s light; the next ones are there at once', () => {
  const { scene } = place(), sky = scene.environment = Object.assign(new THREE.CubeTexture(), { isPMREMTexture: true }), shares: number[] = []; arrivalMark('card-done');
  const r = fake(() => {}), own = r.render.bind(r); (r as { render: unknown }).render = (s: THREE.Scene, c: THREE.Camera) => { const u = ((s.children[0] as THREE.Mesh).material as THREE.ShaderMaterial).uniforms; if (u?.uShare && u.uSky.value === sky) shares.push(u.uShare.value); own(s, c); };
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer: r, scene, available: true, worlds: { w: world } }); look.scan(scene);
  const go = (seconds: number) => { const sun = new THREE.DirectionalLight(0xffffff, 2); sun.position.set(1, 2, 0); look.frame({ light: { sun, setSkyShare() {} }, daylight: 1, night: 0, seconds, dt: 1 / 60, shot: false } as unknown as LookFrameContext); return mirrorPlace.uMirrorMiddle.value.w; };
  go(0); for (let i = 0; i < 7; i++) go(3 + i / 60); assert.equal(shares.at(-1), 0, 'whole, and nothing has changed yet');
  let was = 0; for (let i = 0; i < 80; i++) { const now = go(3.2 + i / 60); assert.ok(now >= was && now - was < 0.1, `${was} ${now}`); was = now; }
  assert.equal(was, 1); assert.equal(shares.at(-1), 1); const many = shares.length; go(5); assert.equal(shares.length, many, 'and then nothing is filtered any more'); look.dispose();
});
