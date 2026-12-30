// #11931: a violin is played from under the chin: its neck in the left hand, its broad end back at the player, the bow in the right.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { activityFrame, makeProp, placeProp } from './activity-poses.ts';

const HALF = .19, SHOULDERS = 1.34, V = (x: number, y: number, z: number) => new THREE.Vector3(x, y, z);

test('a violin and a viola lie from the chin to the left hand, strings up, and the bow goes from the right hand over them', () => {
  for (const kind of ['violin', 'viola'] as const) for (const yaw of [0, 2]) for (const seconds of [0, .3, .8, 1.4]) {
    const turn = new THREE.Quaternion().setFromAxisAngle(V(0, 1, 0), yaw), at = (p: THREE.Vector3) => p.applyQuaternion(turn);
    // the player looks along x, so the left is -z
    const [l, r] = activityFrame('play-music', 'idle', seconds, 'who', { instrument: kind })!.hands!;
    const left = at(V(l![0], SHOULDERS + l![2], -HALF - l![1])), right = at(V(r![0], SHOULDERS + r![2], HALF + r![1])), prop = makeProp(kind);
    placeProp(prop, kind, left, right, at(V(1, 0, 0)));
    const of = (x: number, y: number, z: number) => V(x, y, z).applyMatrix4(prop.matrix), size = kind === 'viola' ? 1.15 : 1;
    const chin = at(V(.08, SHOULDERS + .1, 0)), broad = of(0, -.17 * size, 0), scroll = of(0, .4 * size, 0), what = `${kind} ${yaw} ${seconds}`;
    assert.ok(broad.distanceTo(chin) < .13, `${what}: broad end ${broad.distanceTo(chin)} m from the chin`);
    assert.ok(left.distanceTo(of(0, .3 * size, 0)) < .05, `${what}: the neck in the left hand`);
    assert.ok(scroll.distanceTo(chin) > broad.distanceTo(chin) + .3, `${what}: the neck points away`);
    assert.ok(of(1, 0, 0).sub(of(0, 0, 0)).y > .95, `${what}: strings up`);
    const bow = prop.getObjectByName('bow')!, along = V(0, 1, 0).applyQuaternion(bow.quaternion), mid = bow.position.clone();
    const near = (p: THREE.Vector3) => { const k = p.clone().sub(mid).dot(along); return { off: p.distanceTo(mid.clone().addScaledVector(along, k)), k }; };
    const hand = near(right.clone().applyMatrix4(prop.matrix.clone().invert())), strings = near(V(.05, .06, 0));
    assert.ok(hand.off < .001 && Math.abs(hand.k) < .28 * size, `${what}: the bow is in the right hand`);
    assert.ok(strings.off < .001 && Math.abs(strings.k) < .28 * size, `${what}: the bow lies on the strings (${strings.k})`);
  }
});
