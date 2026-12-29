// A part that goes by itself (a clock's hand) stands where the world has it at the moment the picture is made from, in the
// first picture already: live, in a still, and after a jump back.
import test from 'node:test'; import assert from 'node:assert/strict'; import * as THREE from 'three';
import { applyLook, looksNow, placeGoing, setLooksClock } from './vocab-look.ts';
import type { MeshCtx } from './registry.ts';

const S = 1_000_000, SET = 1_798_000_000 * S; // set in this microsecond, at 0; six degrees a second
const minute = { value: 0, per_s: 6000, set_us: SET };
const table = [{ part: 'needle', field: 'minute', do: 'rotate', axis: 'z', range: [0, 360_000], to: [0, -360_000] }];
function clock(parts = ['needle'], looks_table: unknown[] = table, state: Record<string, unknown> = { minute }) {
  const root = new THREE.Group(), face = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()), hands = parts.map((role) => { const g = new THREE.Group(); g.userData.role = role; g.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())); return g; });
  root.add(...(parts.includes('all') ? [] : [face]), ...hands);
  applyLook(root, { def: { params: {}, tags: [], state: { minute: { type: 'number', default: 0 } }, components: {} }, params: {}, entity: { id: 'clock-' + Math.random(), state }, args: { looks_table }, baked: { box: [1, 1, 1] } } as unknown as MeshCtx);
  return { root, hand: hands[0] };
}
/** One picture as the page makes it: the moment, what goes by itself, then three's own matrices. */
const picture = (scene: THREE.Scene, us: number) => { setLooksClock(() => us); placeGoing(); scene.updateMatrixWorld(); };
/** The hand as drawn: from the matrix the picture is drawn with, in degrees clockwise. */
const drawn = (hand: THREE.Object3D) => { const e = hand.matrixWorld.elements, a = -Math.atan2(e[1], e[0]) * 180 / Math.PI; return Math.round(((a % 360) + 360) % 360 * 100) / 100; };

test('a still, a jump back and the live page place the hand the same at the same moment, each in its first picture', () => {
  const at = SET + 95 * S; // one turn and 35 s: 210 degrees
  try {
    // a still: built while the page has no moment yet, then one picture
    setLooksClock(() => null); const still = new THREE.Scene(), a = clock(); still.add(a.root); assert.equal(looksNow(), null);
    picture(still, at); const first = drawn(a.hand);
    // the live page: many pictures up to that moment
    const live = new THREE.Scene(); setLooksClock(() => at - 40 * S); const b = clock(); live.add(b.root); for (let t = at - 40 * S; t <= at; t += S / 2) picture(live, t);
    // a jump back from an hour later, paused: one picture
    const back = new THREE.Scene(); setLooksClock(() => at + 3600 * S); const c = clock(); back.add(c.root); picture(back, at + 3600 * S); picture(back, at);
    assert.deepEqual([first, drawn(b.hand), drawn(c.hand)], [210, 210, 210]);
  } finally { setLooksClock(() => null); }
});

test('it goes on after a whole turn, and stands before it was set; its matrix stays live', () => {
  const scene = new THREE.Scene(); setLooksClock(() => SET); const { root, hand } = clock(); scene.add(root);
  try {
    assert.equal(hand.userData.animates, true);
    assert.deepEqual([0, 15, 59, 60, 61, 60 * 60 * 24 + 15].map((s) => { picture(scene, SET + s * S); return drawn(hand); }), [0, 90, 354, 0, 6, 90]);
    picture(scene, SET - 10 * S); assert.equal(drawn(hand), 0);
  } finally { setLooksClock(() => null); }
});

test('what does not go by itself is not kept busy, and a thing taken away is let go of', () => {
  const asked = { n: 0 }, count = () => { asked.n = 0; setLooksClock(() => { asked.n++; return SET; }); placeGoing(); return asked.n; }, before = count();
  try {
    clock(['needle'], table, { minute: { ...minute, per_s: 0 } }); assert.equal(count(), before, 'a stopped clock');
    clock(['needle'], [{ part: 'needle', field: 'minute', do: 'steam', range: [0, 9], to: [0, 1000] }]); assert.equal(count(), before, 'what plumes and plants read for themselves');
    const scene = new THREE.Scene(), { root } = clock(); scene.add(root); assert.equal(count(), before + 1); scene.remove(root);
    for (let i = 0; i < 400; i++) placeGoing();
    assert.ok(count() <= before, 'gone');
    const site = new THREE.Group(); site.add(clock().root); scene.add(site); for (let i = 0; i < 400; i++) placeGoing();
    assert.equal(count(), before + 1, 'one in a wrapper stays while that is in the scene'); scene.remove(site);
    for (let i = 0; i < 400; i++) placeGoing();
    assert.ok(count() <= before, 'and goes with it');
  } finally { setLooksClock(() => null); }
});

test('clocks made at different times all show the world\'s time of day, in the first picture, after a jump and past midnight', () => {
  const hands = [['hour', 43_200], ['minute', 3600]].map(([part, span]) => ({ part, field: '@time_of_day', do: 'rotate', axis: 'z', range: [0, span], to: [0, -360_000] }));
  const scene = new THREE.Scene(), made: THREE.Object3D[][] = [], show = (hour: number | null) => { setLooksClock(() => SET, () => hour); placeGoing(); scene.updateMatrixWorld(); return made.map((h) => h.map(drawn)); };
  const make = () => { const { root } = clock(['hour', 'minute'], hands, {}); scene.add(root); made.push(['hour', 'minute'].map((role) => root.children.find((c) => c.userData.role === role)!)); };
  try {
    make(); assert.deepEqual(show(null), [[0, 0]]); // no hour known yet: as built
    show(9.25); make(); show(11); make();
    assert.ok(made.flat().every((h) => h.userData.animates === true));
    assert.deepEqual([12, 18, 14.5, 86_399 / 3600, 0].map((h) => { const all = show(h); assert.deepEqual(all[1], all[0]); assert.deepEqual(all[2], all[0]); return all[0]; }), [[0, 0], [180, 0], [75, 180], [359.99, 359.9], [0, 0]]);
  } finally { setLooksClock(() => null); }
});
