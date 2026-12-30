// #12090: a creator colours a house by its parts. A part named takes exactly that colour, all else keeps its own, nothing
// moves, and a house whose creator named none is made, and kept under the same key, as ever.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GENERATORS } from '@souls/generators';
import { CORE_KIT, WorldModel } from '@souls/world-compiler';
import type { BuildingLayout } from '../../../../packages/generators/src/building.ts';
import { buildingBuffers, buildingJob } from './building.mesh.ts';
import { HOUSE_PARTS } from './building-buffers.ts';

const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'bw' });
for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
const defs = [...new Set(w.allDefs())].filter((d) => d.make.kind === 'gen' && d.make.gen === 'building/1');
const gen = GENERATORS['building/1'] as unknown as { layout(p: Record<string, unknown>, a: Record<string, unknown>): BuildingLayout };
function made(def: typeof defs[number], tint?: string) {
  const params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
  const args = (def.make.kind === 'gen' ? def.make.args ?? {} : {}) as Record<string, unknown>;
  const job = buildingJob({ def, params: params as never, args, entity: { state: tint ? { tint } : {} } as never }, gen.layout(params, args), '#f1e7d2');
  return { job, out: buildingBuffers(job) };
}
/** The most a colour may be off by: what a 32-bit float keeps of it. */
const near = (a: number, b: number) => Math.abs(a - b) < 1e-6;

test('a named part of a house takes exactly that colour, nothing else changes, nothing moves', () => {
  const odd = '#13a7f3', rgb = new THREE.Color(odd).toArray(), seen = new Map<string, number>();
  for (const def of defs) {
    const was = made(def);
    assert.equal('colours' in was.job, false, 'none named: the job is as ever');
    for (const part of HOUSE_PARTS) {
      const now = made(def, `${part}=${odd}`);
      assert.deepEqual(now.out.raw.map((r) => r.k), was.out.raw.map((r) => r.k));
      for (const [i, r] of now.out.raw.entries()) {
        assert.deepEqual([r.p, r.n], [was.out.raw[i].p, was.out.raw[i].n], `${def.ref} ${part}: nothing moves`);
        const old = was.out.raw[i].c;
        for (let k = 0; k < r.c.length; k += 3) {
          if (r.c[k] === old[k] && r.c[k + 1] === old[k + 1] && r.c[k + 2] === old[k + 2]) continue;
          seen.set(part, (seen.get(part) ?? 0) + 1);
          // a roof's ridge and a leaf's shade are mixed from its colour
          if (part !== 'roof') assert.ok([0, 1, 2].every((j) => near(r.c[k + j], rgb[j])), `${def.ref} ${part}: ${[...r.c.slice(k, k + 3)]}`);
        }
      }
    }
  }
  for (const part of HOUSE_PARTS) assert.ok((seen.get(part) ?? 0) > 0, `${part} is somewhere to be seen`);
});

test('a red cottage: its outer walls alone; an unknown name and the whole colour leave the builder as it was', () => {
  const cottage = defs.find((d) => /cottage/.test(d.ref))!, was = made(cottage);
  assert.deepEqual(made(cottage, 'outer-walls=#b22222 trim=#ffffff').job.colours, { 'outer-walls': '#b22222', trim: '#ffffff' });
  for (const tint of ['#b22222', 'level-0=#b22222', 'chimney-pot=#b22222']) assert.deepEqual(made(cottage, tint).job, was.job, tint);
});
