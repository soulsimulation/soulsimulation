// A tennis court is drawn in a real court's proportions, whatever the area it stands on (#10013).
//   node --test apps/web/src/gen-mesh/tennis-court.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import { meshFor, type MeshCtx } from './registry.ts';
import { MaterialLib } from './materials.ts';
import './areas.mesh.ts';

/** What is drawn of a court on an area `width` by `length` m, long side along z, from its middle: the lines across it (how
 *  far out, and how far to each side), the lines along it (how far to the side), the blue field's and the net's reach. */
function court(width: number, length: number) {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'court' }), have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...(terrainKit as unknown as DefInput[]).filter((d) => !have.has(d.name))]) w.defineDef(d, 'core', 0);
  const x = width / 2, z = length / 2, shape = { area: [[-x, -z], [x, -z], [x, z], [-x, z]] as [number, number][] };
  const r = applyBatch(w, { ops: [{ op: 'place', def: 'core/pitch@1', name: 'court', shape, params: { sport: 'tennis' } }] }, 'god', 1);
  assert.equal(r.result.accepted, true, JSON.stringify(r.result));
  const e = w.get('court')!, def = w.resolvedDef(e.def)!;
  const mesh = meshFor(def)!.build({ def, entity: e, params: e.params as never, args: {}, baked: w.bake(def, e.params ?? {}, e.seed ?? 0, e.shape), model: w, materials: new MaterialLib(), tint: (_k, f) => f } as MeshCtx) as THREE.Mesh;
  const g = mesh.geometry.index ? mesh.geometry.toNonIndexed() : mesh.geometry, p = g.attributes.position, c = g.attributes.color;
  const cords = new Set<number>(), tape = new Map<number, number>();
  const across = new Map<number, number>(), along = new Map<number, number>(), field = [0, 0]; let net = 0;
  const far = (m: Map<number, number>, at: number, reach: number) => { const k = Math.round(Math.abs(at) * 1000) / 1000; m.set(k, Math.max(m.get(k) ?? 0, reach)); };
  for (let i = 0; i < p.count; i += 3) {
    const X = [0, 1, 2].map((k) => p.getX(i + k)), Z = [0, 1, 2].map((k) => p.getZ(i + k)), y = Math.max(...[0, 1, 2].map((k) => p.getY(i + k)));
    const lo = [Math.min(...X), Math.min(...Z)], hi = [Math.max(...X), Math.max(...Z)], wide = hi[0] - lo[0], deep = hi[1] - lo[1];
    if (y > 0.09) {
      net = Math.max(net, hi[0]);
      if (Math.max(...Z.map(Math.abs)) < 0.08) {
        if (c.getX(i) > 0.7) for (let k = 0; k < 3; k++) {
          const x = Math.round(X[k] * 1000);
          tape.set(x, Math.max(tape.get(x) ?? 0, p.getY(i + k)));
        }
        // The dark mesh is planar and stops above the court. Posts and the white strap are cylinders.
        if (deep === 0 && wide > 0 && wide < 0.04 && c.getX(i) < 0.7 && y - Math.min(...[0, 1, 2].map(k => p.getY(i + k))) > 0.6) cords.add(Math.round((hi[0] + lo[0]) * 500));
      }
      continue;
    }
    if (c.getX(i) > 0.7) { // white: a line, 5 cm wide
      if (deep < 0.06 && wide > 0.06) far(across, (lo[1] + hi[1]) / 2, hi[0]); else if (wide < 0.06 && deep > 0.06) far(along, (lo[0] + hi[0]) / 2, hi[1]);
    } else if (c.getZ(i) > c.getY(i)) { field[0] = Math.max(field[0], hi[0]); field[1] = Math.max(field[1], hi[1]); }
  }
  const list = (m: Map<number, number>) => [...m].sort((a, b) => a[0] - b[0]);
  return { across: list(across), along: list(along), field, net, cords, tape };
}
const near = (got: number, want: number, what: string) => assert.ok(Math.abs(got - want) < 0.002, `${what}: ${got.toFixed(3)} m, not ${want.toFixed(3)}`);
/** The court is `k` times a real one: 23.77 by 10.97 m, 8.23 m wide for two, service lines 6.4 m from the net. */
function real(width: number, length: number, k: number) {
  const { across, along, field, net } = court(width, length);
  assert.deepEqual([across.length, along.length], [2, 3], `lines at ${JSON.stringify({ across, along })}`);
  near(across[0][0], 6.4 * k, 'service line'); near(across[0][1], 4.115 * k, 'its half length');
  near(across[1][0], 11.885 * k, 'baseline'); near(across[1][1], 5.485 * k, 'its half length');
  near(along[0][0], 0, 'centre line'); near(along[0][1], 6.4 * k, 'its reach');
  near(along[1][0], 4.115 * k, 'singles sideline'); near(along[2][0], 5.485 * k, 'doubles sideline'); near(along[2][1], 11.885 * k, 'its reach');
  near(field[0], 5.485 * k, 'blue field, to the side'); near(field[1], 11.885 * k, 'blue field, to the end');
  assert.ok(Math.abs(net - 6.385 * k) < 0.06, `net and posts reach ${net.toFixed(3)} m, not ${(6.385 * k).toFixed(3)}`);
}

test('on an area with room for it a tennis court has its real measures', () => { real(18.28, 36.58, 1); real(17.1, 34.8, 1); });
test('on a smaller area it is scaled by one number, service line and net too', () => {
  real(12, 18, 8 / 11.885);   // too short
  real(9, 40, 3.5 / 5.485);   // too narrow
});

test('a tennis net has upright cords and a continuous band dipping to the centre', () => {
  for (const [width, length] of [[12, 18], [18.28, 36.58], [9, 40]]) {
    const { cords, tape, net } = court(width, length);
    const ordered = [...cords].sort((a, b) => a - b);
    for (let i = 1; i < ordered.length; i++) assert.ok(ordered[i] - ordered[i - 1] < 130, 'gap in the net');
    const tapePoints = [...tape.keys()].sort((a, b) => a - b);
    for (const sign of [-1, 1]) {
      const side = [...cords].filter(x => sign * x > 0);
      assert.ok(side.length >= 20 && Math.max(...side.map(Math.abs)) / 1000 > net - 0.24);
    }
    assert.ok(Math.abs((tape.get(0) ?? 0) - 0.914) < 0.02);
    for (const key of [tapePoints[0], tapePoints.at(-1)!]) {
      assert.ok(Math.abs(Math.abs(key / 1000) - net) < 0.08);
      const rim = tapePoints.filter(x => Math.abs(x - key) < 10).map(x => tape.get(x)!);
      assert.ok(Math.abs(Math.max(...rim) - 1.07) < 0.02);
    }
  }
});
