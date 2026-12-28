// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/fx/given-off-late.test.ts
// The stand-in for what things give off: what is put before the drawing is here is drawn as if it had been here.
import test from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import * as THREE from 'three';
import { LateGivenOff } from './given-off-late.ts';
import type { GivenOffLayer, GivesOffDef } from './given-off.ts';

const steams = (row: object = {}) => ({ gives_off: { rows: [{ like: 'steam', from: [0, 1200, 0], ...row }], units: {} } }) as unknown as GivesOffDef;
const world = () => { const into = new THREE.Group(), late = new LateGivenOff(into, { clock: () => 0 }), at = (x: number) => { const o = new THREE.Object3D(); o.position.x = x; into.add(o); return o; };
  const row = (i: number) => Array.from((late as unknown as { layer: GivenOffLayer }).layer.data.subarray(i * 32, i * 32 + 4)).map((n) => Math.round(n * 1000) / 1000); return { into, late, at, row }; };

test('a drawing that does not come is asked for again at the next thing, and what was put before is drawn then', async () => {
  let fails = 1; const hook = registerHooks({ resolve(at, ctx, next) { if (at === './given-off.ts' && fails-- > 0) throw Error('not there'); return next(at, ctx); } });
  const w = world(), a = w.at(1), b = w.at(2); w.late.put('a', steams(), {}, () => a); await w.late.ready; w.late.step();
  assert.equal(w.late.ready, null); assert.equal(w.into.children.length, 2, 'nothing drawn, nothing thrown');
  w.late.put('b', steams(), {}, () => b); await w.late.ready; hook.deregister(); w.late.step();
  assert.deepEqual([w.row(0), w.row(1)], [[1, 1.2, 0, 1], [2, 1.2, 0, 1]]);
});
test('a part that turned while the drawing was on its way still gives off from its own spot', async () => {
  const w = world(), o = w.at(0), built = new THREE.Group(), arm = new THREE.Group(); arm.userData.role = 'arm'; built.add(arm); o.add(built);
  w.late.put('a', steams({ from: [1000, 0, 0], part: 'arm' }), {}, () => o, built); arm.rotation.z = Math.PI / 2; await w.late.ready; w.late.step();
  assert.deepEqual(w.row(0).slice(0, 3), [0, 1, 0], 'at the arm\'s end, which points up by now');
  arm.rotation.z = 0; w.late.step(); assert.deepEqual(w.row(0).slice(0, 3), [1, 0, 0]);
});
test('nothing is fetched for a thing that gives nothing off; one gone, or a world left, before it came leaves nothing', async () => {
  const w = world(), a = w.at(1), b = w.at(2); w.late.put('x', {}, {}, () => a); w.late.step(); assert.equal(w.late.ready, null);
  w.late.put('a', steams(), {}, () => a); w.late.put('b', steams(), {}, () => b); w.late.drop('a'); await w.late.ready; w.late.step(); assert.equal(w.row(0)[0], 2);
  w.late.drop('b'); w.late.step(); assert.equal(w.into.children.find((c) => c.name.startsWith('given off'))!.visible, false);
  const left = world(), c = left.at(1); left.late.put('c', steams(), {}, () => c); const ready = left.late.ready; left.late.dispose(); await ready; assert.equal(left.into.children.length, 1);
});
