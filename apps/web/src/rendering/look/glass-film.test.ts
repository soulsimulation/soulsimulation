import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, tiered, type LookFrameContext } from './index.ts';
import { filmOpacity } from './glass-film.ts';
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
  assert.equal(compile(a).fragmentShader, compile(b).fragmentShader);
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
