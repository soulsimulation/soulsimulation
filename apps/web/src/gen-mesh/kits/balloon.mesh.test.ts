// BALLOON-BODY: a god's ride balloon draws Core's hollow cabin (door in the back wall, floor top where the riders' feet are) instead
// of its kit's solid basket block, so a rider's body (y = basket y + floorY) stands visibly on the floor.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { envelopeShapes, mouthOf } from './balloon.mesh.ts';
import { MaterialLib } from '../materials.ts';
import { meshFor, type MeshCtx } from '../registry.ts';
import { KIND_SLOTS } from '../../v2-engine/source/kind-bounds.ts';
import { bodySlotsOf } from '../../v2-engine/take-bodies.ts';
import { BALLOON, buildBalloon } from '../../WorldBalloonRide.ts';

{
  const shapes = [{ kind: 'lathe', at: [0, 3.2, 0], tint: 'env' }, { kind: 'extrude', at: [0, .02, 0], tint: 'basket' }, { kind: 'extrude', at: [0, .78, 0], tint: 'rim' },
    { kind: 'cyl', at: [.5, 2.1, .5], tint: 'rope' }, { kind: 'cyl', at: [0, 2.6, 0], tint: 'burner' }, { kind: 'capsule', at: [2.9, 6.8, 0], tint: 'stripe' }];
  test('god ride balloon: drops the solid basket, rim, ropes and burner and keeps the envelope', () => {
    assert.deepEqual(envelopeShapes(shapes).map((s) => s.tint), ['env', 'stripe']);
    assert.equal(mouthOf(shapes), 3.2);
  });
  test('god ride balloon: the cabin floor top is at y 0 (Core floorY) and the cabin is hollow up to the rim', () => {
    const pos = buildBalloon({ basketOnly: true }).getAttribute('position');
    const L = BALLOON.basket.length / 2 - .1, W = BALLOON.basket.width / 2 - .1;
    let floorTop = -Infinity, inBody = 0;
    for (let i = 0; i < pos.count; i++) {
      const x = pos.getX(i), y = pos.getY(i), z = pos.getZ(i);
      if (Math.abs(x) < L && Math.abs(z) < W && y < .1) floorTop = Math.max(floorTop, y);
      // nothing solid where a rider stands (between the seats and the door), from the floor to the rim
      if (x > -.3 && x < .5 && Math.abs(z) < .3 && y > .05 && y < BALLOON.basket.height - .1) inBody++;
    }
    assert.ok(Math.abs(floorTop) < .01, `floor top ${floorTop}`);
    assert.equal(inBody, 0);
  });
  test('god ride balloon: the back wall (local -x) has the door gap', () => {
    const pos = buildBalloon({ basketOnly: true }).getAttribute('position');
    let inGap = 0;
    for (let i = 0; i < pos.count; i++) if (Math.abs(pos.getX(i) + BALLOON.basket.length / 2) < .02 && Math.abs(pos.getZ(i)) < .2 && pos.getY(i) > .1 && pos.getY(i) < .9) inGap++;
    assert.equal(inGap, 0);
  });
  test('#11771: the riders stand on the drawn floor, which is seen over the ground at the door and closes the basket all round', () => {
    const read = (path: string) => JSON.parse(readFileSync(new URL(`../../../../../${path}`, import.meta.url), 'utf8'));
    const entry = read('content/kinds/rides/balloon.json') as { slots: Record<string, { at_mm: number[] }> }, was = KIND_SLOTS['eden:balloon'];
    const def = (read('packages/world-compiler/src/core-kit/transport.json') as { name: string; make: { args: object } }[]).find((d) => d.name === 'core-balloon')!;
    KIND_SLOTS['eden:balloon'] = bodySlotsOf(entry); // the build fills it
    try {
      for (const s of [1, 1.3]) { // Eden's launch balloon is placed 1.3 times its size; the world leaves its places where they are
        const root = meshFor(def as never)!.build({ def, args: def.make.args, params: {}, entity: { id: 'e_1', s }, model: { entities: new Map() }, materials: new MaterialLib(), tint: () => '#888888' } as unknown as MeshCtx)!;
        root.scale.setScalar(s); root.updateMatrixWorld(true);
        const cabin = root.children.find((o) => o.name === 'balloon cabin')!, L = BALLOON.basket.length / 2, W = BALLOON.basket.width / 2;
        const hit = (from: number[], to: number[]) => new THREE.Raycaster(new THREE.Vector3(...from), new THREE.Vector3(...to)).intersectObject(cabin)[0];
        for (const { at_mm: [x, y, z] } of Object.values(entry.slots)) {
          const on = hit([x / 1000, y / 1000 + .2, z / 1000], [0, -1, 0]);
          assert.ok(on && Math.abs(on.point.y - y / 1000) < .01, `size ${s}: a rider's feet at ${y / 1000}, the floor under them at ${on?.point.y}`);
        }
        // from outside, at the ground and as far above and below it as the floor stands over it: the basket is closed, in the doorway too
        for (const y of [-.09, -.05, .02, .05, .09]) {
          for (let z = -W + .05; z < W; z += .05) for (const side of [-1, 1]) { const w = hit([side * 3, y, z], [-side, 0, 0]); assert.ok(w && Math.abs(Math.abs(w.point.x) - L) < .06, `size ${s}: open at ${side} ${z.toFixed(2)}, ${y} over the ground`); }
          for (let x = -L + .05; x < L; x += .05) for (const side of [-1, 1]) { const w = hit([x, y, side * 3], [0, 0, -side]); assert.ok(w && Math.abs(Math.abs(w.point.z) - W) < .06, `size ${s}: open at ${x.toFixed(2)} ${side}, ${y} over the ground`); }
        }
        // and seen from below in flight
        for (const x of [-L, -.4, 0, .4, L]) for (const z of [-W, 0, W]) assert.ok((hit([x * .99, -4, z * .99], [0, 1, 0])?.distance ?? 9) < 4, `size ${s}: open from below at ${x} ${z}`);
      }
    } finally { if (was) KIND_SLOTS['eden:balloon'] = was; else delete KIND_SLOTS['eden:balloon']; }
  });
}
