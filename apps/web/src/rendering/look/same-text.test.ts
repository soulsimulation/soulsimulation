import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { sameText } from './same-text.ts';
import { roughReadsOnce } from './environment/rough.ts';
import type { LookShader } from './registry.ts';
import { WindPatches } from '../../atmosphere/wind.ts';
import { leafMaterial } from '../../gen-mesh/small-scatter.ts';
import { wornRoad } from '../../gen-mesh/worn-road.ts';
import { installAtmosphereChunks } from '../../atmosphere/chunks.ts';
import './scene-passes.ts';
import './groups/air.ts';
import './groups/bloom.ts';
import './groups/occlusion.ts';
import { resolveLook } from './record.ts';
import { lookPatches } from './registry.ts';
import { MaterialLib } from '../../gen-mesh/materials.ts';
import { applyBuildingFinish, mergedRealismMaterial } from '../../WorldEdenRealism.ts';

/** What is left of a shader for the card: three's parts in place, and only the lines whose conditions hold. */
function left(text: string, defines: readonly string[]): string {
  const whole = (t: string): string => t.replace(/^[ \t]*#include +<([\w.]+)>/gm, (_, n: string) => whole((THREE.ShaderChunk as Record<string, string>)[n]));
  const known = new Map(defines.map((d) => [d.split(' ')[0], d.split(' ')[1] ?? '1'])), out: string[] = [], stack: { on: boolean; had: boolean; outer: boolean }[] = [];
  const holds = (c: string) => { const js = c.replace(/\/\/.*$/, '').replace(/defined\s*\(\s*(\w+)\s*\)/g, (_, n: string) => known.has(n) ? '1' : '0').replace(/\b[A-Za-z_]\w*\b/g, (n) => known.get(n) ?? '0'); return !!(new Function(`return (${js})`) as () => unknown)(); };
  for (const line of whole(text).split('\n')) {
    const on = stack.every((x) => x.on), [, word, rest = ''] = /^\s*#\s*(ifdef|ifndef|if|elif|else|endif|define|undef)\b\s*(.*)$/.exec(line) ?? [], top = stack.at(-1);
    if (word === 'ifdef' || word === 'ifndef' || word === 'if') { const ok = on && (word === 'if' ? holds(rest) : known.has(rest.trim().split(/\s/)[0]) === (word === 'ifdef')); stack.push({ on: ok, had: ok, outer: on }); }
    else if (word === 'elif' && top) { const ok = top.outer && !top.had && holds(rest); top.on = ok; top.had ||= ok; }
    else if (word === 'else' && top) { top.on = top.outer && !top.had; top.had = true; }
    else if (word === 'endif') stack.pop();
    else if (on && word === 'define') known.set(rest.split(/[\s(]/)[0], rest.replace(/^\S+\s*/, '') || '1');
    else if (on && word === 'undef') known.delete(rest.trim());
    else if (on && line.trim()) out.push(line.trim());
  }
  return out.join('\n');
}
const LIGHTS = ['NUM_DIR_LIGHTS 1', 'NUM_SPOT_LIGHTS 0', 'NUM_POINT_LIGHTS 0', 'NUM_HEMI_LIGHTS 1', 'NUM_RECT_AREA_LIGHTS 0', 'NUM_SUN_LIGHTS 0', 'STANDARD', 'USE_ENVMAP', 'ENVMAP_TYPE_CUBE', 'USE_FOG', 'OPAQUE'];
const make = (patch = true, wind = ''): LookShader => {
  const s = { vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader, uniforms: {} } as unknown as LookShader;
  if (wind) { s.vertexShader = `varying float vEdenGust;\n${s.vertexShader.replace('#include <begin_vertex>', '#include <begin_vertex>\nvEdenGust=0.5;')}`; s.fragmentShader = `varying float vEdenGust;\n${s.fragmentShader.replace('#include <color_fragment>', `#include <color_fragment>\ndiffuseColor.rgb*=1.0+vEdenGust*${wind};`)}`; }
  if (patch) { assert.notEqual(roughReadsOnce.patch!(s, null!), false); sameText(s); }
  return s;
};

void test('surfaces with and without colours, sides, flat faces and wind have one fragment text; without this they had as many as there are sorts', () => {
  const sorts: [string[], string?][] = [[[]], [['USE_COLOR']], [['USE_COLOR', 'DOUBLE_SIDED']], [['DOUBLE_SIDED']], [['FLIP_SIDED']], [['FLAT_SHADED']], [['USE_COLOR', 'FLAT_SHADED', 'DOUBLE_SIDED']], [['USE_COLOR', 'USE_INSTANCING', 'USE_INSTANCING_COLOR']], [['USE_COLOR'], '.32'], [['USE_COLOR'], '.12'], [['USE_COLOR'], '0.0']];
  const texts = (patch: boolean) => new Set(sorts.map(([d, wind]) => left(make(patch, wind).fragmentShader, [...LIGHTS, ...d])));
  assert.equal(texts(true).size, 1); assert.equal(texts(false).size, 9);
});

void test('what the fragment part reads, the vertex part gives: white where there are no colours, no normal where faces are flat, the wind in the colour', () => {
  const vertex = (d: string[], wind?: string) => left(make(true, wind).vertexShader, [...LIGHTS, ...d]), count = (t: string, x: string) => t.split(x).length - 1;
  for (const d of [[], ['USE_COLOR'], ['FLAT_SHADED'], ['USE_COLOR', 'USE_INSTANCING', 'USE_INSTANCING_COLOR'], ['USE_COLOR_ALPHA', 'FLAT_SHADED']]) { const v = vertex(d); assert.equal(count(v, 'varying vec4 vColor;'), 1, d.join()); assert.equal(count(v, 'varying vec3 vNormal;'), 1, d.join()); assert.ok(v.includes('vColor = vec4( 1.0 );')); }
  assert.ok(vertex(['FLAT_SHADED']).includes('vNormal = vec3( 0.0 );')); assert.ok(!vertex([]).includes('vNormal = vec3( 0.0 );'));
  const v = vertex(['USE_COLOR'], '.32'); assert.ok(v.indexOf('vEdenGust=0.5;') < v.indexOf('vColor.rgb *= 1.0 + vEdenGust * .32;') && v.includes('vColor.rgb *= 1.0'));
});

void test('single leaves, lit parts and the page\'s own wind, as the page makes them, have the text of a plain surface; what sets them apart is a number (#10723)', () => {
  const sway = new THREE.MeshStandardMaterial({ vertexColors: true }), top = new THREE.Group(), crown = new THREE.Mesh(new THREE.BoxGeometry(), sway); crown.userData.edenWindMode = 'crown'; top.add(crown); assert.equal(new WindPatches().scan(top, 0), 1);
  const of = (m: THREE.Material) => { const s = make(false); m.onBeforeCompile(s, null!); roughReadsOnce.patch!(s, null!); sameText(s); return s; }, text = (s: LookShader) => left(s.fragmentShader, [...LIGHTS, 'USE_COLOR', 'DOUBLE_SIDED']);
  const plain = of(new THREE.MeshStandardMaterial({ vertexColors: true })), leaf = of(leafMaterial()), glow = of(new MaterialLib().get('emissive', undefined, { vertexColors: true, glow: 1, vertexGlow: true })), tree = of(sway);
  assert.equal(text(leaf), text(plain)); assert.equal(text(glow), text(plain)); assert.equal(text(tree), text(plain));
  assert.deepEqual([plain, leaf, glow, tree].map((s) => (s.uniforms.uSameText.value as THREE.Vector2).toArray()), [[0, 0], [0, 1], [1, 0], [0, 0]]);
  assert.match(text(plain), /totalEmissiveRadiance \*= mix\( vec3\( 1\.0 \), vColor\.rgb, uSameText\.x \);/); assert.match(text(plain), /gl_FrontFacing \|\| uSameText\.y > 0\.0/);
  assert.match(tree.vertexShader, /uniform float uEdenGust;/); assert.match(tree.vertexShader, /vColor\.rgb \*= 1\.0 \+ vEdenGust \* uEdenGust;/);
});

void test('a road and a worn way have one text under the whole look, though a way\'s edge is cut softly; what the look writes into alpha stays out of the way\'s, whose alpha is its cover (#10723)', () => {
  installAtmosphereChunks(); const record = resolveLook('full', { bloom: { strength: 0.05 }, air: { haze: 500 }, occlusion: { strength: 1 }, environment: { on: true } });
  const of = (m: THREE.Material) => { const s = make(false); m.onBeforeCompile(s, null!); const mine = lookPatches().filter((p) => p.patch && p.applies(m, null, record, 'full')); for (const p of mine) assert.notEqual(p.patch!(s, { material: m, record, tier: 'full' }), false, p.id); return { s, ids: mine.map((p) => p.id) }; };
  const road = wornRoad([0.1, 0.1, 0.1], 0.5), way = wornRoad([0.3, 0.3, 0.3], 0.5, 1.1), a = of(road), b = of(way), given = (x: LookShader) => ['uRut', 'uShareFree', 'uBloomFree'].map((n) => x.uniforms[n].value);
  assert.deepEqual(b.ids, a.ids); for (const id of ['sky-share', 'air-distance', 'bloom-light', 'same-text']) assert.ok(a.ids.includes(id), id);
  const text = (x: LookShader, more: string[]) => left(x.fragmentShader, [...LIGHTS.filter((d) => d !== 'OPAQUE'), 'USE_COLOR', 'DOUBLE_SIDED', ...more]);
  assert.equal(text(b.s, ['ALPHA_TO_COVERAGE']), text(a.s, ['OPAQUE'])); assert.deepEqual([given(a.s), given(b.s)], [[0, 1, 1], [1.1, 0, 0]]);
  assert.match(text(a.s, []), /if \( uLookShare \* uShareFree > 0\.0 \)/); assert.match(text(a.s, []), /bloomLight = uBloomFree \*/); assert.equal(road.customProgramCacheKey(), way.customProgramCacheKey());
});

void test('a text that somebody has already changed there is left as it is, in both its parts', () => {
  const s = make(false), own = s.fragmentShader = s.fragmentShader.replace('#include <color_fragment>', 'diffuseColor *= 0.5;').replace('#include <normal_fragment_begin>', 'vec3 normal = vec3( 0.0, 1.0, 0.0 );'), v = s.vertexShader;
  sameText(s); assert.equal(s.fragmentShader, own); assert.equal(s.vertexShader, v);
});

void test('a building\'s walls, roof and floor have one fragment text, merged and not merged', () => {
  const surface = (layer: 'wall' | 'roof' | 'floor') => { const m = new THREE.MeshStandardMaterial({ roughness: layer === 'wall' ? 0.95 : 0.7, vertexColors: true }); assert.ok(applyBuildingFinish(m, layer)); return m; };
  const text = (m: THREE.Material, stage: 'vertexShader' | 'fragmentShader') => { const s = make(false); m.onBeforeCompile(s, null!); roughReadsOnce.patch!(s, null!); sameText(s); return left(s[stage], [...LIGHTS, 'USE_COLOR', ...Object.keys(m.defines ?? {})]); };
  const all = (['wall', 'roof', 'floor'] as const).flatMap((l) => { const m = surface(l); return [m, mergedRealismMaterial(m)!]; });
  assert.equal(new Set(all.map((m) => text(m, 'fragmentShader'))).size, 1);
  for (const m of all) for (const [, name] of text(m, 'fragmentShader').matchAll(/varying \w+ (vEden\w+)/g)) assert.match(text(m, 'vertexShader'), new RegExp(`\\b${name}=`), `${name} is given`);
  assert.doesNotMatch(all.map((m) => text(m, 'vertexShader')).join(''), /\bflat\s/, 'a Mac would write the corners of every draw anew');
});
