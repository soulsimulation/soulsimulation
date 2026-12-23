import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, tiered, type LookFrameContext } from './index.ts';
import type { LookTier } from './tiered.ts';
import type { WorldLookEntry } from './record.ts';

const world: WorldLookEntry = { subjects: { glass: ['pane*'] }, glass: { centre: 0.1, rim: 0.75, bothSidesFrom: tiered(20, 0), thickness: 0.1, edge: 1 } };
/** A slab; `data`: with the numbers thick glass is drawn from. */
function pane(name: string, data: boolean, size = 30) {
  const g = new THREE.BoxGeometry(), n = g.attributes.position.count, m = new THREE.Mesh(g, new THREE.MeshStandardMaterial({ name, transparent: true, opacity: 0.5, vertexColors: data }));
  if (data) { g.setAttribute('color', new THREE.Float32BufferAttribute(new Float32Array(n * 4).fill(0.3), 4)); g.setAttribute('_pane', new THREE.Float32BufferAttribute(new Float32Array(n * 3).fill(0.1), 3)); }
  m.scale.setScalar(size); return m;
}
function view(tier: LookTier, ...meshes: THREE.Object3D[]) {
  const scene = new THREE.Scene(); scene.add(...meshes); scene.updateMatrixWorld(true);
  const drawn = { opaque: [], transmissive: [], transparent: [] as { object: THREE.Object3D; material: THREE.Material }[] };
  const renderer = { renderLists: { get: () => drawn }, extensions: { has: () => false } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: { w: world } });
  const frame = (night = 0) => look.frame({ night, light: { setLookScale() {} } } as unknown as LookFrameContext);
  look.scan(scene); frame();
  return { look, scene, drawn, frame, colours: () => scene.children.filter((c) => c.name.startsWith('look: pane colour')) as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>[] };
}
const compile = (m: THREE.Mesh) => { const { vertexShader, fragmentShader } = THREE.ShaderLib.physical, shader = { vertexShader, fragmentShader, uniforms: {} as Record<string, THREE.IUniform> }; (m.material as THREE.Material).onBeforeCompile(shader as never, null as never); return shader; };
const state = (m: THREE.Mesh) => { const { blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha, premultipliedAlpha, side, shadowSide } = m.material as THREE.Material; return [blending, blendSrc, blendDst, blendEquation, blendSrcAlpha, blendDstAlpha, blendAlpha, premultipliedAlpha, side, shadowSide, m.renderOrder]; };

void test('a shell without the panes\' numbers keeps the film; one that has them gets thick glass, and its colour drawn twice beside it', () => {
  const plain = pane('pane-1', false), thick = pane('pane-2', true), before = [plain, thick].map(state), { look, scene, frame, colours } = view('full', plain, thick);
  assert.ok(compile(plain).uniforms.uGlassFilm && !compile(plain).uniforms.uPane); assert.equal((plain.material as THREE.Material).side, THREE.DoubleSide);
  assert.ok(compile(thick).uniforms.uPane && !compile(thick).uniforms.uGlassFilm); assert.equal((thick.material as THREE.Material).side, THREE.FrontSide, 'one side: the colour is not its to draw');
  const [far, near] = colours(); assert.equal(colours().length, 2);
  assert.ok(far.geometry === thick.geometry && near.geometry === thick.geometry);
  assert.ok(far.renderOrder < 0 && 0 < near.renderOrder && near.renderOrder < thick.renderOrder, 'far panes, what stands in the room, near panes, what they mirror');
  frame(1); assert.ok(far.renderOrder < near.renderOrder && near.renderOrder < 0, 'lit lamps after both'); frame(0); assert.ok(near.renderOrder > 0);
  for (const { material: m, matrix } of [far, near]) {
    assert.deepEqual([m.side, m.blending, m.blendSrc, m.blendDst, m.blendSrcAlpha, m.blendDstAlpha], [THREE.FrontSide, THREE.CustomBlending, THREE.ZeroFactor, THREE.SrcColorFactor, THREE.ZeroFactor, THREE.OneFactor]);
    assert.ok(matrix.equals(thick.matrixWorld));
  }
  look.set(false);
  assert.deepEqual([plain, thick].map(state), before); assert.deepEqual(scene.children, [plain, thick]);
  assert.equal(compile(thick).fragmentShader, THREE.ShaderLib.physical.fragmentShader); assert.equal(compile(thick).vertexShader, THREE.ShaderLib.physical.vertexShader);
  look.dispose();
});

void test('thickness 0, the neutral value, is the film for everybody', () => {
  const thick = pane('pane-1', true), { look, colours } = view('full', thick);
  look.values({ glass: { thickness: 0 } }); look.frame({ light: { setLookScale() {} } } as unknown as LookFrameContext);
  assert.ok(compile(thick).uniforms.uGlassFilm); assert.equal(colours().length, 0); assert.equal(thick.renderOrder, 0);
  look.dispose();
});

void test('the colour follows its panes: hidden with what they are part of, faded with them, gone when they are; copies are found once drawn', () => {
  const room = new THREE.Group(), thick = pane('pane-1', true), copy = new THREE.Mesh(thick.geometry, thick.material); room.add(thick);
  const { look, scene, drawn, frame, colours } = view('full', room);
  room.visible = false; frame(); assert.deepEqual(colours().map((c) => c.visible), [false, false]);
  room.visible = true; (thick.material as THREE.Material).opacity = 0.25; frame(); assert.deepEqual(colours().map((c) => [c.visible, c.material.uniforms.uShown.value]), [[true, 0.5], [true, 0.5]]);
  scene.add(copy); drawn.transparent.push({ object: copy, material: copy.material as THREE.Material }); frame(); assert.equal(colours().length, 4);
  drawn.transparent.length = 0; room.remove(thick); copy.removeFromParent(); frame(); assert.equal(colours().length, 0);
  look.dispose();
});

void test('a phone draws them once, with the colour in the blend; no second mesh', () => {
  const thick = pane('pane-1', true), { look, colours } = view('phone', thick), m = thick.material as THREE.Material, text = compile(thick).fragmentShader;
  assert.equal(colours().length, 0); assert.deepEqual([m.blendSrc, m.blendDst, m.side], [THREE.SrcAlphaFactor, THREE.SrcColorFactor, THREE.FrontSide]);
  assert.ok(text.includes('paneThrough( diffuseColor.rgb') && !text.includes('paneFlat'), 'no waves there');
  look.dispose();
});

void test('bloom adds its alpha and leaves the panes their colour factors; off gives everything back in the right order', () => {
  const plain = pane('pane-1', false), thick = pane('pane-2', true), before = [plain, thick].map(state), { look } = view('full', plain, thick), alone = state(thick);
  look.values({ bloom: { strength: 0.05 } });
  const factors = (m: THREE.Mesh) => { const { blendSrc, blendDst, blendSrcAlpha, blendDstAlpha } = m.material as THREE.Material; return [blendSrc, blendDst, blendSrcAlpha, blendDstAlpha]; };
  assert.deepEqual(factors(thick), [THREE.OneFactor, THREE.OneMinusSrcColorFactor, THREE.ConstantAlphaFactor, THREE.OneMinusSrcAlphaFactor]);
  assert.deepEqual(factors(plain), [THREE.OneFactor, THREE.OneMinusSrcAlphaFactor, THREE.ConstantAlphaFactor, THREE.OneMinusSrcAlphaFactor]);
  look.values(null); assert.deepEqual(state(thick), alone);
  look.set(false); assert.deepEqual([plain, thick].map(state), before);
  look.dispose();
});
