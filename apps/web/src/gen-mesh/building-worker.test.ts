// Lane W1: a building's geometry made in building.worker.ts (its job and result cross by structured clone) is the
// geometry the page would make itself, for every library building.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { GENERATORS } from '@souls/generators';
import { CORE_KIT, WorldModel } from '@souls/world-compiler';
import type { BuildingLayout } from '../../../../packages/generators/src/building.ts';
import * as THREE from 'three';
import { buildingBuffers, buildingJob } from './building.mesh.ts';
import { drawFinest } from './building-buffers.ts';
import { Builder } from './building-kit.ts';

test('worker round trip: identical soups (keys, order, float bytes), triangles and smoke anchors for all library buildings', () => {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'bw' });
  for (const d of CORE_KIT) w.defineDef(d, 'core', 0);
  const defs = [...new Set(w.allDefs())].filter((d) => d.make.kind === 'gen' && d.make.gen === 'building/1');
  assert.ok(defs.length >= 40, `library buildings: ${defs.length}`);
  const gen = GENERATORS['building/1'] as unknown as { layout(p: Record<string, unknown>, a: Record<string, unknown>): BuildingLayout };
  let soups = 0;
  for (const def of defs) {
    const params = Object.fromEntries(Object.entries({ ...GENERATORS['building/1'].params, ...def.params }).filter(([, f]) => f.default !== undefined).map(([k, f]) => [k, f.default]));
    const args = (def.make.kind === 'gen' ? def.make.args ?? {} : {}) as Record<string, unknown>;
    const job = buildingJob({ def, params: params as never, args }, gen.layout(params, args), '#f1e7d2');
    const here = buildingBuffers(job);
    // #8120: the level of detail is chosen by the count, so a part left out of it would change a house without a word
    const drawn = drawFinest(job), corners = (b: Builder) => [...b.buf].map(([k, s]) => [k, s.p.length]);
    assert.equal(drawn.like!.tris(), drawn.tris(), `${def.ref}: triangles counted, and drawn`); assert.deepEqual(corners(drawn.like!), corners(drawn), `${def.ref}: soup by soup`);
    const there = structuredClone(buildingBuffers(structuredClone(job)));
    assert.deepEqual(there.raw.map((r) => r.k), here.raw.map((r) => r.k), def.ref);
    for (let i = 0; i < here.raw.length; i++) {
      for (const a of ['p', 'n', 'c'] as const) assert.deepEqual(Buffer.from(there.raw[i][a].buffer), Buffer.from(here.raw[i][a].buffer), `${def.ref} ${here.raw[i].k} ${a}`);
      assert.deepEqual(there.raw[i].face, here.raw[i].face, `${def.ref}: outer face ranges`);
      assert.deepEqual(there.raw[i].pane, here.raw[i].pane, `${def.ref}: window pane coordinates`);
    }
    assert.equal(there.tris, here.tris); assert.deepEqual(there.anchors, here.anchors);
    soups += here.raw.length;
  }
  assert.ok(soups > 100);
});

test('a builder that counts ends at the corners the drawing has, and a loose triangle is lit as three.js lights it', () => {
  const draw = (b: Builder) => { b.push(3, 1, -2, 0.7); b.wallSlab(0, 3, 0, 2, -0.1, 0.1, '#aa5544', '#eeeeee', { top: '#ffffff', ends: '#ffffff', endL: true }); b.tri([0.1, 0.2, 0.3], [4.7, 0.9, 1.1], [1.3, 5.1, 2.9], '#8a3b2a'); b.slab([[0, 0], [4, 0], [4, 3], [0, 3]], 1, 0.2, '#a77c52'); b.cyl(1, 0, 1, 0.2, 0.3, 2, '#5e412b'); b.pop(); b.box(0, 0, 0, 1, 1, 1, '#123456'); return b; };
  const counted = draw(new Builder(true)), drawn = draw(new Builder(false, counted)), plain = draw(new Builder());
  assert.equal(counted.tris(), plain.tris()); assert.deepEqual(drawn.raw(), plain.raw());
  const one = new Builder().tri([0.1, 0.2, 0.3], [4.7, 0.9, 1.1], [1.3, 5.1, 2.9], '#8a3b2a').raw()[0]!;
  const g = new THREE.BufferGeometry().setAttribute('position', new THREE.Float32BufferAttribute([0.1, 0.2, 0.3, 4.7, 0.9, 1.1, 1.3, 5.1, 2.9], 3)); g.computeVertexNormals();
  const v = new THREE.Vector3().fromBufferAttribute(g.attributes.normal as THREE.BufferAttribute, 0).normalize(); assert.deepEqual([...one.n.slice(0, 3)], [...new Float32Array(v.toArray())]);
});
