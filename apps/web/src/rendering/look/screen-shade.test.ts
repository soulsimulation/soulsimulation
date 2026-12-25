import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import { LookNext } from './index.ts';
import { lampLaw, type VolumeLamp } from './light-volume.ts';
import type { LookPassContext } from './registry.ts';
import { ScreenShade, screenShade, shadeByNight, shadeLean, shadeScale } from './screen-shade.ts';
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

void test('a thing near a lamp takes its light at night only, in a world that asks for it: one small map more, and it comes out as asked for', () => {
  const texts = new Set<string>(), much: number[] = [], drawn: number[] = [], box = new THREE.Mesh(new THREE.BoxGeometry(0.4, 0.4, 0.4), new THREE.MeshStandardMaterial()), scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(60, 2, 0.1, 100);
  box.position.set(0, 0.2, 0); box.castShadow = true; scene.add(box); scene.updateMatrixWorld(true); camera.position.set(0, 2, 5); camera.lookAt(0, 0, 0); camera.updateMatrixWorld(true);
  const lamp: VolumeLamp = { x: 1.5, y: 1, z: 0, weight: 1, radius: 0.5, from: 'subject' }, all = [lamp], law = lampLaw({ reach: 28, soft: 2, limit: 0.3 });
  const ctx = (cast: number) => ({ renderer: { extensions: { has: () => true }, getPixelRatio: () => 1, getClearAlpha: () => 0, getClearColor: (c: THREE.Color) => c, setClearColor: () => {}, setRenderTarget: () => {}, render: () => { drawn.push(1); } }, uniforms: {}, shot: true, scene, camera, dt: 0, groundHeight: () => 0,
    record: { occlusion: { ...screenShade, strength: 1, cast }, subjects: { lamps: ['lamp'] } }, map: () => new THREE.WebGLRenderTarget(4, 4, { count: 2 }), fill: (m: THREE.ShaderMaterial) => { texts.add(m.fragmentShader); if (m.fragmentShader.includes('uCast;') || m.fragmentShader.includes('uCast ')) much.push(m.uniforms.uCast.value as number); } }) as unknown as LookPassContext;
  const shade = new ScreenShade(ctx(1)); shade.draw(ctx(1), 1, { all, law }); shade.draw(ctx(1), 0, { all, law }); shade.draw(ctx(0), 1, { all, law }); shade.draw(ctx(1), 1, { all: [], law }); shade.draw(ctx(1), 1); shade.draw(ctx(1), 0.5, { all, law }); shade.dispose();
  assert.deepEqual(much, [1, 0, 0, 0, 0, 0.5]); assert.equal(drawn.length, 2); assert.equal(texts.size, 4); assert.equal(screenShade.cast, 0);
  assert.deepEqual([null, 40, 0.1, 0, -1.5, -3, -40].map((h) => Math.abs(shadeByNight(h))), [0, 0, 0, 0, 0.5, 1, 1], 'it comes when the sun is gone');
  // what is asked for comes out behind the last pass: its floor, then the light that bounces on a surface of 0.3
  const given = Number([...texts].find((t) => t.includes('GIVEN = '))!.match(/GIVEN = (\d\.\d)/)![1]), comes = (take: number) => { const x = screenShade.least + (1 - screenShade.least) * (1 - given * take), a = 0.3; return 1 - ((x * (2.0404 * a - 0.3324) - 4.7951 * a + 0.6417) * x + 2.7552 * a + 0.6903) * x; };
  for (const take of [0.04, 0.15, 0.25]) assert.ok(Math.abs(comes(take) - take) < 0.01, `${take} comes out as ${comes(take)}`);
});
