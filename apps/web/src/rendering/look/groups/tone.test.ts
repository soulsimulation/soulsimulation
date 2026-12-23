import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { LookNext, type LookFrameContext, type LookValues } from '../index.ts';
import { compileUnderLook } from '../first-load.ts';
import { resolveLook } from '../record.ts';
import { WORLD_LOOKS } from '../worlds.ts';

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
