import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, tiered, type LookFrameContext } from './index.ts';
import { filmLight, filmOpacity, setFilmReflection } from './glass-film.ts';
import { drawOrder } from '../../drawing/InstanceOrder.ts';
import type { LookTier } from './tiered.ts';
import type { WorldLookEntry } from './record.ts';

const world: WorldLookEntry = {
  subjects: { glass: ['pane*'], orbs: ['*:round'] },
  glass: { centre: 0.1, rim: 0.75, bothSidesFrom: tiered(20, 0) }, orbs: { centre: 0.08, rim: 1.3, shine: 1.4 },
};
const pane = (name: string, size = 1, more: THREE.MeshStandardMaterialParameters = {}) => { const m = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({ name, transparent: true, ...more })); m.scale.setScalar(size); return m; };
function view(tier: LookTier, ...meshes: THREE.Mesh[]) {
  const scene = new THREE.Scene(); scene.add(...meshes);
  const renderer = { renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: world } });
  look.scan(scene); look.frame({ light: { setLookScale() {} } } as unknown as LookFrameContext);
  return look;
}
/** The shader three would compile for it. */
const compile = (m: THREE.Mesh, fragmentShader = THREE.ShaderLib.physical.fragmentShader) => { const shader = { vertexShader: '', fragmentShader, uniforms: {} as Record<string, THREE.IUniform> }; (m.material as THREE.Material).onBeforeCompile(shader as never, null as never); return shader; };
const film = (m: THREE.Mesh) => (compile(m).uniforms.uGlassFilm?.value as THREE.Vector4 | undefined)?.toArray();

void test('panes and round bodies share one shader with values of their own; nothing else is touched', () => {
  const a = pane('pane-1'), b = pane('x:round'), both = pane('pane:round'), wall = pane('wall'), solid = pane('pane-2', 1, { transparent: false });
  const look = view('full', a, b, both, wall, solid);
  assert.deepEqual([a, b, both, wall, solid].map(film), [[0.1, 0.75, 3, 1], [0.08, 1.3, 3, 1.4], [0.08, 1.3, 3, 1.4], undefined, undefined]);
  const fill = /\n\t#if NUM_DIR_LIGHT_SHADOWS > 0 && NUM_DIR_LIGHTS > NUM_DIR_LIGHT_SHADOWS[\s\S]*?filmFill\.directSpecular[^\n]*\n\t#endif/;
  assert.equal(compile(a).fragmentShader.replace(fill, ''), compile(b).fragmentShader, 'but for the fill, which panes do not mirror');
  assert.deepEqual([a, wall].map((m) => (m.material as THREE.Material).premultipliedAlpha), [true, false]);
  look.set(false);
  assert.equal((a.material as THREE.Material).premultipliedAlpha, false);
  assert.equal(compile(a).fragmentShader, THREE.ShaderLib.physical.fragmentShader);
  look.dispose();
});

void test('three still has the names the film reads, and a shader without them is left alone', (t) => {
  t.mock.method(console, 'warn', () => {});
  const { ShaderChunk, ShaderLib } = THREE, physical = ShaderLib.physical.fragmentShader;
  assert.match(ShaderChunk.lights_fragment_begin, /vec3 geometryViewDir =/); assert.match(ShaderChunk.normal_fragment_begin, /vec3 normal =/);
  for (const name of ['ReflectedLight reflectedLight', 'vec3 totalEmissiveRadiance', 'vec3 outgoingLight']) assert.ok(physical.includes(name), name);
  assert.match(ShaderChunk.tonemapping_pars_fragment, /uniform float toneMappingExposure/);
  assert.ok(physical.indexOf('<opaque_fragment>') < physical.indexOf('<tonemapping_fragment>') && physical.indexOf('<fog_fragment>') < physical.indexOf('<premultiplied_alpha_fragment>'));
  const a = pane('pane-1'), look = view('full', a), text = '#include <common>\n#include <opaque_fragment>';
  assert.equal(compile(a, text).fragmentShader, text);
  look.dispose();
});

void test('a pane mirrors the lights that throw a shadow, and not the page\'s fill, which stands for no sun', () => {
  const a = pane('pane-1'), b = pane('x:round'), look = view('full', a, b), text = compile(a).fragmentShader;
  const asked = /#if NUM_DIR_LIGHT_SHADOWS > 0 && NUM_DIR_LIGHTS > NUM_DIR_LIGHT_SHADOWS([\s\S]*?)filmSpark = max\( filmSpark - filmFill\.directSpecular/.exec(text);
  assert.ok(asked, 'taken out only where another light throws a shadow'); assert.ok(asked[1].includes('#if UNROLLED_LOOP_INDEX >= NUM_DIR_LIGHT_SHADOWS'), 'those with a shadow come first, and stay');
  assert.ok(text.includes('vec3 filmMirror = filmSpark + ')); assert.ok(!compile(b).fragmentShader.includes('filmFill'), 'round bodies keep it');
  // what it calls is still in three under these names, and has these parts
  const { lights_fragment_begin: lights, common } = THREE.ShaderChunk;
  for (const call of ['getDirectionalLightInfo( directionalLight, directLight );', 'RE_Direct( directLight, geometryPosition, geometryNormal, geometryViewDir, geometryClearcoatNormal, material, reflectedLight );']) assert.ok(lights.includes(call), call);
  assert.match(common, /struct ReflectedLight \{\s*vec3 directDiffuse;\s*vec3 directSpecular;\s*vec3 indirectDiffuse;\s*vec3 indirectSpecular;\s*\};/);
  look.dispose();
});

void test('a large shell draws both sides, a small pane and a phone do not, and off puts it back', () => {
  const large = pane('pane-1', 30), small = pane('pane-2', 3), side = (m: THREE.Mesh) => (m.material as THREE.Material).side;
  const look = view('full', large, small);
  assert.deepEqual([large, small].map(side), [THREE.DoubleSide, THREE.FrontSide]);
  assert.equal((large.material as THREE.Material).shadowSide, THREE.BackSide, 'the shadow three draws for a front side');
  look.set(false); assert.deepEqual([side(large), (large.material as THREE.Material).shadowSide], [THREE.FrontSide, null]);
  look.dispose();
  const phone = pane('pane-1', 30); view('phone', phone); assert.equal(side(phone), THREE.FrontSide);
});

void test('opacity runs from the centre to the rim', () => {
  assert.deepEqual([1, 0].map((cos) => filmOpacity({ centre: 0.1, rim: 0.75, power: 3 }, cos)), [0.1, 0.75]);
  assert.equal(filmOpacity({ centre: 1, rim: 1, power: 3 }, 0.4), 1, 'the defaults leave the opacity as it is');
});

void test('orbs ask their pools for an order; a mirror map goes in the material\'s own slot; both are undone', () => {
  const b = pane('x:round'), own = b.material as THREE.MeshStandardMaterial, look = view('full', b), map = new THREE.Texture();
  assert.equal(drawOrder.materials.has(own), false, 'not by default');
  look.values({ orbs: { sortEvery: 0.25 } }); assert.equal(drawOrder.materials.has(own), true);
  const uniforms = compile(b).uniforms; assert.deepEqual((uniforms.uGlassMirror.value as THREE.Vector4).toArray(), [1, 0, 1, 1]);
  assert.equal(uniforms.uGlassGlow, filmLight.orbs); assert.deepEqual(filmLight.orbs.value.toArray(), [0, 0, 0, 0]);
  setFilmReflection('orbs', map, 1.5); assert.equal(own.envMap, map); assert.equal((uniforms.uGlassMirror.value as THREE.Vector4).x, 1.5);
  look.set(false); assert.equal(own.envMap, null); assert.equal(drawOrder.materials.size, 0);
  look.set(true); assert.equal(own.envMap, map);
  const copy = new THREE.Mesh(b.geometry, own.clone()); copy.name = b.name; look.scan(copy); assert.equal((copy.material as THREE.MeshStandardMaterial).envMap, map);
  setFilmReflection('orbs', null); assert.equal(own.envMap, null);
  look.set(false); assert.equal((copy.material as THREE.MeshStandardMaterial).envMap, null, 'a copy made meanwhile does not keep it');
  look.dispose();
});

void test('a body\'s own light is held back by day and whole at night', () => {
  const b = pane('x:round'), look = view('full', b), share = () => (compile(b).uniforms.uGlassMirror.value as THREE.Vector4).z, frame = (night: number) => { look.frame({ night, light: { setLookScale() {} } } as unknown as LookFrameContext); return share(); };
  look.values({ orbs: { glowByDay: 0.2 } });
  assert.deepEqual([0, 0.5, 1].map((n) => +frame(n).toFixed(3)), [0.2, 0.6, 1]);
  look.dispose();
});

void test('lamps glow from the middle with the page\'s night lights, in the colour of the light they throw, and not at all by day', () => {
  const b = pane('x:round'), look = view('full', b), glow = compile(b).uniforms.uGlassGlow.value as THREE.Vector4;
  const frame = (night: number) => { look.frame({ night, light: { setLookScale() {} } } as unknown as LookFrameContext); return glow.toArray().map((n) => +n.toFixed(3)); };
  assert.deepEqual(frame(1), [0, 0, 0, 0], 'neutral by default');
  look.values({ night: { glow: 2, middle: 0.8, tight: 7 }, volume: { color: '#ff0000' } });
  assert.deepEqual([0, 0.5, 1].map(frame), [[0, 0, 0, 0], [1, 0, 0, 0.4], [2, 0, 0, 0.8]]);
  assert.equal(compile(b).uniforms.uGlassTight.value, 7);
  look.set(false); assert.deepEqual(glow.toArray(), [0, 0, 0, 0]);
  look.dispose();
});
