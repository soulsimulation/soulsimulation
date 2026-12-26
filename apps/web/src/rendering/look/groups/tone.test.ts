import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookFrameContext, type LookValues } from '../index.ts';
import { compileUnderLook } from '../first-load.ts';
import { resolveLook } from '../record.ts';
import { WORLD_LOOKS } from '../worlds.ts';
import { lookLayers } from '../presets.ts';
import { GLOW_TURNS, MOON_GLOW, SKIN_GLOW, SKIN_KEEPS, TOE_GLSL, TOOK_GLSL } from './tone.ts';
import { GRADE_A, GRADE_B, setGrade } from '../../../atmosphere/grade.ts';
import { humanoidMaterial } from '../../../humanoid/material.ts';

type Shader = Parameters<THREE.Material['onBeforeCompile']>[0];
/** The page as far as the curve sees it: a renderer with the page's own curve and exposure, and the look over it. */
function page(tone: LookValues['tone'], search = '?look=next') {
  const scene = new THREE.Scene();
  const renderer = { toneMapping: THREE.CustomToneMapping as THREE.ToneMapping, toneMappingExposure: 1, renderLists: { get: () => ({ opaque: [], transmissive: [], transparent: [] }) } } as unknown as THREE.WebGLRenderer;
  const look = new LookNext({ worldId: 'w', tier: 'full', search, renderer, scene, available: true, worlds: { w: { tone } } });
  const now = { light: { setLookScale() {} }, daylight: 1 } as unknown as LookFrameContext;
  /** One frame; `own`: the page writes its exposure first, as it does whenever the world is drawn. */
  const frame = (daylight: number | null, own?: number) => { if (own !== undefined) renderer.toneMappingExposure = own; look.frame({ ...now, daylight }); return renderer.toneMappingExposure; };
  return { look, scene, renderer, frame };
}
const near = (a: number, b: number) => assert.ok(Math.abs(a - b) < 1e-9, `${a} is not ${b}`);

void test('the exposure follows the record by day and by night, over the page\'s own, and comes back exactly', () => {
  const { look, renderer, frame } = page({ curve: 'agx', exposure: 2, nightExposure: 3 });
  near(frame(1, 1), 2); near(frame(0, 1.4), 4.2); near(frame(null, 1), 2);
  const dusk = frame(0.3, 1.2); assert.ok(dusk > 2.4 && dusk < 3.6, String(dusk));
  frame(0, 1.4); look.set(false);
  assert.deepEqual([renderer.toneMapping, renderer.toneMappingExposure], [THREE.CustomToneMapping, 1.4]);
});

void test('frames in which the page leaves its exposure alone do not add up', () => {
  const { look, renderer, frame } = page({ exposure: 1.5 });
  near(frame(1, 1), 1.5); near(frame(1), 1.5); near(frame(1), 1.5);
  renderer.toneMappingExposure = 1.2; look.set(false); assert.equal(renderer.toneMappingExposure, 1.2, 'the page wrote last');
});

/** What three gives the driver for a material: its hook over a fresh shader, the chunks still to be put in. */
const text = (m: THREE.Material) => { const s = { vertexShader: '', fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as Shader; m.onBeforeCompile(s, null as unknown as THREE.WebGLRenderer); return s.fragmentShader; };

void test('each curve is three\'s own function in the place of the page\'s, and only there', () => {
  assert.match(THREE.ShaderChunk.tonemapping_fragment, /gl_FragColor\.rgb = toneMapping\( gl_FragColor\.rgb \);/);
  const lit = new THREE.MeshStandardMaterial(), sign = new THREE.MeshBasicMaterial({ toneMapped: false }), own = new THREE.ShaderMaterial();
  const { look, scene } = page({ curve: 'neutral' }, '');
  for (const m of [lit, sign, own]) scene.add(new THREE.Mesh(new THREE.BufferGeometry(), m));
  const plain = text(lit), key = lit.customProgramCacheKey();
  look.set(true);
  for (const [curve, name] of [['neutral', 'NeutralToneMapping'], ['agx', 'AgXToneMapping']] as const) {
    look.values({ tone: { curve } });
    assert.match(THREE.ShaderChunk.tonemapping_pars_fragment, new RegExp(`vec3 ${name}\\( vec3 color \\)`));
    assert.match(text(lit), new RegExp(`#define toneMapping ${name}\\s+#endif\\s+#include <tonemapping_fragment>\\s+#undef toneMapping`));
    assert.ok(lit.customProgramCacheKey().includes(name)); assert.ok(!text(sign).includes('#define toneMapping')); assert.equal(own.onBeforeCompile, compileUnderLook(own));
  }
  for (const curve of ['page', 'filmic' as 'page'] as const) { look.values({ tone: { curve } }); assert.equal(text(lit), plain); assert.equal(lit.customProgramCacheKey(), key); }
  look.dispose();
});

void test('the veil comes off before the curve, whichever it is', () => {
  const { look, scene } = page({ veil: 0.04 }, ''), lit = new THREE.MeshStandardMaterial(); scene.add(new THREE.Mesh(new THREE.BufferGeometry(), lit));
  look.set(true);
  for (const curve of ['page', 'agx'] as const) {
    look.values({ tone: { curve } });
    const t = text(lit), at = t.indexOf('gl_FragColor.rgb -=');
    assert.ok(t.startsWith('uniform float uToneVeil;') && at > t.indexOf('#include <opaque_fragment>') && at < t.indexOf('#include <tonemapping_fragment>'));
    assert.equal(t.includes('#define toneMapping'), curve === 'agx');
  }
  look.values({ tone: { curve: 'page', veil: 0 } }); assert.ok(!text(lit).includes('uToneVeil'));
  look.dispose();
});

void test('far land with a shader of its own takes the ground\'s curve; a sky or a see-through layer does not', () => {
  const fragmentShader = 'void main() {\n#include <colorspace_fragment>\n}', of = (more: THREE.ShaderMaterialParameters) => new THREE.ShaderMaterial({ fragmentShader, ...more });
  const land = of({ fog: true }), sky = of({ fog: false }), mist = of({ fog: true, transparent: true });
  const { look, scene } = page({ curve: 'neutral' }, ''); for (const m of [land, sky, mist]) scene.add(new THREE.Mesh(new THREE.BufferGeometry(), m));
  look.set(true);
  const s = { vertexShader: '', fragmentShader, uniforms: {} } as unknown as Shader; land.onBeforeCompile(s, null as unknown as THREE.WebGLRenderer);
  assert.match(s.fragmentShader, /gl_FragColor\.rgb = NeutralToneMapping\( gl_FragColor\.rgb \);\s+#endif\s+#include <colorspace_fragment>/);
  for (const m of [sky, mist]) assert.equal(m.onBeforeCompile, compileUnderLook(m));
  look.dispose();
});

void test('a phone draws a world with the same curve', () => {
  for (const [id, world] of Object.entries(WORLD_LOOKS)) assert.deepEqual(resolveLook('phone', world).tone, resolveLook('full', world).tone, id);
});

/** A formula of the shader, worked out here. */
const least = (glsl: string) => new Function('sqrt', 'least', `return ${glsl}`).bind(null, Math.sqrt) as (n: number) => number, toe = least(TOE_GLSL), took = least(TOOK_GLSL);
void test('dark wood stays brown through Neutral and gets no brighter; as it was, the blue in it goes', () => {
  assert.match(THREE.ShaderChunk.tonemapping_pars_fragment, /float offset = x < 0\.08 \? x - 6\.25 \* x \* x : 0\.04;\s+color -= offset;/, 'what three\'s curve does in the dark');
  const luma = (c: number[]) => c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722, share = (c: number[]) => c.map((v) => v / (c[0] + c[1] + c[2])), curve = (c: number[]) => { const off = toe(Math.min(...c)); return c.map((v) => v - off); };
  for (const own of [[0.05, 0.045, 0.02], [0.08, 0.052, 0.03], [0.01, 0.02, 0.035], [0.3, 0.25, 0.15], [0.002, 0.002, 0.001]]) {
    const as = curve(own), wanted = own.map((v) => v * (1 - toe(Math.min(...own)) / luma(own))), more = took(Math.min(...wanted)), kept = curve(wanted.map((v) => v + more));
    kept.forEach((v, i) => assert.ok(Math.abs(share(kept)[i] - share(own)[i]) < 1e-6 && Math.abs(v - wanted[i]) < 1e-9, `${own}: ${kept}`));
    assert.ok(Math.abs(luma(kept) - luma(as)) < 1e-9, `${own}: as bright as before`);
  }
  const olive = share(curve([0.05, 0.045, 0.02])); assert.ok(olive[2] < 0.05, String(olive));
});

void test('Mars College keeps half the colour of what is dark by night; Eden and Little Martians draw with the text they had', () => {
  const of = (id: string) => resolveLook('full', ...lookLayers(WORLD_LOOKS[id])), eden = of('eden-2026-1'), mars = of('mars-2027-1'), martians = of('verdelis-eden-1');
  assert.deepEqual([eden, mars, martians].map((r) => r.tone.nightColour), [0, 0.5, 0]);
  const { look, scene } = page({ curve: 'neutral' }, ''), lit = new THREE.MeshStandardMaterial(); scene.add(new THREE.Mesh(new THREE.BufferGeometry(), lit)); look.set(true);
  assert.ok(!text(lit).includes('uToneDark'));
  look.values({ tone: { nightColour: 0.5 } }); const t = text(lit), at = t.indexOf('if ( uToneDark > 0.0 )');
  assert.ok(t.startsWith('uniform float uToneDark;') && at > t.indexOf('#include <opaque_fragment>') && at < t.indexOf('#define toneMapping NeutralToneMapping'));
  look.values({ tone: { curve: 'agx' } }); assert.ok(!text(lit).includes('uToneDark'), 'only Neutral does that'); look.dispose();
});

type Rgb = readonly number[];
const LUMA = [0.2126, 0.7152, 0.0722], dot = (a: Rgb, b: Rgb) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], ramp = (a: number, b: number, x: number) => { const t = Math.min(1, Math.max(0, (x - a) / (b - a))); return t * t * (3 - 2 * t); };
const linear = (hex: string): Rgb => new THREE.Color(hex).toArray(), display = (v: number) => v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055;
/** The shader's own line for skin, worked out here: it reads the same in both languages. */
const keeps = new Function('uToneNight', 'lit', 'full', 'diffuseColor', 'luma', 'smoothstep', 'max', 'dot', `return ${SKIN_KEEPS}`) as (...a: unknown[]) => number;
/** `skin` in `light` (as bright as the curve gets it) on the screen, 0 to 255, through Neutral and the page's grade of that hour. */
function shown(skin: Rgb, light: Rgb, night: number, mended: boolean): number[] {
  let c = skin.map((v, i) => v * light[i]);
  if (mended && night > 0) {
    const off = toe(Math.min(...c)), lum = dot(c, LUMA), lit = { r: c[0] / skin[0], b: c[2] / skin[2] }, k = keeps(night, lit, c, { rgb: skin }, LUMA, ramp, Math.max, dot);
    c = c.map((v) => (v - off) * (1 - k) + v * (1 - off / lum) * k); const more = took(Math.max(0, Math.min(...c))); c = c.map((v) => v + more);
  }
  const off = toe(Math.min(...c)); c = c.map((v) => v - off); const peak = Math.max(...c);
  if (peak >= 0.76) { const d = 0.24, top = 1 - d * d / (peak + d - 0.76), g = 1 - 1 / (0.15 * (peak - top) + 1); c = c.map((v) => v * top / peak * (1 - g) + top * g); }
  setGrade(1 - night, 0, 0, 0); let e = c.map(display); const l = dot(e, LUMA), shade = 1 - ramp(0, 0.5, l), high = ramp(0.45, 1, l), warm = GRADE_A.w;
  e = e.map((v) => v + (v * v * (3 - 2 * v) - v) * GRADE_A.y).map((v) => l + (v - l) * (1 + GRADE_A.z));
  e = e.map((v, i) => (v + [GRADE_B.x, GRADE_B.y, GRADE_B.z][i] * shade) * (1 + [0.11, 0.022, -0.11][i] * warm * high));
  const grey = GRADE_B.w * (1 - ramp(0.12, 0.55, l)) * (1 - ramp(0.05, 0.25, e[0] - e[2]));
  return e.map((v, i) => Math.round(255 * (v + (l * [0.82, 0.93, 1.18][i] - v) * grey)));
}
void test('skin by night: grey-brown where nothing lights it, as it was beside a lamp and by day', () => {
  // the light a visitor's picture of Little Martians at 22:30 has on a bare arm; a lamp of a warm bulb beside it; a white hall; noon
  const unlit = [0.26, 0.205, 0.215], lamp = [0.578, 0.391, 0.254], bulb = [1.278, 0.853, 0.52], hall = [0.8, 0.78, 0.7], noon = [1.5, 1.42, 1.25], arm = linear('#cead86');
  assert.deepEqual([shown(arm, unlit, 1, false), shown(arm, unlit, 1, true)], [[93, 60, 36], [79, 63, 57]], 'today\'s page shows 70, 62, 63 there');
  for (const hex of ['#f3d4bc', '#ebc29f', '#cead86', '#c99a6e', '#b97750', '#a8683f', '#4e2c1a']) {
    const skin = linear(hex), was = shown(skin, unlit, 1, false), is = shown(skin, unlit, 1, true), orange = (c: number[]) => c[0] - c[2];
    assert.ok(orange(is) < orange(was) * 0.72 && is[0] >= is[1] && Math.abs(dot(is, LUMA) - dot(was, LUMA)) < 4, `${hex}: ${was} to ${is}, no brighter`);
    for (const [name, light, night] of [['lamp', lamp, 1], ['bulb', bulb, 1], ['hall', hall, 1], ['noon', noon, 0]] as const) {
      const a = shown(skin, light, night, false), b = shown(skin, light, night, true); assert.ok(a.every((v, i) => Math.abs(v - b[i]) <= 1), `${hex} ${name}: ${a} to ${b}`);
    }
  }
});

void test('the red that shines through grazed skin is red under the sun, a lamp or a fire, and by moonlight a near grey as bright', () => {
  const red = new Function('uToneNight', 'lit', 'smoothstep', 'max', `return ${GLOW_TURNS}`) as (...a: unknown[]) => number, of = (light: Rgb, night: number) => red(night, { r: light[0], b: light[2] }, ramp, Math.max);
  const moon = [0.1, 0.12, 0.16], warm = [0.3, 0.2, 0.11], sun = [1.5, 1.42, 1.25];
  assert.deepEqual([of(moon, 1), of(warm, 1), of(sun, 0), of(moon, 0)], [1, 0, 0, 0]);
  const grey = MOON_GLOW.match(/0\.\d+/g)!.map(Number), bright = (c: number[]) => c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
  assert.ok(Math.abs(bright(grey) / bright([0.15, 0.05, 0.02]) - 1) < 0.02);
  assert.ok(grey[2] / grey[0] > 0.68, 'and the curve then keeps that skin its colour');
});

void test('only skin is told apart, only under Neutral, and the night comes with the daylight', () => {
  const { look, scene, frame } = page({ curve: 'neutral' }, ''), wall = new THREE.MeshStandardMaterial(), body = humanoidMaterial(new Float32Array(54), 0);
  for (const m of [wall, body]) scene.add(new THREE.Mesh(new THREE.BufferGeometry(), m));
  const of = (m: THREE.Material) => { const s = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as Shader; m.onBeforeCompile(s, null as unknown as THREE.WebGLRenderer); return s; };
  look.set(true); const s = of(body), t = s.fragmentShader, at = t.indexOf('if ( uToneNight > 0.0 && edenHumanRole < 1.5 )');
  assert.ok(t.startsWith('uniform float uToneNight;') && at > t.indexOf('#include <opaque_fragment>') && at < t.indexOf('#define toneMapping NeutralToneMapping') && t.includes(SKIN_KEEPS));
  assert.ok(t.includes(GLOW_TURNS) && !t.includes(SKIN_GLOW), 'the red that shines through skin is found where a body draws it');
  assert.ok(!of(wall).fragmentShader.includes('uToneNight'));
  frame(1); assert.equal(s.uniforms.uToneNight.value, 0); frame(0); assert.equal(s.uniforms.uToneNight.value, 1);
  look.values({ tone: { curve: 'agx' } }); assert.ok(!of(body).fragmentShader.includes('uToneNight')); look.dispose();
});
