import { test } from 'node:test';
import assert from 'node:assert/strict';

(globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
const { SkyDome } = await import('../../../atmosphere/sky.ts');
const { cloudMap } = await import('./cloud-maps.ts');
const { drawClouds } = await import('./clouds.ts');
const { lookPatches } = await import('../registry.ts');
const { resolveLook } = await import('../record.ts');
const { lookLayers } = await import('../presets.ts');
const { WORLD_LOOKS } = await import('../worlds.ts');
import type { LookShader } from '../registry.ts';

const material = () => new SkyDome().mesh.material;
const between = (text: string, from: string, to: string) => text.slice(text.indexOf(from), text.indexOf(to));

void test('the clouds are written over the page\'s own, for two lookups more', () => {
  const page = material().fragmentShader, shader = { fragmentShader: page, vertexShader: '', uniforms: {} } as unknown as LookShader;
  assert.ok(drawClouds(shader));
  const was = between(page, ' if(d.y>0.015){', ' float bowK=0.0;'), now = between(shader.fragmentShader, ' if(d.y>0.0&&uCloud.x>0.0){', ' float bowK=0.0;');
  // the page asks fbm() twice, which looks up twice, and once by itself
  assert.equal((was.match(/fbm\(/g) ?? []).length * 2 + (was.match(/texture2D\(/g) ?? []).length, 5);
  assert.equal((now.match(/texture2D\(/g) ?? []).length, 7);
  assert.ok(!shader.fragmentShader.includes('vec2 p=d.xz/(d.y+.06)'), 'the flat ones are gone');
  assert.ok(shader.fragmentShader.includes('uniform sampler2D uCloudMap;'));
  const mine = new SkyDome(); mine.wear({ moon: true, aurora: true }, false); assert.ok(drawClouds({ fragmentShader: mine.mesh.material.fragmentShader, vertexShader: '', uniforms: {} } as unknown as LookShader), 'and over a sky with a moon and lights of a creator\'s own');
  assert.equal(drawClouds({ fragmentShader: 'void main(){}', vertexShader: '', uniforms: {} } as unknown as LookShader), false, 'another text is left alone');
});

void test('computers under the page\'s own sky have them; phones and another sky do not', () => {
  const patch = lookPatches().find((p) => p.id === 'sky-clouds')!, sky = material();
  const has = (id: string, tier: 'full' | 'phone') => patch.applies(sky, null, resolveLook(tier, ...lookLayers(WORLD_LOOKS[id])), tier);
  for (const id of ['eden-2026-1', 'mars-2027-1', 'a-new-world']) { assert.ok(has(id, 'full'), id); assert.ok(!has(id, 'phone'), `${id}, phone`); }
  assert.ok(!has('verdelis-eden-1', 'full'), 'a sky of its own');
  assert.ok(!patch.applies(sky, null, resolveLook('full'), 'full'), 'neutral values leave the page as it is');
});

void test('the map is the same every time, tiles, and spreads each channel evenly', () => {
  const size = 64, a = cloudMap(size).image.data as Uint8Array, b = cloudMap(size).image.data as Uint8Array;
  assert.deepEqual(a, b);
  const at = (x: number, y: number, c: number) => a[(((y + size) % size) * size + ((x + size) % size)) * 4 + c];
  for (let c = 0; c < 2; c++) { let seam = 0, inside = 0, sum = 0;
    for (let y = 0; y < size; y++) { seam += Math.abs(at(-1, y, c) - at(0, y, c)); inside += Math.abs(at(31, y, c) - at(32, y, c)); for (let x = 0; x < size; x++) sum += at(x, y, c); }
    assert.ok(seam < inside * 2 + size * 4, `channel ${c}: no seam`); assert.ok(Math.abs(sum / size / size - 127.5) < 3, `channel ${c}: mean`); }
});

void test('where the drift starts again from 0, no lookup jumps', () => {
  const text = (() => { const s = { fragmentShader: material().fragmentShader, vertexShader: '', uniforms: {} } as unknown as LookShader; drawClouds(s); return s.fragmentShader; })();
  const number = (pattern: RegExp) => { const m = pattern.exec(text); assert.ok(m, String(pattern)); return m.slice(1).map(Number); };
  const ROUND = 1000 * 2.2, whole = (x: number) => assert.ok(Math.abs(x * ROUND - Math.round(x * ROUND)) < 1e-6, String(x)); // WorldAtmosphere: driftX % 1000, times 2.2
  const [c, s] = number(/turn=mat2\((\.\d+),(\.\d+),-/), [one] = number(/uCloudMap,r\*([\d.]+)/), [two] = number(/uCloudMap,turn\*r\*([\d.]+)/), [field] = number(/uNoise,p\*([\d.]+)\)\.r,wide/), [large] = number(/at=p\*([\d.]+)/);
  for (const x of [field, large, c * one, s * one, (c * c - s * s) * two, 2 * c * s * two]) whole(x);
});

void test('a sky that is said to be covered has no hole, by day or night', () => {
  const s = { fragmentShader: material().fragmentShader, vertexShader: '', uniforms: {} } as unknown as LookShader; drawClouds(s);
  const least = /veil=max\(veil,([.\d]+)\*smoothstep\([.\d]+,1\.0,cover\)\)/.exec(s.fragmentShader); assert.ok(least);
  assert.ok(Number(least[1]) >= 0.9, 'all = c + (1 - c) * veil is no less than the veil');
  assert.ok(s.fragmentShader.includes('mix(mix(.55,.94,day),1.0,closed)'), 'nothing is taken off it under a closed sky');
});
