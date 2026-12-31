// The generic horizon ring (WorldEntityLayer.buildHorizon) takes the world's ground: grass keeps its own green, a desert
// world gets a desert horizon.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { areaColourFor, GROUND_PALETTES, groundBaseFor, groundRealismFor, horizonBaseFor, terrainColorDeferred, terrainColorFor, growthColorFor, laidSnow } from './ground-palette.ts';
import { coverPalette } from './ground-cover-recipe.ts';
import { areaAt, areasOf, coloursOf, madeOf, openOf, ownShare, RUN_M, withAreas, withColours } from './own-ground.ts';

test('the horizon ring is near the world\'s ground colour; grass, none or an unknown palette keep the ring\'s green', () => {
  for (const p of [undefined, 'grass', 'lava']) assert.equal(horizonBaseFor(p), '#6f8f6a', String(p));
  for (const p of ['desert', 'playa', 'snow']) assert.equal(horizonBaseFor(p), groundBaseFor(p), p);
  assert.equal(horizonBaseFor('desert'), '#d8b27a');
});

test('#8148: every palette of the one list the engine checks has its own ground colour', () => {
  assert.deepEqual([...GROUND_PALETTES], ['grass', 'desert', 'dust', 'sand', 'snow', 'rock', 'garden', 'playa', 'meadow', 'clay']);
  const bases = GROUND_PALETTES.map(groundBaseFor);
  assert.equal(new Set(bases).size, GROUND_PALETTES.length, bases.join(' '));
});

test('#11569: a ground with colours of its own is drawn in them, on what it is made of', () => {
  const rows = [['ground:base', 0x9c3b22], ['ground:rock', 0x301008]], drawn = (p: string, h = 0, slope = 0) => { const c = new THREE.Color(); terrainColorFor(p)(c, h, slope, 0, 2, 2); return c; };
  const red = new THREE.Color('#9c3b22');
  for (const palette of ['', ...GROUND_PALETTES]) {
    const own = withColours(palette, rows), c = drawn(own, palette === 'snow' ? 30 : 0);
    assert.equal(madeOf(own), palette);
    assert.equal(groundBaseFor(own), '#9c3b22', own);
    for (const k of ['r', 'g', 'b'] as const) assert.ok(Math.abs(c[k] - red[k]) < 0.08, `${own}: ${c.getHexString()}`);   // but for its patches of light and dark
    assert.equal(terrainColorDeferred(own), null, 'not mottled in other tones afterwards');
    assert.equal(groundRealismFor(own), false, 'nor under the green turf\'s shader');
    assert.equal(coverPalette(own), coverPalette(palette || 'grass'), 'what grows there still does');
  }
  assert.deepEqual(coloursOf(withColours('sand', rows)), [undefined, '#9c3b22', undefined, '#301008']);
  for (const none of [undefined, [], [['ground:sea', 1]], [['ground:base', -1]]]) assert.equal(withColours('desert', none), 'desert');
  assert.equal(coloursOf('desert'), null);
});

test('#11569: a place with colours of its own is drawn in them inside its outline, and nowhere else', () => {
  const square = (r: number) => [[-r, -r], [r, -r], [r, r], [-r, r]].map(([x, z]) => [x * 1000, z * 1000]);
  const at = (p: string, x: number, z: number) => { const c = new THREE.Color(); terrainColorFor(p)(c, 0, 0, 0, x, z); return c.getHexString(); };
  for (const open of ['desert', withColours('desert', [['ground:base', 0x808080]])]) {
    const name = withAreas(open, [{ outline: square(20), rows: [['ground:base', 0x9c3b22]] }, { outline: square(5), rows: [['ground:base', 0x2255cc]] }]);
    assert.equal(madeOf(name), 'desert'); assert.equal(openOf(name), open);
    assert.deepEqual(coloursOf(name), coloursOf(open));
    assert.equal(at(name, 50, 0), at(open, 50, 0), 'beyond them the open ground is as it was');
    const inner = new THREE.Color(`#${at(name, 0, 0)}`), outer = new THREE.Color(`#${at(name, 12, 0)}`);
    assert.ok(inner.b > inner.r && outer.r > outer.b, 'where two lie over each other the smaller one speaks');
    assert.equal(areaColourFor(name)!(12, 0), '#9c3b22'); assert.equal(areaColourFor(name)!(50, 0), null);
    assert.equal(areasOf(name).length, 2); assert.equal(areaAt(areasOf(name), 19, 21), null);
  }
  for (const none of [[], [{ outline: square(5), rows: [] }], [{ outline: [[0, 0], [1, 1]], rows: [['ground:base', 1]] }]]) assert.equal(withAreas('desert', none), 'desert');
  assert.equal(areaColourFor('desert'), null);
});

test('#11569: one colour of its own makes a ground with soft patches; a very pale one stays under white, its dark patches cool', () => {
  const walk = (palette: string) => { const paint = terrainColorFor(palette), seen: THREE.Color[] = []; for (let x = 0; x < 120; x += 2) for (let z = 0; z < 120; z += 2) { const c = new THREE.Color(); paint(c, 0, 0, 0, x, z); seen.push(c); } return seen.sort((a, b) => a.g - b.g); };
  const mean = (cs: THREE.Color[], k: 'r' | 'g' | 'b') => cs.reduce((n, c) => n + c[k], 0) / cs.length;
  const red = new THREE.Color('#a8452a'), sand = walk(withColours('sand', [['ground:base', 0xa8452a]])), tenth = sand.length / 10;
  for (const k of ['r', 'g', 'b'] as const) assert.ok(Math.abs(mean(sand, k) - red[k]) < 0.015, `${k} on the whole as given`);
  const brightness = (cs: THREE.Color[]) => 0.2126 * mean(cs, 'r') + 0.7152 * mean(cs, 'g') + 0.0722 * mean(cs, 'b'), spread = brightness(sand.slice(-tenth)) / brightness(sand.slice(0, tenth));
  assert.ok(spread > 1.9 && spread < 2.3, `light and dark patches: ${spread}`);
  const snow = walk(withColours('snow', [['ground:base', 0xeef2f5]])), dark = snow.slice(0, tenth), light = snow.slice(-tenth);
  assert.ok(snow.every((c) => Math.max(c.r, c.g, c.b) < 0.7), 'under white'); assert.ok(mean(snow, 'g') > 0.45, 'yet snow');
  const laid = laidSnow('#f2f4f6'), some = [0, 9, 23, 40, 71].map((x) => laid(x, 2 * x, 1)); assert.ok(some.every((c) => Math.max(...c) < 0.7 && c[2] > c[0]), 'and snow laid on a place, without a colour given, too');
  assert.ok(mean(dark, 'b') / mean(dark, 'r') > 1.08 * (mean(light, 'b') / mean(light, 'r')), 'the dark patches are cooler');
});

test('#11569: a dark earth is browner where it is light, and what grows in a coloured ground takes on a third of it', () => {
  const at = (paint: ReturnType<typeof terrainColorFor>, x: number, z: number) => { const c = new THREE.Color(); paint(c, 0, 0, 0, x, z); return c; };
  const earth = withColours('meadow', [['ground:base', 0x2a1f18]]), seen: THREE.Color[] = []; for (let x = 0; x < 120; x += 2) for (let z = 0; z < 120; z += 2) seen.push(at(terrainColorFor(earth), x, z));
  seen.sort((a, b) => a.g - b.g); const brown = (cs: THREE.Color[]) => cs.reduce((n, c) => n + c.r / c.b, 0) / cs.length;
  assert.ok(brown(seen.slice(-360)) > 1.1 * brown(seen.slice(0, 360)), 'browner');
  const plain = at(terrainColorFor('meadow'), 7, 9), own = at(terrainColorFor(earth), 7, 9), grown = at(growthColorFor(earth), 7, 9);
  for (const k of ['r', 'g', 'b'] as const) assert.ok(Math.abs(grown[k] - (plain[k] + (own[k] - plain[k]) / 3)) < 1e-6, k);
  assert.ok(at(growthColorFor('meadow'), 7, 9).equals(plain), 'and without colours of its own it is as it was');
});

test('#11569: a place wears its colours up to its outline, and they run out into the ground around it', () => {
  const name = withAreas('grass', [{ outline: [[0, 0], [20, 0], [20, 20], [0, 20]].map((p) => p.map((v) => v * 1000)), rows: [['ground:base', 0xc01010]] }]);
  const at = (p: string, x: number, z: number) => { const c = new THREE.Color(); terrainColorFor(p)(c, 0, 0, 0, x, z); return c; };
  const redness = (x: number, z: number) => { const c = at(name, x, z); return c.r / (c.r + c.g); };
  for (const [x, z] of [[0, 0], [20, 20], [20, 7], [7, 0], [21, 10], [22, 10]]) assert.ok(redness(x, z) > 0.88, `on the outline at ${x}, ${z}`);
  const out = [22, 22.5, 23, 23.5, 20 + RUN_M].map((x) => redness(x, 10));
  for (let i = 1; i < out.length; i++) assert.ok(out[i] < out[i - 1], out.join(' '));
  assert.ok(at(name, 20 + RUN_M, 10).equals(at('grass', 20 + RUN_M, 10)), 'and beyond that the ground is as it was');
});

test('#11569: a place with its own colours leaves the green of the turf\'s shader out, whole on it, and the land beside it keeps its own', async () => {
  const { applyWorldRealism } = await import('../ground/WorldEdenRealism.ts'), { OWN_GROUND, bareOwnGround } = await import('./own-ground-shader.ts');
  const text = (own: boolean) => {
    const mesh = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.MeshStandardMaterial({ vertexColors: true })), m = mesh.material;
    applyWorldRealism(mesh, { classify: () => 'ground' }); if (own) { bareOwnGround(m); bareOwnGround(m); }
    const shader = { uniforms: {}, vertexShader: THREE.ShaderLib.standard.vertexShader, fragmentShader: THREE.ShaderLib.standard.fragmentShader };
    m.onBeforeCompile(shader as never, null as never); return { ...shader, key: m.customProgramCacheKey() };
  };
  const plain = text(false), own = text(true);
  assert.ok(!plain.vertexShader.includes(OWN_GROUND)); assert.notEqual(own.key, plain.key);
  assert.equal(own.vertexShader.split(`vOwnGround=${OWN_GROUND};`).length, 2, 'once'); assert.equal(own.fragmentShader.split('tint,amt*(1.-vOwnGround)').length, 2, 'once');
  const name = withAreas('meadow', [{ outline: [[0, 0], [20, 0], [20, 20], [0, 20]].map((p) => p.map((v) => v * 1000)), rows: [['ground:base', 0xf2f4f6]] }]);
  const share = ownShare(name)!, at = (p: string, x: number) => { const c = new THREE.Color(); terrainColorFor(p, true)(c, 0, 0, 0, x, 10); return c; };
  assert.deepEqual([10, 20, 22, 20 + RUN_M].map((x) => share(x, 10)), [1, 1, 1, 0]); assert.equal(ownShare('meadow'), null);
  for (const x of [4, 10, 16, 22]) { const c = at(name, x); assert.ok(c.b >= c.g && c.g > 0.35, `snow, not green, at ${x}: ${c.getHexString()}`); }
  assert.ok(at(name, 20 + RUN_M).equals(at('meadow', 20 + RUN_M)));
});
