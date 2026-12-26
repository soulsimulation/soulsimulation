// A boat lies where the world has it: it bobs, rolls and sways there, by a pier and on open water; one on land is still.
//   node --test apps/web/src/gen-mesh/boats.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { CORE_KIT, WorldModel, applyBatch, type DefInput } from '@souls/world-compiler';
import terrainKit from '../../../../packages/world-compiler/src/core-kit/terrain.json' with { type: 'json' };
import transportKit from '../../../../packages/world-compiler/src/core-kit/transport.json' with { type: 'json' };
import * as THREE from 'three';
import { AFLOAT, animate, bindMotionModel, hasMotion, isBoat } from './motion.ts';

function world() {
  const w = new WorldModel({ constants: { extent: 1000, ground: 'land' }, seed: 'boats' });
  const have = new Set(CORE_KIT.map((d) => d.name));
  for (const d of [...CORE_KIT, ...([...terrainKit, ...transportKit] as unknown as DefInput[]).filter((d) => !have.has(d.name) && (have.add(d.name), true))]) w.defineDef(d, 'core', 0);
  return w;
}
test('on open water and by a pier it sways where the world has it, and whoever gets in finds the seat there; on land it is still', () => {
  const w = world();
  const r = applyBatch(w, { ops: [
    { op: 'place', def: 'core/lake@1', name: 'lake', shape: { area: [[-60, -60], [60, -60], [60, 60], [-60, 60]] }, params: { level: -0.3 } },
    { op: 'place', def: 'core/pier@1', name: 'jetty', shape: { path: [[-60, 0], [-30, 0]] }, params: { width: 2 } },
    { op: 'place', def: 'core/rowing-boat@1', name: 'middle', p: [10, 10] },
    { op: 'place', def: 'core/rowing-boat@1', name: 'tied', p: [-40, 2.6] },
  ] } as never, 'god', 0) as { result: { accepted: boolean } };
  assert.equal(r.result.accepted, true, JSON.stringify(r.result).slice(0, 600));
  const seat = new THREE.Vector3(0, 0.39, 0.1);
  /** How far its place and its seat are drawn from where the world has them, sideways, at most; and how far it goes up and down. */
  const sways = (name: string, model: WorldModel | null, at?: [number, number]) => {
    const e = w.get(name)!, d = w.resolvedDef(e.def)!, p = w.worldPose(e), o = new THREE.Object3D(), yaw = 0.7; assert.ok(isBoat(d) && hasMotion(d)); bindMotionModel(model);
    const [x, z] = at ?? [p.x, p.z], y = at ? 0 : -0.3, home = seat.clone().applyAxisAngle(new THREE.Vector3(0, 1, 0), yaw), v = new THREE.Vector3(); let hull = 0, bench = 0, low = Infinity, high = -Infinity;
    for (let t = 0; t < 900; t += 0.37) {
      o.position.set(x, y, z); animate(o, e, d, 1e9 + t, { y, yaw }); o.updateMatrixWorld(true); v.copy(seat).applyMatrix4(o.matrixWorld);
      hull = Math.max(hull, Math.hypot(o.position.x - x, o.position.z - z)); bench = Math.max(bench, Math.hypot(v.x - x - home.x, v.z - z - home.z)); low = Math.min(low, o.position.y); high = Math.max(high, o.position.y);
    }
    return { hull, bench, rises: high - low, afloat: AFLOAT.has(o) };
  };
  for (const [what, s] of [['open water', sways('middle', w)], ['by the pier', sways('tied', w)], ['no world to ask', sways('middle', null)]] as const) {
    assert.ok(s.afloat && s.rises > 0.08 && s.hull > 0.01, `${what}: it moves: ${JSON.stringify(s)}`);
    assert.ok(s.hull <= 0.0301 && s.bench < 0.05, `${what}: it stays where it is: ${JSON.stringify(s)}`);
  }
  assert.deepEqual(sways('middle', w, [100, 100]), { hull: 0, bench: sways('middle', w, [100, 100]).bench, rises: 0, afloat: false }); assert.ok(sways('middle', w, [100, 100]).bench < 1e-9);
});
