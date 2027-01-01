// #12206: a thing thrown from hand to hand is where the hand is drawn, at the moment shown: played through, jumped to, and opened in the middle.
import test from 'node:test'; import assert from 'node:assert/strict'; import { readFileSync } from 'node:fs'; import * as THREE from 'three';
import { applyLook, looksNow, setLooksClock } from './vocab-look.ts';
import { placeThrown } from './thrown.ts';
import { thrownThings } from '../people/thrown-hands.ts';
import { steeringHands } from '../things/recorded-games.ts';
import type { MeshCtx } from './registry.ts';

type P3 = [number, number, number];
const S = 1_000_000, T = 1_798_000_000 * S, TICK = S / 20;
const table = [{ part: 'ball', do: 'throw', field: 'since', range: [500_000, 2_000_000], thrown_by: 'threw', held_by: 'at', lies_mm: { west: [-11500, 30, 0], east: [11500, 30, 0], south: [0, 30, 9900] }, arc_mm: 600 }];
const def = { params: {}, tags: [], components: {}, state: { since: { type: 'number', default: 2_000_000 }, threw: { type: 'enum', values: ['west', 'east', 'south'], default: 'west' }, at: { type: 'enum', values: ['west', 'east', 'south'], default: 'west' } } };
/** A picture of the game in a state, turned and set down somewhere in a scene. */
function game(scene: THREE.Scene, state: Record<string, unknown> = {}, id = 'game-1', at: P3 = [50, 2, -30], turn = 0.7) {
  const root = new THREE.Group(), mark = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()), ball = new THREE.Group(); ball.userData.role = 'ball';
  ball.add(new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial())); root.add(mark, ball); root.position.set(...at); root.rotation.y = turn;
  scene.add(root); built.push(root);
  applyLook(root, { def, params: {}, entity: { id, state }, args: { looks_table: table }, baked: { box: [1, 1, 1] } } as unknown as MeshCtx);
  return { root, ball };
}
const thrown = (threw: string, at: string, set_us = T) => ({ threw, at, since: { value: 0, per_s: S, set_us } });
/** Players at the places' marks, half a metre behind where the thing lies, facing the middle (forward is cos, sin of the yaw in x, z). */
const player = (root: THREE.Object3D, place: 'west' | 'east' | 'south') => {
  root.updateMatrixWorld(); const [x, z, a] = ({ west: [-12, 0, 0], east: [12, 0, Math.PI], south: [0, 10.4, -Math.PI / 2] } as const)[place];
  const p = new THREE.Vector3(x, 0, z).applyMatrix4(root.matrixWorld), f = new THREE.Vector3(Math.cos(a), 0, Math.sin(a)).transformDirection(root.matrixWorld);
  return { p: p.toArray() as P3, yaw: Math.atan2(f.z, f.x) };
};
type Player = ReturnType<typeof player> & { away?: boolean };
/** One picture as the page makes it: the bodies, then what is placed by the moment. Where the ball is, and each hand's target. */
const picture = (ball: THREE.Object3D, us: number, who: Record<string, Player>) => {
  setLooksClock(() => us);
  const hands = Object.fromEntries(Object.entries(who).map(([k, b]) => [k, steeringHands(b.away ? {} : { inSlot: 1 }, us, b.p, b.yaw)]));
  placeThrown(looksNow); return { at: ball.getWorldPosition(new THREE.Vector3()).toArray() as P3, hands };
};
const far = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const built: THREE.Object3D[] = [], clean = () => { setLooksClock(() => null); for (const root of built) root.removeFromParent(); };

test('it leaves the hand of the one who threw it and arrives in the hand of the next, with no jump on the way; nobody else holds one', () => {
  try {
    const scene = new THREE.Scene(), rest = game(scene), who = { west: player(rest.root, 'west'), east: player(rest.root, 'east'), south: player(rest.root, 'south') };
    let was: P3 | undefined, now = rest, high = 0;
    for (let t = -2 * S; t <= 4 * S; t += TICK / 2) {
      if (t === 0) { scene.remove(rest.root); now = game(scene, thrown('west', 'east')); }
      const { at, hands } = picture(now.ball, T + t, who), s = t / S;
      if (was) assert.ok(far(at, was) < (s > 0.4 && s < 2.1 ? 0.55 : 0.12), `at ${s} s it moved ${far(at, was)} m`);
      was = at; high = Math.max(high, at[1] - 2);
      const holder = s < 0.5 ? 'west' : s >= 2 ? 'east' : null;
      if (holder) assert.ok(far(at, hands[holder]!.hands.right) < 0.12, `in the hand of ${holder} at ${s} s: ${far(at, hands[holder]!.hands.right)}`);
      if (s < 1.2) assert.equal(hands.east, null, 'the next waits with empty hands');
      if (s > 1.1) assert.equal(hands.west, null, 'the arm of the one who threw is back');
      assert.equal(hands.south, null, 'the third has nothing to do with it');
    }
    assert.ok(high > 1.5 && high < 2.2, `it rises to ${high} m`);
  } finally { clean(); }
});

test('opened in the middle of a throw, or looked back at, it is where whoever watched all along sees it', () => {
  try {
    const at = [0.3, 0.9, 1.5, 1.95, 2.2, 5].map((s) => T + s * S), scene = new THREE.Scene(), a = game(scene, thrown('south', 'west')), who = { west: player(a.root, 'west'), south: player(a.root, 'south') };
    const seen = new Map<number, P3>(); for (let t = T - S; t <= T + 5 * S; t += TICK) { const { at: p } = picture(a.ball, t, who); if (at.includes(t)) seen.set(t, p); }
    assert.equal(seen.size, at.length);
    for (const t of [...at].reverse()) assert.ok(far(picture(a.ball, t, who).at, seen.get(t)!) < 1e-6, 'back');
    scene.remove(a.root);
    for (const t of at) { const other = new THREE.Scene(), b = game(other, thrown('south', 'west'), 'game-' + t); assert.ok(far(picture(b.ball, t, who).at, seen.get(t)!) < 1e-6, `opened at ${(t - T) / S} s`); other.remove(b.root); }
  } finally { clean(); }
});

test('a picture of another moment that takes the place of the one shown is right from its first picture on: the thing in the hand, and no arm lets go', () => {
  try {
    // a look back goes over two throws, and then over the first again: the pictures of then are made once and kept
    const scene = new THREE.Scene(), first = game(scene), who = { west: player(first.root, 'west'), east: player(first.root, 'east') };
    const kept = new Map([['lies', first]]), there = first.root.position.clone(), turn = first.root.rotation.y; let shown = first, us = T - S;
    const then = (key: string, state: Record<string, unknown>) => { // as the page does it: made, stood in its place, and only then in the scene
      let next = kept.get(key); if (!next) { const loose = new THREE.Group(); next = game(loose as unknown as THREE.Scene, state, 'game-1', [0, 0, 0], 0); kept.set(key, next); next.root.position.copy(there); next.root.rotation.y = turn; }
      shown.root.removeFromParent(); scene.add(next.root); shown = next;
    };
    const frame = (swap?: () => void) => { setLooksClock(() => us); const hands = Object.fromEntries(Object.entries(who).map(([k, b]) => [k, steeringHands({ inSlot: 1 }, us, b.p, b.yaw)])); swap?.(); placeThrown(looksNow); us += TICK / 3; return { at: shown.ball.getWorldPosition(new THREE.Vector3()).toArray() as P3, hands }; };
    for (let i = 0; i < 9; i++) frame();
    const throws: [string, 'west' | 'east', 'west' | 'east', number][] = [['one', 'west', 'east', T], ['two', 'east', 'west', T + 10 * S]];
    for (const round of [1, 2]) for (const [key, from, to, start] of throws) {
      us = start - 2 * TICK; frame(key === 'one' ? () => then('lies', {}) : undefined); us = start - TICK; const before = frame(), hand = before.hands[from]!.hands.right; us = start;
      const now = frame(() => then(key, thrown(from, to, start))), next = frame();
      assert.ok(far(now.at, hand) < 0.12, `throw ${key}, time ${round}: the first picture has it ${far(now.at, hand)} m from the hand`);
      assert.ok(next.hands[from], `throw ${key}, time ${round}: the arm lets go in the second picture`);
      assert.ok(far(next.at, next.hands[from]!.hands.right) < 0.12, 'and the second'); assert.ok(far(next.hands[from]!.hands.right, hand) < 0.1, 'the hand goes on from where it was');
      for (; us < start + 4 * S;) frame();
    }
  } finally { clean(); }
});

test('today\'s picture, hidden for long while one looks back and shown again where it is the same as then: no arm lets go', () => {
  try {
    const scene = new THREE.Scene(), state = thrown('west', 'east'), today = game(scene, state), who = { west: player(today.root, 'west'), east: player(today.root, 'east') };
    today.root.visible = false; const then = game(scene, state); let us = T + 3 * S;
    // as the page does it: the bodies, then the picture of then goes, then the layer shows today's again, then it is placed
    const frame = (swap?: () => void) => { setLooksClock(() => us); const hand = steeringHands({ inSlot: 1 }, us, who.east.p, who.east.yaw); swap?.(); placeThrown(looksNow); us += TICK / 3; return hand; };
    for (let i = 0; i < 400; i++) assert.ok(frame(), `picture ${i}`);
    const hand = frame(() => { scene.remove(then.root); today.root.visible = true; })!, next = frame();
    const at = today.ball.getWorldPosition(new THREE.Vector3()).toArray();
    assert.ok(far(at, hand.hands.right) < 0.12, 'it is in the hand in the picture that changes'); assert.ok(next, 'and the arm holds it in the next');
  } finally { clean(); }
});

test('the page places what is thrown once every picture its frame shows is settled: of then, of today\'s changes, shown or hidden', () => {
  const page = readFileSync(new URL('../world/LiveWorld.tsx', import.meta.url), 'utf8'), placed = page.indexOf('placeThrown(looksNow);');
  assert.equal(page.split('placeThrown(looksNow);').length, 2);
  for (const before of ['entityLayer.pastThings(', 'entityLayer.applyEdge(', 'entityLayer.update(']) { const at = page.lastIndexOf(before); assert.ok(at > 0 && at < placed, before); }
});

test('whoever leaves takes nothing along: it falls and lies on the ground, and the next to come picks it up', () => {
  try {
    const scene = new THREE.Scene(), a = game(scene), west: Player = player(a.root, 'west'), lies = new THREE.Vector3(-11.5, 0.03, 0).applyMatrix4(a.root.matrixWorld).toArray();
    let t = T; const run = (s: number) => { let out = picture(a.ball, t, { west }), most = 0; for (const end = t + s * S; t < end; t += TICK / 2) { const n = picture(a.ball, t, { west }); most = Math.max(most, far(n.at, out.at)); out = n; } return { ...out, most }; };
    assert.ok(run(1).at[1] > 2.8, 'in the hand');
    west.away = true; const gone = run(1); assert.ok(far(gone.at, lies) < 1e-6, 'on the ground'); assert.ok(gone.most < 0.35, `it falls, ${gone.most} m a picture`);
    west.away = false; const up = run(0.3); assert.ok(far(up.at, lies) < 1e-6, 'it lies there until the hand is down'); assert.ok(up.hands.west!.hands.right[1] < 2.1, 'which goes down to it');
    const has = run(1); assert.ok(has.at[1] > 2.8 && far(has.at, has.hands.west!.hands.right) < 0.12, 'and brings it up');
    // the one it goes to leaves while it is in the air: it comes down where they stood
    scene.remove(a.root); const b = game(scene, thrown('west', 'east', t)), east: Player = player(b.root, 'east'), start = t;
    for (; t < start + 4 * S; t += TICK / 2) { east.away = t > start + 1.2 * S; picture(b.ball, t, { west, east }); }
    const down = new THREE.Vector3(11.5, 0.03, 0).applyMatrix4(b.root.matrixWorld).toArray();
    assert.ok(far(picture(b.ball, t, { west, east }).at, down) < 1e-6, 'on the ground at the other place');
  } finally { clean(); }
});

test('somebody who only walks past, a picture that is not in the scene and a table with no throw move nobody\'s hands', () => {
  try {
    const scene = new THREE.Scene(), a = game(scene), west = player(a.root, 'west');
    // the page has the thing before it has its people: they have it in the hand, and pick nothing up
    setLooksClock(() => T); for (let i = 0; i < 9; i++) placeThrown(looksNow);
    assert.ok(steeringHands({ inSlot: 1 }, T, west.p, west.yaw)); assert.equal(steeringHands({}, T, west.p, west.yaw), null); assert.equal(steeringHands({ inSlot: 0 }, T, west.p, west.yaw), null);
    a.root.visible = false; assert.equal(steeringHands({ inSlot: 1 }, T, west.p, west.yaw), null, 'hidden: another moment\'s picture stands in its place');
    a.root.visible = true; scene.remove(a.root); assert.equal(steeringHands({ inSlot: 1 }, T, west.p, west.yaw), null);
    for (let i = 0; i < 400; i++) placeThrown(looksNow); assert.equal(thrownThings.size, 0, 'and it is let go of');
  } finally { clean(); }
});

test('#12300: thrown at a place, the last one goes from where the hand lets go to where the world says it landed; the others stay, and none jumps', () => {
  try {
    const places = { middle: [0, 1730, 160], edge: [-150, 1730, 160] }, row = (i: number) => ({ part: 'd' + i, do: 'throw', field: 'since', range: [0, 300_000], from_mm: [190, 1600, 1760], held_by: 'in' + i, counts: 'n', nth: i, lies_mm: places, arc_mm: 90 });
    const spot = { type: 'enum', values: ['middle', 'edge'], default: 'middle' }, def = { params: {}, tags: [], components: {}, state: { since: { type: 'number', default: 300_000 }, n: { type: 'int', default: 0 }, in1: spot, in2: spot } };
    const scene = new THREE.Scene(), board = (state: Record<string, unknown>) => {
      const root = new THREE.Group(), darts = ['d1', 'd2'].map((role) => { const d = new THREE.Mesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial()); d.userData.role = role; root.add(d); return d; });
      scene.add(root); built.push(root); applyLook(root, { def, params: {}, entity: { id: 'board', state }, args: { looks_table: [row(1), row(2)] }, baked: { box: [1, 1, 1] } } as unknown as MeshCtx); return darts; };
    const [one, two] = board({ n: 2, in1: 'edge', in2: 'middle', since: { value: 0, per_s: S, set_us: T } }), at = (us: number) => { setLooksClock(() => us); placeThrown(looksNow); return two.position.toArray(); };
    assert.ok(far(at(T), [.19, 1.6, 1.76]) < 1e-9, 'it leaves the hand'); let was = at(T);
    for (let us = T; us <= T + S; us += S / 60) { const p = at(us); assert.ok(far(p, was) < .12, 'no jump'); was = p; assert.ok(far(one.position.toArray(), [-.15, 1.73, .16]) < 1e-9, 'the first stays in the board'); }
    assert.ok(far(was, [0, 1.73, .16]) < 1e-9, 'it is where the world says'); const mid = at(T + 150_000); assert.ok(mid[2] > .8 && mid[2] < 1.1, 'looked back at, it is on its way again');
  } finally { clean(); }
});
