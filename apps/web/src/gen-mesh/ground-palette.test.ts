// The generic horizon ring (WorldEntityLayer.buildHorizon) takes the world's ground: grass keeps its own green, a desert
// world gets a desert horizon.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { areaColourFor, GROUND_PALETTES, groundBaseFor, groundRealismFor, horizonBaseFor, terrainColorDeferred, terrainColorFor } from './ground-palette.ts';
import { coverPalette } from './ground-cover-recipe.ts';
import { areaAt, areasOf, coloursOf, madeOf, openOf, withAreas, withColours } from './own-ground.ts';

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
    for (const k of ['r', 'g', 'b'] as const) assert.ok(Math.abs(c[k] / red[k] - 1) < 0.1, `${own}: ${c.getHexString()}`);   // but for the little noise a ground has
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
