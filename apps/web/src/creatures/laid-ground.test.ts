import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { COURT, LAID, laidGround, ROAD, STONES } from './laid-ground.ts';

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

const world = (def: { make: { kind: string; gen?: string }; params?: Record<string, { default?: unknown }> }, thing: { shape: unknown; params?: Record<string, unknown> }) => laidGround(() => 0, { entities: new Map([[0, { def: 'it', ...thing }]]), resolvedDef: () => def });

test('close to an edge the point itself is asked, not its cell', () => {
  const at = world({ make: { kind: 'gen', gen: 'plaza/1' } }, { shape: { area: [[0.1, 0.1], [4, 0.1], [4.1, 4], [0, 4.2]] } });
  for (let x = -0.5; x < 5; x += 0.037) assert.equal(at(x, 2, 0), x > 0.1 - 0.1 * 1.9 / 4.1 && x < 4 + 0.1 * 1.9 / 3.9 ? 0.075 : 0, `at ${x}`);
});

test('paths, roads and courts lie as high as they are drawn', () => {
  const path = { path: [[0, 0], [10, 0]] };
  const stones = world({ make: { kind: 'gen', gen: 'path/1' }, params: { material: { default: 'stone' } } }, { shape: path }); assert.equal(stones(5, 0.7, 0), STONES); assert.equal(stones(5, 0.9, 0), 0); assert.equal(stones(-0.1, 0, 0), 0);
  const road = world({ make: { kind: 'gen', gen: 'road/1' } }, { shape: path, params: { material: 'asphalt', width: 4 } }); assert.equal(road(5, 1.9, 0), ROAD); assert.equal(road(5, 2.1, 0), 0);
  const court = world({ make: { kind: 'gen', gen: 'pitch/1' }, params: { sport: { default: 'tennis' } } }, { shape: { area: [[-18, -9], [18, -9], [18, 9], [-18, 9]] } }); assert.equal(court(11.8, 5.4, 0), COURT); assert.equal(court(11.8, 5.6, 0), 0.035); assert.equal(court(12, 0, 0), 0.035);
  const text = (f: string) => readFileSync(new URL(`../gen-mesh/${f}.mesh.ts`, import.meta.url), 'utf8');
  assert.match(text('areas'), new RegExp(`const zone = .*2, g, ${COURT},`)); assert.match(text('roads'), new RegExp(`over\\[i\\] \\? UNDER : ${ROAD}\\)`)); assert.match(text('roads'), new RegExp(`G\\(a\\[0\\], a\\[1\\], ${STONES}\\)`));
});
