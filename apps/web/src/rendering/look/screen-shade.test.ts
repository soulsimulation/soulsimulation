import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import { LookNext } from './index.ts';
import { DEFAULT_LOOK } from './presets.ts';
import { screenShade, shadeLean, shadeScale } from './screen-shade.ts';
import { sceneFinish } from '../WorldLook.ts';

function view(floats: boolean, ratio = 1) {
  const filled: string[] = [], scene = new THREE.Scene(); let to: THREE.WebGLRenderTarget | null = null;
  const renderer = { extensions: { has: (name: string) => floats || name === 'EXT_color_buffer_half_float' }, getContext: () => ({ getInternalformatParameter: () => [4] }), getPixelRatio: () => ratio, toneMappingExposure: 1,
    renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, setRenderTarget: (t: typeof to) => { to = t; }, render: () => { filled.push(to ? `${to.width}x${to.height}` : 'canvas'); } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'full', search: '?look=next', renderer, scene, available: true, worlds: {} });
  const draw = () => {
    look.frame({ camera: new THREE.PerspectiveCamera(), light: { setLookScale() {} } as unknown as Daylight, daylight: 1, night: 0, hour: 12, dt: 0, seconds: 0, target: new THREE.Vector3(), shot: true, groundHeight: () => null });
    sceneFinish.get(scene)!.finish({ renderer, camera: new THREE.PerspectiveCamera(), target: new THREE.WebGLRenderTarget(160, 80, { depthTexture: new THREE.DepthTexture(160, 80) }), output: null, contact: new THREE.Texture(), strength: 0.6 });
  };
  return { look, scene, draw, filled };
}

void test('a world that says nothing keeps the page\'s own contact shading; one that asks gets the soft one instead', () => {
  const { look, scene, draw, filled } = view(true);
  assert.equal(screenShade.strength, 0); assert.equal(sceneFinish.has(scene), false);
  look.values({ occlusion: { strength: 1 } }); assert.equal(sceneFinish.get(scene)?.ownContact, true);
  draw(); assert.deepEqual(filled, ['80x40', '80x40', '80x40', '80x40', 'canvas']);
  look.dispose();
});

void test('a device that cannot keep exact distances falls back to the page\'s own', (t) => {
  t.mock.method(console, 'warn', () => {});
  const { look, scene, draw, filled } = view(false); look.values({ occlusion: { strength: 1 } });
  draw(); assert.deepEqual(filled, ['canvas']); assert.equal(sceneFinish.get(scene)?.ownContact, false);
  look.dispose();
});

void test('a sharp screen costs no more, and a page that had to draw fewer pixels looks along fewer lines', () => {
  assert.deepEqual([0.7, 1, 2].map((ratio) => shadeScale(ratio, 0.5)), [0.5, 0.5, 0.25]);
  const { look, draw, filled } = view(true, 2); look.values({ occlusion: { strength: 1 } }); draw(); assert.equal(filled[0], '40x20'); look.dispose();
  assert.deepEqual([shadeLean('auto', 1, false), shadeLean('auto', 0.85, false), shadeLean('auto', 0.85, true), shadeLean('full', 0.5, false), shadeLean('lean', 2, true)], [false, true, false, false, true]);
});

void test('wheel tracks stay readable: with the soft shading they are drawn darker, and nothing else is', () => {
  const { look, scene } = view(true), mark = new THREE.MeshStandardMaterial(), land = new THREE.MeshStandardMaterial();
  for (const [name, m] of [['tire-tracks camp-tracks', mark], ['entity-terrain 0,0', land]] as const) { const mesh = new THREE.Mesh(new THREE.BufferGeometry(), m); mesh.name = name; scene.add(mesh); }
  const text = (m: THREE.Material) => { const s = { vertexShader: '', fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0]; m.onBeforeCompile(s, null as unknown as THREE.WebGLRenderer); return s.fragmentShader; };
  const { marks, markLight } = DEFAULT_LOOK.occlusion!; assert.ok(markLight! > 0.5 && markLight! < 1);
  look.set(false); look.set(true); // it looks through the scene when it comes on
  look.values({ occlusion: { strength: 1, marks, markLight } });
  assert.match(text(mark), /#include <color_fragment>\s+diffuseColor\.rgb \*= uMarkLight;/); assert.ok(!text(land).includes('uMarkLight'));
  look.values({ occlusion: { strength: 0, marks, markLight } }); assert.ok(!text(mark).includes('uMarkLight'), 'the page\'s own shading does it there');
  look.dispose();
});
