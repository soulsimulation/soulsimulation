import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import type { Daylight } from '../../daylight.ts';
import { LookNext, registerLookPass, type LookPass, type LookPassContext } from './index.ts';
import { SCENE_GLSL } from './scene-passes.ts';
import { sceneFinish, type SceneDrawn } from '../WorldLook.ts';

const FLOATS = { extensions: { has: () => true }, getContext: () => ({ getInternalformatParameter: () => [4, 2] }) };
/** A view whose renderer only remembers what was filled, in order. */
function view(tier: 'full' | 'phone' = 'full', device: object = FLOATS) {
  const filled: (string | null)[] = [], shaders: string[] = [], ends: THREE.Material[] = [], scene = new THREE.Scene();
  let to: THREE.WebGLRenderTarget | null = null;
  const renderer = { ...device, toneMappingExposure: 1, renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) }, setRenderTarget: (t: typeof to) => { to = t; },
    render: (s: THREE.Scene) => { const { material } = s.children[0] as THREE.Mesh; filled.push(to ? `${to.width}x${to.height}` : null); if (!to) ends.push(material as THREE.Material); shaders.push(((s.children[0] as THREE.Mesh).material as THREE.ShaderMaterial).fragmentShader); } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier, search: '?look=next', renderer, scene, available: true, worlds: {} });
  const camera = new THREE.PerspectiveCamera(), light = { setLookScale() {} } as unknown as Daylight;
  const draw = (width = 100, height = 60) => {
    look.frame({ camera, light, daylight: 1, night: 0, hour: 12, dt: 0, seconds: 0, target: new THREE.Vector3(), shot: true, groundHeight: () => null });
    const target = new THREE.WebGLRenderTarget(width, height, { depthTexture: new THREE.DepthTexture(width, height) });
    return sceneFinish.get(scene)?.finish({ renderer, camera, target, output: null, contact: new THREE.Texture(), strength: 0.6 } satisfies SceneDrawn);
  };
  return { look, scene, draw, filled, shaders, ends };
}
const pass = (over: Partial<LookPass> = {}) => {
  const said: string[] = [], material = new THREE.ShaderMaterial();
  const off = registerLookPass({ id: 'p', gives: 'light', wants: (r) => r.light.sun > 1, start: () => { said.push('start'); return () => said.push('undo'); },
    draw: (ctx: LookPassContext) => { const to = ctx.map('p', 0.5); ctx.fill(material, to); return to.texture; }, ...over });
  return { said, off };
};

void test('the scene is handed over only while the look is on, on full, a pass wants it and the device can', () => {
  const { said, off } = pass();
  try {
    const { look, scene, draw } = view();
    assert.equal(sceneFinish.has(scene), false, 'nobody wants it');
    look.values({ light: { sun: 2 } }); assert.equal(sceneFinish.has(scene), true);
    draw(); draw(); assert.deepEqual(said, ['start']);
    look.set(false); assert.equal(sceneFinish.has(scene), false); assert.deepEqual(said, ['start', 'undo']);
    look.set(true); draw(); look.values(null); assert.equal(sceneFinish.has(scene), false); assert.deepEqual(said, ['start', 'undo', 'start', 'undo']);
    for (const other of [view('phone'), view('full', { ...FLOATS, extensions: { has: () => false } })]) { other.look.values({ light: { sun: 2 } }); assert.equal(sceneFinish.has(other.scene), false); }
  } finally { off(); }
});

void test('maps follow the scene\'s size, the canvas comes last, and a pass that throws is left out, not the frame', (t) => {
  const warn = t.mock.method(console, 'warn', () => {});
  const good = pass(), bad = pass({ id: 'q', gives: 'shade', ownContact: true, draw: () => { throw Error('no'); } });
  try {
    const { look, scene, draw, filled, shaders } = view(); look.values({ light: { sun: 2 } });
    assert.equal(sceneFinish.get(scene)?.ownContact, true); assert.equal(draw(), true); assert.equal(sceneFinish.get(scene)?.ownContact, false, 'the page\'s own shading is back'); assert.deepEqual(filled, ['50x30', null]);
    assert.ok(shaders[1].includes('lookEnlarge( tMap0, uMap0 )') && !shaders[1].includes('tMap1') && shaders[1].includes('tContact'));
    draw(40, 20); assert.deepEqual(filled.slice(2), ['20x10', null]);
    assert.equal(warn.mock.callCount(), 1); assert.deepEqual(bad.said, ['start', 'undo']);
    look.dispose();
  } finally { good.off(); bad.off(); }
});

void test('a pass with nothing to give for a while costs no new program when it gives again', () => {
  let gives = true; const { off } = pass({ draw: (ctx) => { const to = ctx.map('p', 0.5); return gives ? to.texture : null; } });
  try {
    const { look, draw, ends } = view(), gone: THREE.Material[] = []; look.values({ light: { sun: 2 } });
    for (const g of [true, false, true, false]) { gives = g; draw(); }
    assert.equal(ends.length, 4); assert.notEqual(ends[0], ends[1]); assert.equal(ends[2], ends[0]); assert.equal(ends[3], ends[1]);
    for (const m of new Set(ends)) m.addEventListener('dispose', () => gone.push(m));
    look.set(false); assert.deepEqual(new Set(gone), new Set(ends)); assert.equal(gone.length, 2, 'off: both are let go');
    look.dispose();
  } finally { off(); }
});

void test('a pass the middle level leaves out is not drawn, and the end of the frame keeps its program', () => {
  for (const gives of ['shade', 'light'] as const) {
    let drew = 0; const { off } = pass({ gives, draw: (ctx) => { drew++; const to = ctx.map('p', 0.5); return to.texture; } });
    try {
      const { look, draw, ends } = view(), nothing = () => [...(ends.at(-1) as THREE.ShaderMaterial).uniforms.tMap0.value.image.data]; look.values({ light: { sun: 2 } });
      draw(); assert.equal(drew, 1); look.level.without.add('p'); draw(); draw(40, 20); assert.equal(drew, 1); assert.equal(ends[1], ends[0]); assert.equal(ends[2], ends[0]);
      assert.deepEqual(nothing(), gives === 'shade' ? [255, 255, 255, 255] : [0, 0, 0, 255]);
      look.set(false); assert.equal(look.level.without.size, 0); look.dispose();
    } finally { off(); }
  }
});

void test('the steps for the pictures change the record of this view only, and come off again', () => {
  const { look } = view(), whole = look.record.air.rows; look.values({ air: { beams: 4 } });
  look.steps(3); assert.deepEqual([look.record.air.rows, look.level.taken], [216, 3]); look.values({ air: { glow: 0.02 } }); assert.equal(look.record.air.rows, 216, 'also in the next record');
  look.steps(0); assert.equal(look.record.air.rows, whole); look.dispose();
});

void test('the share of sky and bounced light goes into the alpha of opaque lit materials, when a pass shades', () => {
  const { off } = pass({ gives: 'shade' });
  try {
    const { look, scene } = view(), lit = [new THREE.MeshStandardMaterial(), new THREE.MeshLambertMaterial(), new THREE.MeshPhongMaterial(), new THREE.MeshToonMaterial()], not = [new THREE.MeshStandardMaterial({ transparent: true }), new THREE.MeshBasicMaterial()];
    for (const m of [...lit, ...not]) scene.add(new THREE.Mesh(new THREE.BufferGeometry(), m));
    look.values({ light: { sun: 2 } }); look.scan(scene);
    const text = (m: THREE.Material, lib: 'standard' | 'lambert' | 'phong' | 'toon' | 'basic') => { const shader = { ...THREE.ShaderLib[lib], uniforms: {} } as unknown as Parameters<THREE.Material['onBeforeCompile']>[0]; m.onBeforeCompile(shader, null as unknown as THREE.WebGLRenderer); return shader.fragmentShader; };
    for (const [i, lib] of (['standard', 'lambert', 'phong', 'toon'] as const).entries()) assert.ok(text(lit[i], lib).includes('gl_FragColor.a = 1.0 - lookPart;'), lib);
    for (const [i, lib] of (['standard', 'basic'] as const).entries()) assert.ok(!text(not[i], lib).includes('uLookShare'), lib);
    assert.match(text(not[1], 'basic'), /void lookDrawn\(\)[^]*void main\(\) \{ lookDrawn\(\); gl_FragColor = clamp\( gl_FragColor, 0\.0, 1\.0 \); \}\s*$/, 'every material ends in the canvas\'s range');
    const glow = [new THREE.SpriteMaterial({ blending: THREE.AdditiveBlending }), new THREE.ShaderMaterial({ blending: THREE.CustomBlending, blendSrc: THREE.OneFactor, blendDst: THREE.OneMinusSrcColorFactor, fragmentShader: 'void main() { gl_FragColor = vec4( 0.1 ); }' })], cover = new THREE.ShaderMaterial({ blending: THREE.CustomBlending });
    for (const m of [...glow, cover]) scene.add(new THREE.Mesh(new THREE.BufferGeometry(), m)); look.scan(scene);
    const alpha = (m: THREE.Material) => [m.blending, m.blendSrc, m.blendDst, m.blendSrcAlpha, m.blendDstAlpha];
    const marked = [[THREE.CustomBlending, THREE.OneFactor, THREE.OneFactor, THREE.OneFactor, THREE.OneMinusSrcAlphaFactor], [THREE.CustomBlending, THREE.OneFactor, THREE.OneMinusSrcColorFactor, THREE.OneFactor, THREE.OneMinusSrcAlphaFactor]];
    assert.deepEqual(glow.map(alpha), marked, 'glow lessens the share by its own brightness');
    look.values({ light: { sun: 3 } }); assert.deepEqual(glow.map(alpha), marked, 'also when asked again');
    const keys = glow.map((m) => m.customProgramCacheKey()); assert.ok(keys[0].includes('glow-share-byAlpha') && keys[1].includes('glow-share-plain'));
    assert.equal(cover.blendSrcAlpha, null, 'what covers, covers the share');
    look.set(false); assert.deepEqual([glow[0].blending, glow[0].blendSrcAlpha, glow[1].blendDstAlpha], [THREE.AdditiveBlending, null, null], 'the look is off: as they were');
    look.dispose();
  } finally { off(); }
});

void test('a surface\'s side is taken from inside the picture at its rim, and from the nearer neighbour elsewhere', () => {
  const rule = /bool right = ([^;]*), above = ([^;]*);/.exec(SCENE_GLSL)!; // the shader's own words, which are also JavaScript
  const at = (words: string, axis: 'x' | 'y', pixel: number, next: number, before: number) => {
    const own = { p: { [axis]: pixel }, last: { [axis]: 99 }, r: { z: next }, l: { z: before }, u: { z: next }, d: { z: before }, abs: Math.abs };
    return new Function(...Object.keys(own), `return ${words};`)(...Object.values(own)) as boolean;
  };
  for (const [words, axis] of [[rule[1], 'x'], [rule[2], 'y']] as const) {
    assert.equal(at(words, axis, 0, 5, 0), true, 'first: the next one, though the one outside, the pixel itself, is nearer'); assert.equal(at(words, axis, 99, 0, 5), false, 'last: the one before');
    assert.equal(at(words, axis, 50, -1, 2), true); assert.equal(at(words, axis, 50, 3, -2), false);
  }
});
