// #10938: the place near a face: in front, past the heads round it, and for the whole shot; or none.
import assert from 'node:assert/strict';
import test from 'node:test';
import { FACE, facePose, facePlaces, hidden, wholePlaces, type FaceAsk, type FaceBody } from './floor-face.ts';

const SEATS: FaceBody[] = [[0, .62, -90], [0, -.62, 90], [-.62, 0, 0], [.62, 0, 180]].map(([x, z, yaw], i) => ({ id: 'abcd'[i]!, p: [x!, 0, z!], yaw: yaw! * Math.PI / 180, sits: true }));
const ask = (on: FaceBody[], was: FaceAsk['was'] = null): FaceAsk => ({ on, others: SEATS, was, took: () => {} });
const off = (eye: readonly number[], b: FaceBody) => { const a = Math.atan2(eye[2]! - b.p[2]!, eye[0]! - b.p[0]!) - b.yaw; return Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) * 180 / Math.PI; };

test('each of four round a table: from in front, its face seen past every other head', () => {
  for (const b of SEATS) { const q = facePlaces(ask([b])); assert.ok(q.length > 3 && off(q[0]!.eye, b) <= 55 && q.every((p) => !hidden(p.eye, b, SEATS))); }
  const d = SEATS[3]!; assert.ok(hidden([-3, 1.9, 0], d, SEATS), 'straight over the one opposite, a little above its head, is no place');
});
test('two who face each other are filmed from one side of the line between them; the same one again from another side', () => {
  const [a, b] = SEATS as [FaceBody, FaceBody], first = facePlaces(ask([a]))[0]!, then = facePlaces(ask([b], { eye: first.eye, id: 'a', p: a.p }))[0]!;
  assert.ok(first.eye[0] * then.eye[0] > 0, `${first.eye} and ${then.eye}`);
  const again = facePlaces(ask([a], { eye: first.eye, id: 'a', p: a.p }))[0]!; assert.ok(first.eye[0] * again.eye[0] < 0);
});
test('the whole of them shows the face of who has it, and of two at least', () => {
  for (const b of SEATS) { const q = wholePlaces(ask([b, ...SEATS.filter((x) => x !== b)]), 16 / 9)[0]!; assert.ok(!hidden(q.eye, b, SEATS) && off(q.eye, b) <= 80); assert.ok(SEATS.filter((x) => off(q.eye, x) <= 80 && !hidden(q.eye, x, SEATS)).length >= 2); }
});
test('what is drawn before the face, or too near the lens, gives another place, or none', () => {
  const b = SEATS[0]!, free = facePose(ask([b]), 16 / 9, () => true, () => Infinity)!, other = facePose(ask([b]), 16 / 9, (e) => e[0] * free.eye[0] < 0, () => Infinity)!;
  assert.ok(free.eye[0] * other.eye[0] < 0); assert.equal(facePose(ask([b]), 16 / 9, () => true, () => .5), null);
  assert.ok(FACE.far.every((d) => d >= 2.5), 'never nearer than a few steps');
});
