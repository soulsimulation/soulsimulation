// The net of a pitch stands where it is drawn: the posts and the net the world blocks with (`netOf`, pitch/1) reach as far to
// each side, and as high, as the drawn ones (#11222). A drawing that changes its measures alone fails here.
//   node --test apps/web/src/gen-mesh/net-stands.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import './areas.mesh.ts';

/** A pitch's drawn net and posts and its solid ones, on an area `width` by `length` m, long side along z, from its middle. */
function net(sport: string, width: number, length: number) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'net' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter((d) => !have.has(d.name))]) w.defineDef(d, 'core', 0);
  const x = width / 2, z = length / 2, shape = { area: [[-x, -z], [x, -z], [x, z], [-x, z]] as [number, number][] };
  const r = applyBatch(w, { ops: [{ op: 'place', def: 'core/pitch@1', name: 'court', shape, params: { sport } }] }, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const e = w.get('court')!, def = w.resolvedDef(e.def)!, baked = w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape);
  const mesh = meshFor(def)!.build({ def, entity: e, params: e.params as never, args: {}, baked, model: w, materials: new MaterialLib(), tint: (_k, f) => f } as MeshCtx) as THREE.Mesh;
  const p = mesh.geometry.attributes.position;
  // Nothing but the net and its posts rises above the lines on these two.
  let reach = 0, high = 0;
  for (let i = 0; i < p.count; i++) if (p.getY(i) > 0.09) { reach = Math.max(reach, Math.abs(p.getX(i))); high = Math.max(high, p.getY(i)); }
  const of = (tag: string) => baked.colliders.filter((o) => o.tag === tag);
  return { reach, high, posts: of('net-post'), nets: of('net') };
}

const POST = 0.05; // m: a drawn post's radius
test('the posts and the net block where they are drawn, on a small area too', () => {
  for (const sport of ['tennis', 'volleyball']) for (const [width, length] of [[18.28, 36.58], [12, 18], [9, 40], [4, 8]]) {
    const { reach, high, posts, nets } = net(sport, width, length), what = `${sport} on ${width} by ${length}`;
    assert.deepEqual([posts.length, nets.length], [2, 1], what);
    for (const o of posts) {
      assert.ok(Math.abs(Math.abs(o.c[0]) + POST - reach) < 0.01, `${what}: a post at ${o.c[0].toFixed(3)} m, drawn out to ${reach.toFixed(3)}`);
      assert.ok(Math.abs(o.c[1]) < 0.01, what);
    }
    assert.ok(Math.abs(nets[0].half[1] + POST - reach) < 0.01, `${what}: the net is ${nets[0].half[1].toFixed(3)} m to each side`);
    assert.ok(high >= nets[0].y1 && high - nets[0].y1 < 0.2, `${what}: ${high.toFixed(2)} m high, the net to ${nets[0].y1}`);
  }
});
