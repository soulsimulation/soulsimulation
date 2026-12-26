import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { glassInOnePass, sameTextIn } from './phone-same-text.ts';

type Parts = Record<string, string>;
const own = () => ({ ...(THREE.ShaderChunk as unknown as Parts) });
/** What is left of a shader for the card: three's parts in place, and only the lines whose conditions hold. */
function left(text: string, parts: Parts, defines: readonly string[]): string {
  const whole = (t: string): string => t.replace(/^[ \t]*#include +<([\w.]+)>/gm, (_, n: string) => whole(parts[n]));
  const known = new Map(defines.map((d) => [d.split(' ')[0], d.split(' ')[1] ?? '1'])), out: string[] = [], stack: { on: boolean; had: boolean; outer: boolean }[] = [];
  const holds = (c: string) => { const js = c.replace(/\/\/.*$/, '').replace(/defined\s*\(\s*(\w+)\s*\)/g, (_, n: string) => known.has(n) ? '1' : '0').replace(/\b[A-Za-z_]\w*\b/g, (n) => known.get(n) ?? '0'); return !!new Function(`return (${js});`)(); };
  for (const line of whole(text).split('\n')) {
    const on = stack.every((x) => x.on), [, word, rest = ''] = /^\s*#\s*(ifdef|ifndef|if|elif|else|endif|define)\b\s*(.*)$/.exec(line) ?? [], top = stack.at(-1);
    if (word === 'ifdef' || word === 'ifndef' || word === 'if') { const ok = on && (word === 'if' ? holds(rest) : known.has(rest.trim().split(/\s/)[0]) === (word === 'ifdef')); stack.push({ on: ok, had: ok, outer: on }); }
    else if (word === 'elif' && top) { const ok = top.outer && !top.had && holds(rest); top.on = ok; top.had ||= ok; }
    else if (word === 'else' && top) { top.on = top.outer && !top.had; top.had = true; }
    else if (word === 'endif') stack.pop();
    else if (on && word === 'define') known.set(rest.split(/[\s(]/)[0], rest.replace(/^\S+\s*/, '') || '1');
    else if (on && line.trim()) out.push(line.trim());
  }
  return out.join('\n');
}
const LIGHTS = ['NUM_DIR_LIGHTS 1', 'NUM_SPOT_LIGHTS 0', 'NUM_POINT_LIGHTS 0', 'NUM_HEMI_LIGHTS 1', 'NUM_RECT_AREA_LIGHTS 0', 'USE_FOG'];
const SORTS = [[], ['USE_COLOR'], ['USE_COLOR', 'DOUBLE_SIDED'], ['DOUBLE_SIDED'], ['FLIP_SIDED'], ['FLAT_SHADED'], ['USE_COLOR', 'FLAT_SHADED', 'DOUBLE_SIDED'], ['USE_COLOR_ALPHA', 'FLAT_SHADED']];
const text = (kind: keyof typeof THREE.ShaderLib, stage: 'vertexShader' | 'fragmentShader', parts: Parts, d: readonly string[]) => left(THREE.ShaderLib[kind][stage], parts, [...LIGHTS, ...d]);

void test('#11010: on a phone a standard surface has one fragment text, with and without colours, sides and flat faces', () => {
  const parts = own(), texts = () => new Set(SORTS.map((d) => text('standard', 'fragmentShader', parts, d))).size;
  assert.ok(texts() >= 6, 'without this: nearly one for each sort'); assert.equal(sameTextIn(parts), true); assert.equal(texts(), 1);
});

void test('what the fragment part reads, the vertex part gives; what is not a standard surface keeps its text', () => {
  const parts = own(); sameTextIn(parts); const count = (t: string, x: string) => t.split(x).length - 1;
  for (const d of [...SORTS, ['USE_INSTANCING', 'USE_INSTANCING_COLOR', 'USE_COLOR']]) {
    const v = text('standard', 'vertexShader', parts, d);
    assert.equal(count(v, 'varying vec4 vColor;'), 1, d.join()); assert.equal(count(v, 'vColor = vec4( 1.0 );'), 1, d.join()); assert.equal(count(v, 'varying vec3 vNormal;'), 1, d.join());
    assert.equal(v.includes('vNormal = vec3( 0.0 );'), d.includes('FLAT_SHADED'), d.join());
    if (d.includes('USE_COLOR')) assert.ok(v.indexOf('vColor = vec4( 1.0 );') < v.indexOf('vColor.rgb *= color;'));
  }
  for (const kind of ['lambert', 'phong', 'basic', 'points', 'depth'] as const) for (const stage of ['vertexShader', 'fragmentShader'] as const) for (const d of SORTS) assert.equal(text(kind, stage, parts, d), text(kind, stage, own(), d), `${kind} ${d.join()}`);
});

void test('parts that somebody has changed there are left as they are, all of them', () => {
  const parts = { ...own(), normal_fragment_begin: 'vec3 normal = vec3( 0.0, 1.0, 0.0 );' }, before = { ...parts };
  assert.equal(sameTextIn(parts), false); assert.deepEqual(parts, before);
});

void test('glass that hides nothing behind it is drawn in one pass; what writes depth, and what asks for itself, is as it was', () => {
  glassInOnePass(THREE.Material.prototype);
  try {
    const pane = new THREE.MeshStandardMaterial({ transparent: true, side: THREE.DoubleSide, depthWrite: false }); assert.equal(pane.forceSinglePass, true); assert.equal(pane.clone().forceSinglePass, true);
    pane.depthWrite = true; assert.equal(pane.forceSinglePass, false, 'its back must be there before its front hides it');
    assert.equal(new THREE.MeshStandardMaterial().forceSinglePass, false); assert.equal(new THREE.MeshBasicMaterial({ transparent: true, forceSinglePass: true }).forceSinglePass, true); assert.equal(new THREE.ShaderMaterial().forceSinglePass, true);
  } finally { delete (THREE.Material.prototype as { forceSinglePass?: boolean }).forceSinglePass; }
  assert.equal(new THREE.MeshStandardMaterial({ transparent: true, depthWrite: false }).forceSinglePass, false, 'elsewhere three\'s own way');
});
