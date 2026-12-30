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
import { applyLook } from './vocab-look.ts';
import type { MeshCtx } from './registry.ts';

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

test('a part named is exactly its colour on a house painted as a whole or by storeys too; the rest takes those as before', () => {
  const whole = '#3355cc', storey = '#88aa44', roof = '#cc2211', at = (c: string) => new THREE.Color(c).toArray();
  let kept = 0;
  for (const def of defs) {
    const plain = made(def), now = made(def, `${whole} level-0=${storey} roof=${roof}`), alone = made(def, `roof=${roof}`);
    assert.deepEqual(now.job.over, { '*': whole, 'level-0': storey });
    for (const [i, r] of now.out.raw.entries()) {
      const own = alone.out.raw[i].c, was = plain.out.raw[i].c, low = r.k.startsWith('level-0|');
      for (let k = 0; k < r.c.length; k += 3) {
        const named = [0, 1, 2].some((j) => own[k + j] !== was[k + j]);
        if (named) kept++;
        for (const j of [0, 1, 2]) assert.ok(near(r.c[k + j], named ? own[k + j] : was[k + j] * at(whole)[j] * (low ? at(storey)[j] : 1)), `${def.ref} ${r.k}`);
      }
    }
  }
  assert.ok(kept > 1000, `${kept} of them named`); // a flat roof is of no roof's colour
  // the colour it had already is one named too
  const cottage = defs.find((d) => /cottage/.test(d.ref))!, had = made(cottage, `${whole} outer-walls=#f1e7d2`), rgb = at('#f1e7d2');
  assert.ok(had.out.raw.some((r) => { for (let k = 0; k < r.c.length; k += 3) if ([0, 1, 2].every((j) => near(r.c[k + j], rgb[j]))) return true; return false; }));
  for (const tint of [whole, `level-0=${storey}`]) assert.equal('over' in made(cottage, tint).job, false, tint);
});

test('drawn, a house with those colours in its picture has neither laid over it again; its other pictures have', () => {
  const cottage = defs.find((d) => /cottage/.test(d.ref))!, tint = '#3355cc level-0=#88aa44 roof=#cc2211';
  const ctx = { def: cottage, params: {}, args: {}, baked: { box: [8, 5, 6] }, entity: { id: 'e1', state: { tint }, params: {} } } as unknown as MeshCtx;
  const drawn = (mixed: boolean) => {
    const root = new THREE.Group(), storey = new THREE.Group(), mesh = new THREE.Mesh(new THREE.BufferGeometry(), new THREE.MeshStandardMaterial());
    storey.name = 'level-0'; mesh.name = 'level-0 wall'; if (mixed) mesh.userData.partsMixed = true;
    storey.add(mesh); root.add(storey); applyLook(root, ctx);
    return (mesh.material as THREE.MeshStandardMaterial).color.getHexString();
  };
  assert.equal(drawn(true), 'ffffff');
  assert.equal(drawn(false), new THREE.Color('#3355cc').multiply(new THREE.Color('#88aa44')).getHexString());
});
