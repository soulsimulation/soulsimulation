// #11134: what hangs costs nothing while nobody is in it: on a page that freezes still things it is frozen like any other, turns in
// the very frame somebody swings, and is frozen again afterwards.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { registerHooks } from 'node:module';
import { hangers } from '../../../../mars/viewer/app/engine-view/hanging.ts';
import { hangRoles } from './hanging.ts';

type Drawn = { frozen?: THREE.Object3D[]; noFreeze?: boolean };

test('a swing is frozen while it is empty, wakes for whoever swings, and is frozen again after them', async () => {
  (globalThis as { location?: unknown }).location ??= new URL('http://offline.invalid/w/fixture');
  const index = new URL('./index.ts', import.meta.url).href;
  const hooks = registerHooks({ load(url, context, next) { return url === index ? { format: 'module', shortCircuit: true, source: "export { meshFor } from './registry.ts';" } : next(url, context); } });
  const { WorldEntityLayer } = await import('../WorldEntityLayer.ts').finally(() => hooks.deregister());
  const layer = new WorldEntityLayer((p) => p), inner = layer as unknown as { drawn: Map<string, Drawn & object>; live: Set<string>; thingsGroup: THREE.Group }, scene = new THREE.Scene(); layer.active = true; layer.freezeSettled = true; scene.add(layer.group);
  const obj = new THREE.Group(), part = new THREE.Group(), seat = new THREE.Mesh(new THREE.BoxGeometry(.5, .02, .2)); part.position.set(0, 2.4, 0); part.userData.role = 'hang'; part.userData.pivoted = true; seat.position.set(0, -1.8, 0); part.add(seat); obj.add(part); inner.thingsGroup.add(obj);
  const p = new THREE.Vector3(); inner.drawn.set('swing', { settled: true, obj, from: { p, s: 1 }, to: { p: p.clone(), s: 1 }, t0: 0, dur: .001, defHash: 'swing' } as never); inner.live.add('swing'); hangRoles(obj, 'swing');
  let now = 1000; const d = () => inner.drawn.get('swing')!, z = () => new THREE.Vector3().setFromMatrixPosition(seat.matrixWorld).z, swing = (a: number | null) => { hangers.get('swing')!.deref()!(a === null ? [] : [{ pivot: [0, 2.4, 0], axis: 'x', angle: a }]); const at = z(); now += 16; layer.update(.016, now); scene.updateMatrixWorld(); assert.equal(z(), at, 'drawn where whoever sits there was put'); return at; };
  now += 16; layer.update(.016, now); scene.updateMatrixWorld(); assert.ok(d().frozen, 'empty'); assert.equal(inner.live.size, 0, 'and not looked at any more');
  for (const a of [.1, .2, .3]) { assert.ok(Math.abs(swing(a) + 1.8 * Math.sin(a)) < 1e-9); assert.equal(d().frozen, undefined, 'swung in'); }
  assert.equal(obj.userData.renderDynamic, true, 'not merged with what stands still');
  assert.ok(Math.abs(swing(null)) < 1e-9); swing(null); assert.ok(d().frozen, 'empty again'); assert.equal(inner.live.size, 0); assert.equal(obj.userData.renderDynamic, undefined);
});
