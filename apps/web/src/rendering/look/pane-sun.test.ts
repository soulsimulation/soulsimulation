import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, tiered, type LookFrameContext } from './index.ts';
import type { LookTier } from './tiered.ts';
import type { WorldLookEntry } from './record.ts';
import { registerLookPatch } from './registry.ts';
import { lookFromSun, PANE_SUN_GLSL, paneMean, paneSunUniforms, sunThroughPanes } from './pane-sun.ts';

performance.now = () => 0; // work that is spread over frames by the clock is done in the first one, however busy the machine
const world: WorldLookEntry = { subjects: { glass: ['pane*'], box: [-30, 0, -30, 30, 30, 30] }, volume: { strength: 1 }, glass: { bothSidesFrom: tiered(20, 0), thickness: 0.1, sunlight: 1 } };
function pane(x: number, colour: number) {
  const g = new THREE.BoxGeometry(8, 0.2, 8), n = g.attributes.position.count, m = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ name: 'pane', transparent: true, vertexColors: true }));
  g.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(n * 4).fill(colour), 4)); g.setAttribute('_pane', new THREE.Float32BufferAttribute(new Float32Array(n * 3).fill(0.1), 3));
  m.position.set(x, 12, 0); return m;
}
/** A page's renderer as far as the picture needs one; says what was drawn where. */
function view(tier: LookTier, ...meshes: THREE.Object3D[]) {
  const scene = new THREE.Scene(), drawn: { target: unknown; children: number }[] = []; scene.add(...meshes); scene.updateMatrixWorld(true);
  let at: unknown = null; const none = () => {};
  const renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, extensions: { has: () => false }, shadowMap: { autoUpdate: true, needsUpdate: true }, autoClear: true, getRenderTarget: () => at, getActiveCubeFace: () => 0, getActiveMipmapLevel: () => 0, getClearAlpha: () => 0.5, getClearColor: (c: THREE.Color) => c.set('#123456'), setClearColor: none, clear: none, setRenderTarget: (t: unknown) => { at = t; }, render: (s: THREE.Scene) => { drawn.push({ target: at, children: s.children.length }); } } as unknown as THREE.WebGLRenderer;
  const sun = new THREE.DirectionalLight(); sun.position.set(10, 40, 5); sun.updateMatrixWorld(); sun.target.updateMatrixWorld();
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: world } });
  const frame = (night = 0) => look.frame({ night, renderer, scene, light: { sun, setLookScale() {} } } as unknown as LookFrameContext);
  look.scan(scene); frame(); frame();
  return { look, scene, drawn, frame, sun, renderer };
}
/** The page's own night lights say where in the world a pixel is. */
const compile = (m: THREE.Mesh) => { const { common } = THREE.ShaderChunk; THREE.ShaderChunk.common = `${common}\nvarying vec3 vEdenNightWorld;`; try { return compiled(m); } finally { THREE.ShaderChunk.common = common; } };
const compiled = (m: THREE.Mesh) => { const { vertexShader, fragmentShader } = THREE.ShaderLib.physical, shader = { vertexShader, fragmentShader, uniforms: {} as Record<string, THREE.IUniform> }; (m.material as THREE.Material).onBeforeCompile(shader as never, null as never); return shader; };

void test('the renderer\'s own light loop still has the line the first sun is coloured at', () => {
  const chunk = sunThroughPanes(THREE.ShaderChunk.lights_fragment_begin); assert.ok(chunk);
  assert.equal(chunk.split('directLight.color *= paneSunColour;').length, 2);
  assert.equal(chunk.split('material.diffuseColor = paneSunOwn;').length, 2); assert.ok(chunk.indexOf('material.diffuseColor = paneSunOwn;') > chunk.indexOf('paneSunPale )'), 'the next light meets the surface as it was');
  assert.ok(chunk.indexOf('#if UNROLLED_LOOP_INDEX == 0') > chunk.indexOf('NUM_DIR_LIGHTS'), 'the sun, not a lamp');
});

void test('from the sun all of a box is in sight, wherever the sun stands', () => {
  const box = new THREE.Box3(new THREE.Vector3(-100, -3, -70), new THREE.Vector3(108, 58, 76)), camera = new THREE.OrthographicCamera();
  for (const towards of [[0, 1, 0], [1, 0.05, 0], [-0.4, 0.3, 0.8], [0, 0.9, -0.1]]) {
    lookFromSun(box, new THREE.Vector3(...towards).normalize(), camera);
    for (let i = 0; i < 8; i++) { const p = new THREE.Vector3(i & 1 ? 108 : -100, i & 2 ? 58 : -3, i & 4 ? 76 : -70).project(camera); assert.ok(Math.max(Math.abs(p.x), Math.abs(p.y), Math.abs(p.z)) < 1, String(p.toArray())); }
  }
});

void test('the mean colour is that of light through the panes, thicker ones take more', () => {
  const mesh = pane(0, 0.5), thin = paneMean([mesh], 0.1, new THREE.Color()).r, thick = paneMean([mesh], 0.05, new THREE.Color()).r;
  assert.ok(Math.abs(thin - 0.46) < 1e-6); assert.ok(Math.abs(thick - 0.23) < 1e-6);
});

void test('what the sun lights is coloured on full; panes themselves and phones are left alone, and so is all with the look off', () => {
  const floor = () => new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ name: 'floor' }));
  const lit = floor(), glass = pane(0, 0.5), full = view('full', lit, glass);
  assert.ok(compile(lit).fragmentShader.includes('paneSunlight( vEdenNightWorld )')); assert.ok(!compile(glass).fragmentShader.includes('paneSunlight'));
  full.look.set(false); assert.ok(!compile(lit).fragmentShader.includes('paneSunlight')); full.look.dispose();
  const far = floor(), phone = view('phone', far, pane(0, 0.5)); assert.ok(!compile(far).fragmentShader.includes('paneSunlight')); assert.equal(phone.drawn.length, 0); phone.look.dispose();
});

void test('a body whose lights another patch has written out is coloured too', () => {
  registerLookPatch({ id: 'test-lights-written-out', order: 40, applies: (m) => m.name === 'body', patch: (shader) => { shader.fragmentShader = shader.fragmentShader.replace('#include <lights_fragment_begin>', () => THREE.ShaderChunk.lights_fragment_begin); } });
  const [floor, body] = ['floor', 'body'].map((name) => new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ name }))), { look } = view('full', floor, body, pane(0, 0.5)), text = compile(body).fragmentShader;
  assert.equal(text.split('directLight.color *= paneSunColour;').length, 2); assert.equal(text, compile(floor).fragmentShader); look.dispose();
});

void test('the picture is drawn once, and again only when the sun or a pane has moved; the renderer is left as it was', () => {
  const one = pane(-9, 0.5), two = pane(9, 0.2), { drawn, frame, sun, look, renderer, scene } = view('full', one, two);
  assert.equal(drawn.length, 1); assert.equal(drawn[0].children, 2); frame(); assert.equal(drawn.length, 1);
  sun.position.x += 5; frame(); assert.equal(drawn.length, 2);
  one.position.y += 1; scene.updateMatrixWorld(true); frame(); assert.equal(drawn.length, 3);
  assert.equal(renderer.getRenderTarget(), null); assert.deepEqual([renderer.shadowMap.autoUpdate, renderer.shadowMap.needsUpdate, renderer.autoClear], [true, true, true]);
  look.dispose();
});

void test('with soft edges the panes go into a picture of their own first, and one more draw brings it to the volume, only when it is drawn anew', () => {
  const { look, drawn, frame, sun } = view('full', pane(0, 0.5)); look.values({ glass: { ...world.glass, sunSoft: true } }); drawn.length = 0; frame(); frame();
  assert.equal(drawn.length, 2, JSON.stringify(drawn.map((d) => d.children))); assert.ok(drawn[0].target && drawn[1].target && drawn[0].target !== drawn[1].target); assert.ok((drawn[1].target as { isWebGL3DRenderTarget?: boolean }).isWebGL3DRenderTarget);
  sun.position.set(20, 40, 5); frame(); assert.equal(drawn.length, 4); look.dispose();
});

void test('a pale body gets no more of clear sunlight than any other, and in a patch under a low sun the strength of a high one', () => {
  const glass = { ...world.glass, sunMiddle: 0.33, lowSunMiddle: 2.2, sunBright: 1.05, lowSunBright: 0.75, sunOnThings: 0.7 }, { frame, sun, look } = view('full', pane(0, 0.5)); look.values({ glass });
  const [, said] = /gain = (.*?);/.exec(PANE_SUN_GLSL)!, gain = new Function('left', 'uPaneSunOnThings', 'clamp', `return ${said};`), // the shader's own words
    on = (left: number) => left * gain(left, paneSunUniforms.uPaneSunOnThings.value, THREE.MathUtils.clamp);
  frame(); assert.equal(on(1), 1); assert.equal(paneSunUniforms.uPaneSunOnThings.value.x, 1); // a high sun: as on everything else
  sun.position.set(40, 5, 0); frame(); assert.ok(Math.abs(paneSunUniforms.uPaneSunOnThings.value.x - 0.7 / 2.2) < 1e-6);
  assert.equal(on(1), 1); assert.ok(Math.abs(on(0.75) - 1.05) < 1e-6);
  for (let left = 0.75; left < 1; left += 0.05) assert.ok(on(left) > 0.99 && on(left) < 1.06, `no bright line at the edge of a patch: ${on(left)}`);
  look.values({ glass: { ...glass, lowSunBright: 1.1 } }); frame(); // where the ground's patches are brighter than clear sunlight
  assert.deepEqual([on(0.5), on(1)], [0.5, 1]); assert.ok(Math.abs(on(1.1) - 1.05) < 1e-6); assert.ok(on(1.05) > 1 && on(1.05) < 1.05);
  // the shader's own words again: on pale clay no patch is brighter than the clear sunlight beside it, also in the net of light
  const [, cap] = /most = (.*?);/.exec(PANE_SUN_GLSL)!, { smoothstep, lerp } = THREE.MathUtils, most = new Function('c', 'mix', 'smoothstep', 'min', 'max', `return ${cap};`),
    ceiling = (r: number, g: number, b: number): number => most({ r, g, b }, lerp, (a: number, z: number, x: number) => smoothstep(x, a, z), Math.min, Math.max);
  assert.equal(ceiling(1, 1, 1), 1, 'clear sunlight stays what it is'); assert.ok(ceiling(0.6, 1.4, 1.2) === 0.95 && ceiling(1, 0.99, 0.98) > 0.95);
  assert.match(PANE_SUN_GLSL, /min\( left \* gain, most \)/);
  look.dispose();
});

void test('the hue of patches has a value for a high and one for a low sun', () => {
  const coloured = pane(0, 0.5), c = coloured.geometry.attributes.color; for (let i = 0; i < c.count; i++) c.setXYZ(i, 0.1, 0.6, 0.5);
  const { frame, sun, look } = view('full', coloured), mean = () => paneSunUniforms.uPaneSunMean.value.clone(); look.values({ glass: { ...world.glass, lowSunHue: 1 } }); frame(); const own = mean();
  look.values({ glass: { ...world.glass, lowSunHue: 0 } }); sun.position.set(40, 5, 0); frame(); const pale = mean();
  assert.ok(own.g - own.r > 0.05, `the pane's own hue: ${own.toArray()}`); assert.ok(Math.abs(pale.r - pale.g) < 1e-6 && Math.abs(pale.r - pale.b) < 1e-6);
  look.dispose();
});

void test('the ground sends back blue light as it came; under green light lit sand stays redder than it is green', () => {
  const said = (name: string) => new RegExp(`${name}\\( .*? \\) \\{\\s*return (.*?);\\s*\\}`).exec(PANE_SUN_GLSL)![1], { smoothstep } = THREE.MathUtils, step = (a: number, z: number, x: number) => smoothstep(x, a, z); // the shader's own words
  const run = (words: string, given: Record<string, unknown>) => new Function(...Object.keys(given), `return ${words};`)(...Object.values(given));
  const blue = (c: unknown): number => run(said('paneSunBlue'), { c, smoothstep: step, max: Math.max }), light = ([r, g, b]: readonly number[]) => ({ r, g, b });
  const share = (c: readonly number[], low = 1): number => run(said('paneSunGroundShare'), { c: light(c), uPaneSunRed: { y: low }, paneSunBlue: blue, mix: THREE.MathUtils.lerp, paneSunShare: (of: unknown) => run(said('paneSunShare'), { c: of, uPaneSunPale: 1, min: Math.min, max: Math.max }) });
  const red = (c: readonly number[], keep = 1.8): number => run(said('paneSunOnGround').replace('vec3(', '(').replace(', c.gb )', ' )'), { c: light(c), own: light(sand), uPaneSunRed: { x: keep, y: 1 }, paneSunBlue: blue, min: Math.min, max: Math.max });
  const sand = [0.3, 0.09, 0.03], green = [0.02, 1.37, 1.6], olive = [0.67, 1.27, 0.7], deep = [0, 1.2, 3.5];
  assert.ok(share(deep) > 0.9); for (const c of [green, olive, [0.9, 0.4, 0.5], [1, 1, 1]]) assert.equal(share(c), 0, c.join());
  assert.ok(share(green, 0) > 0.9 && share(olive, 0) > 0.4, 'under a high sun light of any colour is sent back');
  assert.ok(Math.abs(red(green) * sand[0] / (green[1] * sand[1]) - 1.8) < 1e-6, 'green light'); assert.equal(red(green, 0), green[0], 'a high sun'); assert.equal(red(deep), 0, 'blue light');
  assert.ok(red(olive) <= 0.75 && red([1, 1, 1]) === 1, 'light that has red keeps it');
});

void test('by night there is no picture: the texture is the lamps\' again', () => {
  const floor = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ name: 'floor' })), { frame, look, drawn, sun } = view('full', floor, pane(0, 0.5)), { uVolume, uPaneSunHow } = compile(floor).uniforms;
  const picture = uVolume.value; assert.ok(picture); assert.equal(uPaneSunHow.value.x, 1);
  sun.position.x += 5; frame(1); assert.ok(uVolume.value !== picture); assert.equal(uPaneSunHow.value.x, 0); assert.equal(drawn.length, 1);
  frame(0); assert.ok(uVolume.value === picture); look.dispose(); assert.ok(!uVolume.value);
});
