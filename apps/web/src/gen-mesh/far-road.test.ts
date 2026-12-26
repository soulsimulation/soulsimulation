// #10987: a road painted past the ground's edge begins where a road of the world ends on its line, and nowhere else.
//   node --test apps/web/src/gen-mesh/far-road.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import { fromRoadEnds } from './scenery.mesh.ts';

type P = [number, number];
const SIDE = 1280, EDGE = SIDE / 2, LINE: P[] = [[-3000, 40], [3000, 40]];
/** The far land's roads mesh in a world with these roads and other things in it, and the far land's own counts. */
function farRoads(roads: P[][], also: unknown[] = [], lines: 'dashed' | boolean = 'dashed') {
  const w = new WorldModel({ constants: { extent: SIDE, ground: 'land' }, seed: 'road', state: { ground: { palette: 'desert' } } as never });
  for (const d of CORE_KIT as DefInput[]) w.defineDef(d, 'core', 0);
  const far = { op: 'place', def: 'core/far-land@1', p: [0, 0], params: { radius: 2300, areas: [], strips: [], roads: [{ pts: LINE, w: 12, lines }] } };
  const r = applyBatch(w, { ops: [...also, far, ...roads.map((path) => ({ op: 'place', def: 'core/street@1', shape: { path }, params: { width: 11, material: 'asphalt', kerb: false, shoulder: 0 } }))] } as never, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const e = [...w.entities.values()].find((x) => (w.resolvedDef(x.def)?.make as { gen?: string }).gen === 'far-land/1')!, def = w.resolvedDef(e.def)!, params: Record<string, unknown> = {};
  for (const [k, f] of Object.entries(def.params)) if ((f as { default?: unknown }).default !== undefined) params[k] = (f as { default?: unknown }).default;
  Object.assign(params, e.params ?? {});
  const ctx = { def, entity: e, params, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: new MaterialLib(), tint: (_k: string, f: string) => f } as unknown as MeshCtx;
  const obj = meshFor(def)!.build(ctx)!, mesh = obj.getObjectByName('far land: roads') as THREE.Mesh;
  return { w, mesh, draws: (obj.userData.farLand as { draws: number }).draws };
}
/** Whether the mesh covers a point of the ground, seen from above, and how high it lies there. */
function at(mesh: THREE.Mesh, x: number, z: number): number | null {
  const p = mesh.geometry.attributes.position, i = mesh.geometry.index!;
  for (let t = 0; t < i.count; t += 3) {
    const [a, b, c] = [i.getX(t), i.getX(t + 1), i.getX(t + 2)], s = (k: number, l: number) => (p.getX(l) - p.getX(k)) * (z - p.getZ(k)) - (p.getZ(l) - p.getZ(k)) * (x - p.getX(k));
    const [u, v, q] = [s(b, c), s(c, a), s(a, b)], all = u + v + q; if (Math.abs(all) < 1e-9 || Math.min(u / all, v / all, q / all) < -1e-6) continue;
    return (p.getY(a) * u + p.getY(b) * v + p.getY(c) * q) / all;
  }
  return null;
}
const same = (a: THREE.Mesh, b: THREE.Mesh) => ['position', 'color'].every((k) => Buffer.from(a.geometry.attributes[k].array.buffer).equals(Buffer.from(b.geometry.attributes[k].array.buffer))) && Buffer.from(a.geometry.index!.array.buffer).equals(Buffer.from(b.geometry.index!.array.buffer));

test('a road that ends inside is met there at both ends, on the ground, in the same draws', () => {
  const none = farRoads([]);
  for (const lines of ['dashed', true, false] as const) {
    const { w, mesh, draws } = farRoads([[[-450, 40], [0, 40], [500, 40]]], [], lines);
    for (let x = 452; x < EDGE + 60; x += 7.3) for (const z of [35, 40.02, 45]) for (const [sx, y] of [[x, at(mesh, x, z)], [-x, at(mesh, -x, z)]] as const) {
      if (sx < 0 || x > 501) { assert.notEqual(y, null, `${lines}: nothing at ${sx}, ${z}`); if (x < EDGE) assert.ok(Math.abs(y! - w.terrain.sample(sx, z) - 0.08) < 0.05, `${lines}: ${y} at ${sx}`); }
    }
    for (const x of [-440, -200, 0, 300, 490]) assert.equal(at(mesh, x, 41), null, `${lines}: it lies on the world's own road at ${x}`);
    for (const x of [499.3, -449.3]) assert.notEqual(at(mesh, x, 41), null, `${lines}: a bare line at the join at ${x}`);
    assert.equal(draws, none.draws);
  }
});

test('nothing changes with no road, one off the line, one across it, one that reaches the edge, or something in between', () => {
  const none = farRoads([]).mesh;
  assert.equal(at(none, 600, 41), null); assert.notEqual(at(none, EDGE + 20, 41), null);
  const cases: [string, P[][], unknown[]?][] = [['off the line', [[[-300, 200], [300, 200]]]], ['across it', [[[100, -300], [100, 300]]]], ['ends on it from the side', [[[100, 300], [100, 40]]]], ['a street that meets it at 85 degrees', [[[126.2, 340], [100, 40]]]], ['one at 30 degrees', [[[360, 190], [100, 40]]]],
    ['reaches the edge', [[[-EDGE + 1, 40], [EDGE - 1, 40]]]],
    ['a crate in the way at either end', [[[-450, 40], [450, 40]]], [-550, 550].map((x) => ({ op: 'place', def: 'core/crate@1', p: [x, 40] }))]];
  for (const [name, roads, also] of cases) assert.ok(same(farRoads(roads, also).mesh, none), name);
});

test('the way begins at the end nearest the edge and leaves the rest as it was', () => {
  const rect: [number, number, number, number] = [-100, -100, 100, 100], way: P[] = [[-300, 0], [0, 0], [0, 300]];
  const { on, rest } = fromRoadEnds(way, rect, 10, [{ line: [[-60, 1], [0, 0], [0, 50]], w: 10 }, { line: [[0, 60], [0, 80]], w: 10 }]);
  assert.deepEqual(on.map((o) => [o.inside[0], o.inside.at(-1), o.out.at(-1)]).sort(), [[[-60, 1], [-100, 0], [-300, 0]], [[0, 80], [0, 100], [0, 300]]].sort());
  assert.deepEqual(rest.map((p) => p.map((v) => Math.round(v * 1000) / 1000 + 0)), [[-60, 0], [0, 0], [0, 80]]);
  // an end beside the line, a point of the way close ahead of it: no step sideways
  assert.deepEqual(fromRoadEnds([[-300, 0], [-51, 0], [300, 0]], rect, 10, [{ line: [[-50, 4], [50, 4]], w: 10 }]).on.map((o) => o.inside).sort(), [[[-50, 4], [-100, 0]], [[50, 4], [100, 0]]]);
  assert.deepEqual(fromRoadEnds(way, rect, 10, []), { on: [], rest: way });
});
