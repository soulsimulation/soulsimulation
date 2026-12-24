import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { LAID, laidGround } from './laid-ground.ts';

test('the ground is as high as what is laid on it', () => {
  const square = (r: number) => ({ area: [[-r, -r], [r, -r], [r, r], [-r, r]] });
  const things = [{ def: 'lawn', shape: square(5) }, { def: 'bed', shape: square(1) }, { def: 'house', shape: square(9) }, { def: 'lamp' }];
  const makes: Record<string, { kind: string; gen?: string }> = { lawn: { kind: 'gen', gen: 'lawn/1' }, bed: { kind: 'gen', gen: 'garden-bed/1' }, house: { kind: 'gen', gen: 'building/1' }, lamp: { kind: 'mesh' } };
  const at = laidGround((x, z) => (x > 50 ? null : 1 + z), { entities: new Map(things.map((t, i) => [i, t])), resolvedDef: (d) => ({ make: makes[d] }) });
  assert.equal(at(0.1, 0.1, 9), 1.1 + 0.05); assert.equal(at(3, 2, 9), 3.02); assert.equal(at(7, 0, 9), 1); assert.equal(at(60, 0, 9), 9);
});

test('these are the heights the page drapes them at', () => {
  const made = readFileSync(new URL('../gen-mesh/areas.mesh.ts', import.meta.url), 'utf8');
  for (const [gen, over] of Object.entries(LAID)) {
    const text = made.slice(made.indexOf(`gen: '${gen}'`)).split('registerMesh(')[0], drapes = [...text.matchAll(/drapeAreaSteps\(soup, poly, [\d.]+, \S+, ([\d.]+),|lift = ([\d.]+)\): V3/g)].map((m) => +(m[1] ?? m[2]));
    assert.equal(Math.max(...drapes), over, gen);
  }
});
