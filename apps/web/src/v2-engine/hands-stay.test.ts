// #12055: when a body looks round at somebody near, breathes and shifts its weight (idle life, after the pose), the hands of whoever plays at a thing
// stay at their place, and what is in both hands goes along with them. On the real rigs, as the page does it (LiveWorld): idle life, then `followHands`.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import * as handsFollow from '../../../../mars/viewer/app/engine-view/hands-follow.ts';
import { HumanViews, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { palm, type Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { handsAtPlace, WorldIdleLife, type IdleSoul } from '../WorldIdleLife.ts';
import { template } from './hand-reach-fixture.ts';

type Seen = { arms: Arm[]; prop?: { kind: string; obj: THREE.Object3D } };
const SIT = { baseActivity: 'sit', seatHeight: 0.45 }, NEAR = [1.8, 0, 1.6] as [number, number, number];
/** The farthest, m, over 20 s with somebody near: each palm from where it was posed; each palm from its place on what both hands hold; and how far the head turned. */
async function looksRound(wire: string, more: Record<string, unknown>, handContact = handsAtPlace(more)) {
  const views = new HumanViews(), life = new WorldIdleLife(), far = { hand: 0, slip: 0, head: 0, kind: '' }; views.hands = handsFollow; views.setTemplates([await template(wire)]);
  for (let i = 0; i < 400; i++) {
    const t = 40 + i / 20, state = { activity: 'idle', baseActivity: 'idle', ...more }; views.setFrame([{ id: 'b.7', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, ...state } as never], t); views.render(1);
    const root = views.bodyObject('b.7')!, v = [...(views as unknown as { views: Map<string, Seen> }).views.values()][0], head = root.getObjectByName('Head')!;
    const palms = () => { root.updateMatrixWorld(true); return v.arms.map((a) => palm(a, new THREE.Vector3())); };
    const held = () => { const at = v.prop?.obj.visible ? v.prop.obj.matrixWorld.clone().invert() : undefined; return at && palms().map((p) => p.applyMatrix4(at)); };
    const was = palms(), had = held(), faced = head.getWorldQuaternion(new THREE.Quaternion());
    life.apply([{ id: 'b.7', root, p: [0, 0, 0], yaw: 0, activity: state.activity, speaking: false, seated: state.baseActivity === 'sit', handContact } as IdleSoul,
      { id: 'near', root: null, p: NEAR, yaw: Math.atan2(-NEAR[2], -NEAR[0]), activity: 'idle', speaking: true }], t, 1 / 20);
    views.followHands();
    const now = palms(), has = held(), most = (a: THREE.Vector3[], b: THREE.Vector3[]) => Math.max(...a.map((p, k) => p.distanceTo(b[k])));
    if (i > 40) { far.hand = Math.max(far.hand, most(now, was)); far.head = Math.max(far.head, head.getWorldQuaternion(new THREE.Quaternion()).angleTo(faced)); if (had && has) { far.slip = Math.max(far.slip, most(has, had)); far.kind = v.prop!.kind; } }
    life.restore();
  }
  views.clear(); return far;
}

test('somebody near: a player has the hands at the keys all the while and still looks round; without that rule they leave them', async () => {
  setHumanGround(() => 0);
  try {
    const plays = { activity: 'play-music', instrument: 'piano', playedAt: [0.42, 0.92, 0, 1, 0] };
    for (const wire of Object.keys(CHARACTER_WIRE)) {
      const { hand, head } = await looksRound(wire, plays); assert.ok(hand < 0.005, `${wire}: ${hand} m off the keys`); assert.ok(head > 0.3, `${wire}: the head turns ${head}`);
    }
    assert.ok((await looksRound(Object.keys(CHARACTER_WIRE)[0], plays, false)).hand > 0.05, 'the check sees it');
  } finally { setHumanGround(null); }
});

test('somebody near: what is in both hands stays in them, a book, cards, a guitar, a violin', async () => {
  setHumanGround(() => 0);
  try {
    const both: [string, Record<string, unknown>][] = [['book', { activity: 'read', prop: 'book' }], ['book', { activity: 'read', prop: 'book', ...SIT }], ['cards', { activity: 'play-cards', prop: 'cards', ...SIT }],
      ['guitar', { activity: 'play-music', instrument: 'guitar' }], ['violin', { activity: 'play-music', instrument: 'violin' }]];
    for (const wire of Object.keys(CHARACTER_WIRE)) for (const [what, more] of both) {
      const { slip, hand, kind } = await looksRound(wire, more); assert.equal(kind, what);
      assert.ok(hand > 0.01, `${wire}, ${what}: the body is alive (${hand} m)`); assert.ok(slip < 0.005, `${wire}, ${what}: slips ${slip} m in the hands`);
    }
  } finally { setHumanGround(null); }
});

test('which hands are at a place: one that reaches, by the world, and those of who plays at a thing', () => {
  assert.deepEqual([{ handAt: [0, 0, 0] }, { otherAt: [0, 0, 0] }, { playedAt: [0.4, 0.9, 0, 1, 0] }, { playedAt: null }, {}].map(handsAtPlace), [true, true, true, false, false]);
});
