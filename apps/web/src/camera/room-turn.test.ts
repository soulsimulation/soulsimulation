// #11164: Broadcast in a room turns to a Soul that settles near the camera, once, and to nobody's cost (room-turn.ts).
import test from 'node:test';
import assert from 'node:assert/strict';
import { cutOffIn, RoomTurn, TURN, turnFor, type RoomBody } from './room-turn.ts';

// the filmed hall: one Soul on a bench across the room, the camera's; another at the piano, 1.4 m from the lens, at the edge
const view = { eye: [78.28, 1.65, -3.72], look: [74.7, 1.39, -7.4], fov: 46.3, aspect: 16 / 9 };
const bench: RoomBody = { id: 'bench', p: [74.35, 0.1, -7], yaw: 0, sits: true }, piano: RoomBody = { id: 'piano', p: [77.74, 0.1, -5.06], yaw: 0, sits: false };
const pitch = (l: readonly number[], e = view.eye) => Math.atan2(l[1] - e[1], Math.hypot(l[0] - e[0], l[2] - e[2])) * 180 / Math.PI;
const between = (a: readonly number[], b: readonly number[], e = view.eye) => { const u = a.map((x, i) => x - e[i]), w = b.map((x, i) => x - e[i]); return Math.acos(Math.min(1, u.reduce((s, x, i) => s + x * w[i], 0) / Math.hypot(...u) / Math.hypot(...w))) * 180 / Math.PI; };
/** Plays `seconds` of the shot at `fps` pictures a second: where the picture looked, picture by picture. */
function play(turn: RoomTurn, seconds: number, who: (t: number) => RoomBody[], fps = 30, v = view, lead: (t: number) => string = () => 'bench', sees = () => true) {
  const looks: [number, number, number][] = [];
  for (let i = 0; i <= seconds * fps; i++) looks.push(turn.look(i / fps, v, i === 0, lead(i / fps), who(i / fps), sees));
  return looks;
}
const walksIn = (t: number): RoomBody => ({ ...piano, p: [piano.p[0], 0.1, piano.p[2] - Math.max(0, 5 - t)] });

test('a Soul that sits down near the camera is turned to: one soft move of 1 to 2 s, begun when it has settled, then still', () => {
  for (const fps of [10, 30, 60]) {
    const turn = new RoomTurn(), looks = play(turn, 40, (t) => [bench, walksIn(t)], fps), step = looks.slice(1).map((l, i) => between(l, looks[i]) * fps);
    const from = step.findIndex((s) => s > 0.05) / fps, till = (step.length - [...step].reverse().findIndex((s) => s > 0.5)) / fps;
    assert.ok(from > 6.2 && from < 7.2, `begins at ${from}`); assert.ok(till - from >= 1 && till - from <= 2.4, `takes ${till - from}`);
    assert.equal(turn.turns, 1); assert.ok(Math.max(...step.slice(Math.ceil((till + 2) * fps))) < 0.01, 'still afterwards');
    const v = { ...view, look: looks.at(-1)! }; assert.equal(cutOffIn(view, piano), true); assert.equal(cutOffIn(v, piano), false); assert.equal(cutOffIn(v, bench), false);
    assert.ok(pitch(v.look) >= -TURN.down - 1e-6, `looks ${pitch(v.look)} down`); assert.ok(between(v.look, view.look) < 20);
  }
});
test('who stands before the seat for a second first is turned to where it sits, not where it stood', () => {
  const turn = new RoomTurn(), looks = play(turn, 30, (t) => [bench, t < 5 ? walksIn(t - 1) : t < 6.2 ? { ...piano, p: [76.81, 0.1, -4.84] } : piano]);
  assert.equal(turn.turns, 1); assert.equal(cutOffIn({ ...view, look: looks.at(-1)! }, piano), false);
  // (one who stood longer, and was turned to there: the turn to its seat comes when the next one may)
  const slow = new RoomTurn(), then = play(slow, 30, (t) => [bench, t < 5 ? walksIn(t - 1) : t < 8 ? { ...piano, p: [76.81, 0.1, -4.84] } : piano]);
  assert.ok(slow.turns <= 2); assert.equal(cutOffIn({ ...view, look: then.at(-1)! }, piano), false);
});
test('nobody who was in the picture falls out: with a Soul at the other edge the picture stays', () => {
  const other: RoomBody = { id: 'other', p: [73.2, 0.1, -4.9], yaw: 0, sits: false }, turn = new RoomTurn();
  assert.equal(cutOffIn(view, other), false); assert.equal(turnFor(view, piano, [bench, other]), null);
  const looks = play(turn, 20, (t) => [bench, other, walksIn(t)]); assert.equal(turn.turns, 0); assert.ok(looks.every((l) => between(l, view.look) < 1e-4));
});
test('no lower than 12 degrees down: one who stands too near for that is left as it is, and so is one behind a wall', () => {
  const close: RoomBody = { ...piano, p: [77.9, 0.1, -4.4] }; let turn = new RoomTurn();
  const looks = play(turn, 12, (t) => [bench, t < 3 ? { ...close, p: [77.9, 0.1, -8] } : close]); assert.ok(looks.every((l) => pitch(l) >= -TURN.down - 1e-6)); assert.equal(turn.turns, 0);
  turn = new RoomTurn(); play(turn, 12, (t) => [bench, walksIn(t)], 30, view, () => 'bench', () => false); assert.equal(turn.turns, 0);
});
test('no hunting: one who passes, or shifts to and fro, or gets up and sits again is not followed about', () => {
  let turn = new RoomTurn(); play(turn, 30, (t) => [bench, { ...piano, p: [77.74, 0.1, -8 + t * 0.4] }]); assert.equal(turn.turns, 0, 'walks past');
  turn = new RoomTurn(); play(turn, 60, (t) => [bench, { ...piano, p: [77.74 + 0.3 * Math.sin(t * 3), 0.1, -5.06] }]); assert.equal(turn.turns, 0, 'shifts about');
  turn = new RoomTurn(); play(turn, 60, (t) => [bench, t < 5 || t % 6 < 2 ? { ...piano, p: [77.74, 0.1, -8] } : piano]); assert.ok(turn.turns <= 1, `sits again: ${turn.turns}`);
});
test('a shot that opens on it opens so, without a move; a new Soul or a camera that leaves the room gets the shot’s own look back, softly', () => {
  let turn = new RoomTurn(); play(turn, 3, () => [bench, piano], 30, view, () => 'bench', () => false); const cut = turn.look(3.1, view, true, 'bench', [bench, piano], () => true);
  assert.equal(turn.turns, 0); assert.equal(cutOffIn({ ...view, look: cut }, piano), false);
  for (const gone of [false, true]) {
    turn = new RoomTurn(); const looks = play(turn, 30, (t) => t > 15 && gone ? [] : [bench, walksIn(Math.min(t, 15))], 30, view, (t) => t > 15 && !gone ? 'piano' : 'bench');
    assert.ok(Math.max(...looks.slice(1).map((l, i) => between(l, looks[i]))) < 1, 'no jump'); if (gone) assert.ok(between(looks.at(-1)!, view.look) < 0.1);
  }
});
