// A still sea's shape knows its distance to the shore (#10681, water.ts `shoreWater`): it covers the same water, and only a real shore counts.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import * as THREE from 'three';
import { seaCalm, seaEnds, shoreWater, waterMaterial } from './water.ts';
import { beyond } from './beyond.ts';

const facts = (area: [number, number][], world: [number, number, number, number]) => {
  const g = shoreWater(area, world), p = g.attributes.position, u = g.attributes.waterUv, idx = g.index!; let m2 = 0, least = Infinity;
  for (let i = 0; i < idx.count; i += 3) { const [a, b, c] = [0, 1, 2].map((k) => idx.getX(i + k)), s = ((p.getZ(b) - p.getZ(a)) * (p.getX(c) - p.getX(a)) - (p.getX(b) - p.getX(a)) * (p.getZ(c) - p.getZ(a))) / 2; m2 += s; least = Math.min(least, s); }
  return { m2, least, at: Array.from({ length: p.count }, (_, i) => [p.getX(i), p.getZ(i), u.getX(i)]) };
};
test('a sea that goes on past the world has its shore on one side only, and every triangle looks up', () => {
  const line = Array.from({ length: 41 }, (_, i): [number, number] => [-600 + i * 30, 5 * Math.sin(i * 0.8)]), sea: [number, number][] = [...line, [600, 700], [-600, 700]];
  let want = 0; sea.forEach((a, i) => { const b = sea[(i + 1) % sea.length]; want += (a[0] * b[1] - b[0] * a[1]) / 2; });
  for (const way of [sea, [...sea].reverse()]) {
    const f = facts(way, [-500, -500, 500, 500]);
    assert.ok(Math.abs(f.m2 - Math.abs(want)) < Math.abs(want) * 0.002, `${f.m2} m2 of ${want}`); assert.ok(f.least > -0.01, `${f.least}`);
    for (const [x, z, away] of f.at) if (Math.abs(x) < 440) { if (z < 6 && away < 1) assert.ok(z > -6); if (z > 650) assert.ok(away > 60, `${x} ${z} ${away}`); }
  }
});
test('a pond has shore all round', () => {
  const pond = Array.from({ length: 48 }, (_, i): [number, number] => [150 * Math.cos((i / 48) * 2 * Math.PI), 150 * Math.sin((i / 48) * 2 * Math.PI)]);
  for (const [x, z, away] of facts(pond, [-500, -500, 500, 500]).at) assert.ok(Math.abs(150 - Math.hypot(x, z) - away) < 1.5, `${x} ${z} ${away}`);
});
test('only a sea that asks for it is calm, and it has a program of its own', () => {
  assert.equal(seaCalm({}), null); assert.equal(seaCalm({ calm: 0 }), null); assert.deepEqual(seaCalm({ calm: 2 }), { calm: 1, shallow: '#6f7a68' });
  assert.equal(waterMaterial({ color: '#123456' }).customProgramCacheKey(), 'l3-water-still'); const calm = [null, { x: 0, z: 0, r: 2400 }].map((letGo) => { const m = waterMaterial({ color: '#123456', still: seaCalm({ calm: 1 }), letGo }), t = { uniforms: {} as Record<string, { value: unknown }>, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; m.onBeforeCompile(t as never, null as never); return { key: m.customProgramCacheKey(), text: t.vertexShader + t.fragmentShader, bed: (t.uniforms.uBed.value as THREE.Vector3).z, cap: t.uniforms.uAirCap.value as number }; });
  assert.deepEqual(calm.map((c) => c.key), ['l3-water-still-calm/2', 'l3-water-still-calm/2']); assert.equal(calm[0].text, calm[1].text, 'one key, one text: the lake and the sea beyond it are one program');
  assert.deepEqual(calm.map((c) => c.bed), [0, 2400]); assert.ok(calm[0].cap >= 1e9, 'the lake takes the whole air'); assert.equal(calm[1].cap, 2100); assert.match(calm[0].text, /if \(uBed\.z > 0\.0\) \{ vec2 wo/);
});
test('the sea past the view\'s end is greyed by the air as the sea before it, or a line lies between the two (#10723)', () => {
  const cap = (m: THREE.Material) => { const t = { uniforms: {} as Record<string, { value: unknown }>, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; m.onBeforeCompile(t as never, null as never); return t.uniforms.uAirCap?.value; };
  const still = seaCalm({ calm: 1 }), before = waterMaterial({ color: '#123457', still, letGo: { x: 0, z: 0, r: 2400 } }), past = beyond(waterMaterial({ color: '#123457', still, opacity: 0.97 }), 0, true);
  assert.equal(cap(past), cap(before)); assert.equal(cap(before), 2100); assert.equal(cap(beyond(waterMaterial({ color: '#123457' }), 0, true)), undefined, 'any other sea has no such number');
});
test('small points and bays in the shore do not fold the strips far in over each other, and the water beyond is all deep', () => {
  const coast = Array.from({ length: 121 }, (_, i): [number, number] => { const x = -1300 + i * 22; return [x, 3.4 * Math.sin(x / 47) + 1.7 * Math.sin(x / 19 + 2) + 0.7 * Math.sin(x / 8.3 + 1)]; }), f = facts([...coast, [1340, 900], [-1300, 900]], [-1200, -500, 1200, 800]);
  assert.ok(f.least > -0.5, `${f.least}`); for (const [x, z, away] of f.at) if (Math.abs(x) < 1000 && z > 140) assert.ok(away >= 110, `${x} ${z} ${away}`);
});
test('the sea beyond the world takes the same air as the lake inside it, the look\'s and the page\'s own: no straight edge where they meet (#10681)', async () => {
  await import('../rendering/look/groups/air.ts'); const { lookPatches } = await import('../rendering/look/registry.ts'), THREE = await import('three');
  const air = lookPatches().find((p) => p.id === 'air-distance')!, was = THREE.ShaderChunk.fog_pars_fragment; THREE.ShaderChunk.fog_pars_fragment += '\nvarying vec3 vEdenAtmosW;';
  try {
    for (const still of [null, seaCalm({ calm: 1 })]) for (const letGo of [null, { x: 0, z: 0, r: 2400 }]) {
      const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader } as Parameters<THREE.Material['onBeforeCompile']>[0], m = waterMaterial({ still, letGo });
      m.onBeforeCompile(shader, null as never); assert.equal(shader.fragmentShader.split('#include <fog_fragment>').length, 2, 'three\'s own line, once');
      assert.ok(air.patch!(shader, { material: m } as never) !== false, 'the look finds its place'); assert.ok(shader.fragmentShader.includes('airSkyBehind( airTo / airAway )'));
      assert.equal(/#define vFogDepth min\( vFogDepth, (2100\.0|uAirCap) \)\n[\s\S]*#include <fog_fragment>\n#undef vFogDepth/.exec(shader.fragmentShader)?.[1], still ? 'uAirCap' : letGo ? '2100.0' : undefined);
    }
  } finally { THREE.ShaderChunk.fog_pars_fragment = was; }
});
test('the shallow runs out where the shore leaves this water for another surface, and never where the shore is whole', () => {
  const line = Array.from({ length: 41 }, (_, i): [number, number] => [-600 + i * 30, Math.sin(i)]), ends = (g: ReturnType<typeof shoreWater>) => { const p = g.attributes.position, u = g.attributes.waterUv; return Array.from({ length: p.count }, (_, i) => ({ x: p.getX(i), z: p.getZ(i), end: u.getY(i) })); };
  for (const v of ends(shoreWater([...line, [600, 700], [-600, 700]], [-500, -500, 500, 500]))) if (v.z < 4) { if (Math.abs(v.x) < 380) assert.equal(v.end, 0, `${v.x}`); if (Math.abs(v.x) === 600) assert.ok(v.end > 0.99, `${v.x} ${v.end}`); }
  for (const v of ends(shoreWater([[0, 0], [40, 0], [40, 40], [0, 40]], [-500, -500, 500, 500]))) assert.equal(v.end, 0);
});
test('a surface that fills both of its water coordinates with one large number, for `far from any shore`, keeps its colour', () => {
  const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader };
  waterMaterial({ color: '#17527a', opacity: 0.9, still: { calm: 1, shallow: '#6f7f6c' } }).onBeforeCompile(shader as never, undefined as never);
  assert.ok(shader.fragmentShader.includes('* (1.0 - clamp(vWaterUv.y, 0.0, 1.0));')); assert.ok(!shader.fragmentShader.includes('1.0 - vWaterUv.y'));
});
test('the water\'s edge has its bits of foam inside the sea\'s own drawing, and other water has nothing of it', () => {
  const text = (still: { calm: number; shallow: string } | null) => { const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; waterMaterial({ color: '#17527b', still }).onBeforeCompile(shader as never, undefined as never); return shader.fragmentShader; };
  const calm = text({ calm: 1, shallow: '#6f7f6c' }); assert.ok(calm.includes('max(vWaterUv.x - 3.3, 0.0)'), 'it begins where the bed goes under, or the ground hides it'); assert.ok(calm.includes('calmFoam = clamp(')); assert.ok(!/calmFoam|calmLine|calmWet/.test(text(null)));
  const edge = calm.slice(calm.indexOf('if (reach < 7.0) {'), calm.indexOf('float out0 =')); assert.equal(edge.match(/calmNoise\(|calmBit\(0/g)!.length, 6 + 1, 'six sums of noise at the edge (and the macro\'s own), as many as before'); assert.ok(!/texture/.test(edge));
  for (const [a, b] of ['{}', '()']) assert.equal(calm.split(a).length, calm.split(b).length, `${a}${b}`);
});
test('a phone keeps the sea it had, letter by letter: a sea that asks for calm has the plain programs there, only its colour is its own', () => {
  const page = globalThis as unknown as { window?: unknown; location?: unknown }, was = [page.window, page.location], sha = (s: string) => createHash('sha256').update(s).digest('hex').slice(0, 16);
  const text = (letGo: { x: number; z: number; r: number } | null) => { const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }, m = waterMaterial({ color: '#16507a', opacity: 0.9, still: seaCalm({ calm: 1, shallow: '#6f7f6c' }), letGo }); m.onBeforeCompile(shader as never, undefined as never); return [m.customProgramCacheKey(), sha(shader.vertexShader), sha(shader.fragmentShader), `#${m.color.getHexString()}`]; };
  try {
    page.window = globalThis; page.location = { search: '?quality=phone' }; assert.equal(seaCalm({ calm: 1 }), null);
    // the texts of 27 Dec 2026, from before a sea could be calm
    assert.deepEqual(text(null), ['l3-water-still', '0bc915c595246f7a', '09ef330081dce301', '#16507a']); assert.deepEqual(text({ x: 0, z: 0, r: 2400 }), ['l3-water-still-let-go', '0bc915c595246f7a', '7c3e6c2d0a3cfa52', '#16507a']);
  } finally { [page.window, page.location] = was; if (was[0] === undefined) delete page.window; if (was[1] === undefined) delete page.location; }
});
test('a calm sea has no twinkling points of light, which read as crumbs on it; other water keeps them', async () => {
  const { patchWaterSurface } = await import('../WorldWaterDetail.ts'), text = (still: { calm: number; shallow: string } | null) => { const m = waterMaterial({ color: '#17527c', still }), shader = { uniforms: {}, vertexShader: THREE.ShaderLib.physical.vertexShader, fragmentShader: THREE.ShaderLib.physical.fragmentShader }; assert.equal(patchWaterSurface(m), 'standard'); m.onBeforeCompile(shader as never, undefined as never); return shader.fragmentShader; };
  const calm = text({ calm: 1, shallow: '#6f7f6c' }), off = calm.indexOf('#define waterGlitter(w, n, eye, t) 0.0\n'); assert.ok(off > calm.indexOf('float waterGlitter(vec3 w'), 'after the function itself'); assert.ok(off < calm.indexOf('waterGlitter(vWaterSurfW'), 'before it is asked');
  const other = text(null); assert.ok(other.includes('waterGlitter(vWaterSurfW')); assert.ok(!other.includes('#define waterGlitter'));
});
test('over sand the sea turns blue within some metres and by way of no green: red goes first, then green, blue last (#10681)', () => {
  const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader }; waterMaterial({ color: '#17527d', still: { calm: 1, shallow: '#6f7f6c' } }).onBeforeCompile(shader as never, undefined as never);
  const m = /seen = exp\(-off \/ \(vec3\(([\d.]+), ([\d.]+), ([\d.]+)\)/.exec(shader.fragmentShader)!, [r, g, b] = m.slice(1).map(Number), of = (hex: string) => new THREE.Color(hex), sand = of('#6f7f6c'), deep = of('#17527a');
  assert.ok(r < g && g < b); const at = (off: number) => ({ g: deep.g + (sand.g - deep.g) * Math.exp(-off / g), b: deep.b + (sand.b - deep.b) * Math.exp(-off / b) });
  for (const off of [3, 5, 10, 40]) assert.ok(at(off).b > at(off).g, `${off} m out: green ${at(off).g}, blue ${at(off).b}`);
});
test('a calm sea mirrors the sun and lamps, not the fill light that stands in no sky; other water is lit as ever', () => {
  const text = (still: { calm: number; shallow: string } | null) => { const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.physical.vertexShader, fragmentShader: THREE.ShaderLib.physical.fragmentShader }; waterMaterial({ color: '#17527e', still }).onBeforeCompile(shader as never, undefined as never); return shader.fragmentShader; }, calm = text({ calm: 1, shallow: '#6f7f6c' });
  assert.ok(calm.indexOf('#define RE_Direct calmDirect') > calm.indexOf('#include <lights_physical_pars_fragment>') && calm.indexOf('#define RE_Direct calmDirect') < calm.indexOf('#include <lights_fragment_begin>')); assert.ok(!text(null).includes('calmDirect'));
  // a high sun seen from above is held down to a tenth; one lower than 26 degrees, or a flat look, keeps its whole path
  const [, most, s0, s1, v0, v1] = /1\.0 - ([\d.]+) \* uCalm \* smoothstep\(([\d.]+), ([\d.]+), dot\(l\.direction, up\)\) \* smoothstep\(([\d.]+), ([\d.]+), dot\(v, up\)\)/.exec(calm)!.map(Number), step = (lo: number, hi: number, x: number) => { const t = Math.min(1, Math.max(0, (x - lo) / (hi - lo))); return t * t * (3 - 2 * t); }, sin = (deg: number) => Math.sin((deg * Math.PI) / 180), left = (sun: number, look: number) => 1 - most * step(s0, s1, sin(sun)) * step(v0, v1, sin(look));
  assert.equal(left(20, 60), 1); assert.equal(left(57, 15), 1); assert.ok(left(57, 41) < 0.11);
  assert.match(THREE.ShaderChunk.lights_physical_pars_fragment, /#define RE_Direct\s+RE_Direct_Physical/, 'three\'s own name for it');
  // the fill is the last of the directional lights: three puts those that cast shadows first, and the page adds it after the sun
  const page = readFileSync(new URL('../daylight.ts', import.meta.url), 'utf8'), sun = page.indexOf('scene.add(this.hemi, this.sun'), fill = page.indexOf('scene.add(this.fill'); assert.ok(sun > 0 && fill > sun); assert.ok(!/this\.fill\.castShadow/.test(page));
});
test('the shore goes on past the world as far as the outline does: nothing but the outline\'s own cut is no shore, and out there no bed covers the first metres (#10681)', () => {
  const line = Array.from({ length: 41 }, (_, i): [number, number] => [-600 + i * 30, Math.sin(i)]), { at } = facts([...line, [600, 700], [-600, 700]], [-500, -500, 500, 500]), along = at.filter(([x, z]) => line.some((p) => Math.hypot(p[0] - x, p[1] - z) < 1e-3) && Math.abs(x) < 590);
  for (const [x, , away] of along) assert.ok(Math.abs(away - (Math.abs(x) > 500 ? 3.3 : 0)) < 1e-3, `${x} ${away}`); assert.ok(along.some(([x]) => x > 500) && along.some(([x]) => x < -500));
});
test('a sea that ends in the ground\'s outermost tile goes on past it, and one that ends farther in does not', () => {
  assert.deepEqual(seaEnds([-2120, 1670, 670, 2218], [-2176, -832, 704, 2176]), [-2120, -832, 670, 2218], 'a world whose ground grew under its sea');
  assert.deepEqual(seaEnds([-300, 100, 300, 400], [-500, -500, 500, 500]), [-500, -500, 500, 500], 'a lake in the middle of the land');
  const depth = (east: number) => { const g = shoreWater([[-600, 0], [east, 0], [east, 700], [-600, 700]], [-500, -500, 500, 500]), p = g.attributes.position, u = g.attributes.waterUv; let least = Infinity; for (let i = 0; i < p.count; i++) if (p.getX(i) > east - 1 && p.getZ(i) > 300) least = Math.min(least, u.getX(i)); return least; };
  assert.equal(depth(470), 999, 'no shore, no foam where it only gives way to the open sea'); assert.ok(depth(300) < 5, 'a real bank stays one');
});
