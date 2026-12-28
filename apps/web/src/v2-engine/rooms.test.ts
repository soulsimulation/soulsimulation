// #11663: a creator's look at the inside of a house: which rooms and storeys there are, what stands in them, and where the camera goes.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { installCapture, type CaptureNode, type CapturePage } from './capture.ts';
import { aboveAim, counted, drawnStoreys, insideAim, insideOf, roomsOf, storeysOf, within, type InsideAim, type RoomPage } from './rooms.ts';

type P2 = [number, number];
const Q = 2 ** 30, still: [number, number, number, number] = [Q, 0, 0, 0], quarter: [number, number, number, number] = [Math.round(Q * Math.SQRT1_2), 0, Math.round(Q * Math.SQRT1_2), 0];
const n = (id: string, kind: string, parent: string | null, at: [number, number, number], more: object = {}): CaptureNode => ({ id, kind, parent, pos: [at[0] * 1e6, at[1] * 1e6, at[2] * 1e6], rot: still, ...more }) as CaptureNode;
const mm = (ring: P2[]) => ring.map(([x, z]) => [x * 1000, z * 1000]);
const box = (w: number, d: number): P2[] => [[-w / 2, -d / 2], [w / 2, -d / 2], [w / 2, d / 2], [-w / 2, d / 2]];
const ELL: P2[] = [[-4, -4], [4, -4], [4, 0], [0, 0], [0, 4], [-4, 4]], ROUND: P2[] = Array.from({ length: 24 }, (_, i) => [3 * Math.cos((i * Math.PI) / 12), 3 * Math.sin((i * Math.PI) / 12)]);
/** A house at (20, -10), turned a quarter: an L of one room and a bedroom beside it, and one room upstairs. */
const HOUSE = [
  n('w.1', 'souls:world', null, [0, 0, 0]), n('w.2', 'eden:ground@ab', 'w.1', [0, 0, 0]),
  n('w.3', 'eden:cottage@cd', 'w.2', [20, 1, -10], { rot: quarter, placeName: 'mill-house' }),
  n('w.4', 'eden:floor', 'w.3', [0, 0, 0]), n('w.5', 'eden:floor', 'w.3', [0, 2.9, 0]),
  n('w.6', 'eden:room', 'w.4', [0, 0.1, 0], { name: 'living', outline: mm(ELL), doorways: [[4000, -2000, 0, 900, 2100]] }),
  n('w.7', 'eden:room', 'w.4', [6, 0.1, -2], { name: 'bedroom', outline: mm(box(4, 4)) }),
  n('w.8', 'eden:room', 'w.5', [0, 0.1, 0], { name: 'attic', outline: mm(box(8, 8)) }),
  n('w.9', 'eden:table', 'w.6', [-2, 0, 2]), n('w.10', 'eden:chair', 'w.6', [-2, 0, 3]), n('w.11', 'eden:chair', 'w.6', [-3, 0, 2]),
  n('w.12', 'eden:bed', 'w.2', [18, 1.1, -16]), // put on the ground, and stands in the bedroom
  n('w.13', 'eden:lamp', 'w.8', [0, 0, 0]), n('w.14', 'eden:tree', 'w.2', [40, 0, 0]), n('w.15', 'eden:place', 'w.2', [20, 1, -10], { name: 'corner' }),
];
const nodes = (list = HOUSE) => new Map(list.map((x) => [x.id, x]));
const names = (r: { holds: { name: string }[] }) => r.holds.map((h) => h.name).sort();
const seen = (a: InsideAim, aspect: number, p: readonly number[]) => {
  const f = [0, 1, 2].map((k) => a.target[k]! - a.eye[k]!), l = Math.hypot(...f), w = f.map((v) => v / l), r = [-w[2]!, 0, w[0]!], rl = Math.hypot(...r), s = r.map((v) => v / rl), u = [s[1]! * w[2]! - s[2]! * w[1]!, s[2]! * w[0]! - s[0]! * w[2]!, s[0]! * w[1]! - s[1]! * w[0]!];
  const v = [0, 1, 2].map((k) => p[k]! - a.eye[k]!), dot = (x: number[]) => x[0]! * v[0]! + x[1]! * v[1]! + x[2]! * v[2]!, t = Math.tan((a.fov * Math.PI) / 360), z = dot(w);
  return z > 0 && Math.abs(dot(s) / z) <= t * aspect && Math.abs(dot(u) / z) <= t;
};

test('a house has its rooms, what stands in each by where it is, and a door on both its sides', () => {
  const rooms = roomsOf(nodes(), 'w.3', [{ name: 'Ada', p: [20, 4, -10] }]), by = (name: string) => rooms.find((r) => r.name === name)!;
  assert.deepEqual(rooms.map((r) => r.name), ['living', 'bedroom', 'attic']);
  assert.deepEqual(names(by('living')), ['chair', 'chair', 'table']);
  assert.deepEqual(names(by('bedroom')), ['bed']);
  assert.deepEqual([names(by('attic')), by('attic').souls], [['lamp'], ['Ada']]);
  assert.deepEqual([by('living').doors.length, by('bedroom').doors.length, by('attic').doors.length], [1, 1, 0]);
  assert.deepEqual(storeysOf(rooms).map((s) => s.rooms.map((r) => r.name)), [['living', 'bedroom'], ['attic']]);
  assert.deepEqual([roomsOf(nodes(), 'w.8').map((r) => r.name), roomsOf(nodes(), 'w.14'), roomsOf(nodes(), 'w.2')], [['attic'], [], []]);
});

test('from above the whole storey is in the picture, cut under the floor over it, for an L and for a round room', () => {
  for (const [ring, aspect] of [[ELL, 1.5], [ROUND, 1.33], [box(12, 3), 1.78]] as [P2[], number][]) {
    const room = { id: 'r', name: 'r', floor: 5, ring, doors: [], holds: [], souls: [] }, a = aboveAim([room], aspect, 7.2);
    assert.ok(Math.abs(a.cut! - 6.85) < 1e-9, 'under the floor over it');
    assert.ok(a.eye[1] > a.cut!, 'the eye is over the cut');
    for (const [x, z] of ring) for (const y of [5, a.cut!]) assert.ok(seen(a, aspect, [x, y, z]), `${[x, y, z]}`);
    const [x0, x1] = [Math.min(...ring.map((p) => p[0])), Math.max(...ring.map((p) => p[0]))];
    assert.ok(Math.hypot(...a.eye.map((v, k) => v - a.target[k]!)) < 4 * (x1 - x0 + 4), 'and not from far off');
  }
  assert.equal(aboveAim([{ id: 'r', name: 'r', floor: 0, ring: ELL, doors: [], holds: [], souls: [] }], 1.5).cut, 2.05);
});

test('from its door: at eye height, inside the room, with all of it in the picture; what cannot be seen is named', () => {
  const rooms = roomsOf(nodes(), 'w.3'), bedroom = rooms[1]!, a = insideAim(bedroom, 1.33, () => true)!;
  assert.equal(a.from, 'door');
  assert.ok(Math.abs(a.aim.eye[1] - bedroom.floor - 1.6) < 1e-9 && within(bedroom.ring, a.aim.eye[0], a.aim.eye[2]));
  assert.ok(Math.hypot(a.aim.eye[0] - bedroom.doors[0]![0], a.aim.eye[2] - bedroom.doors[0]![2]) < 0.3, 'at the door');
  assert.ok(seen(a.aim, 1.33, [18, 1.6, -16]), 'the bed'); assert.deepEqual(a.unseen, []);
  assert.deepEqual(insideAim(bedroom, 1.33, () => false)!.unseen, ['bed'], 'behind something');
  const attic = insideAim(rooms[2]!, 1.33, () => true)!; // no door on record
  assert.ok(attic.from === 'corner' && within(rooms[2]!.ring, attic.aim.eye[0], attic.aim.eye[2]));
  assert.equal(insideAim(rooms[2]!, 1.33, () => false), null, 'never from within a wall');
});

test('a house that is one model: its storeys are read off what is drawn; a statue has none', () => {
  const ring: P2[] = box(6, 6), slabs = [0.1, 0.8, 3, 6]; // a floor, a table's top, a floor, a roof
  const down = () => [...slabs].reverse(), up = (_x: number, y: number) => (slabs.find((s) => s > y && s > 1) ?? Infinity) - y;
  assert.deepEqual(drawnStoreys(ring, down, up).map((s) => [s.floor, +(s.floor + s.room).toFixed(2)]), [[0.1, 3], [3, 6]]);
  assert.deepEqual(drawnStoreys(ring, () => [4], () => Infinity), []);
  const all = nodes([...HOUSE, n('w.20', 'mine:cabin', 'w.2', [50, 0, 0]), n('w.21', 'mine:statue', 'w.2', [60, 0, 0]), n('w.22', 'eden:stove', 'w.2', [51, 0.1, 1])]);
  const page: RoomPage = { aspect: () => 1.5, clear: () => true, hold() {}, drawn: (id) => (id === 'w.20' ? { ring: ring.map(([x, z]) => [x + 50, z]), down, up } : id === 'w.21' ? { ring, down: () => [4], up: () => Infinity } : null) };
  const cabin = insideOf(all, 'w.20', page)!;
  assert.deepEqual(cabin.views.map((v) => [v.shows, v.aim.cut]), [['storey 1 of 2, cut open from above', 0.1 + 2.05], ['storey 2 of 2, cut open from above', 3 + 2.05]]);
  assert.deepEqual(names(cabin.storeys[0]!.rooms[0]!), ['stove']);
  assert.match(insideOf(all, 'w.21', page)!.closed!, /statue is drawn as one solid thing/);
  assert.equal(insideOf(all, 'w.14', page), null, 'a tree has no inside');
});

test('the hook answers a house and a room in words and pictures, and puts the camera at each; a page of its own again for `aim`', async () => {
  const held: (InsideAim | null)[] = [], host: { v2?: { capture: ReturnType<typeof Object> } } = {}, all = nodes();
  const page: CapturePage = { ready: () => true, t: () => 0, nodes: () => all, body: () => null, pin: (eye, target) => ({ eye, target }), rooms: async () => ({ insideOf, counted, page: { aspect: () => 1.5, clear: () => true, drawn: () => null, hold: (a) => { held.push(a); } } }) };
  installCapture(host, page);
  const c = host.v2!.capture as { inside(n: string): Promise<{ room: boolean; closed?: string; views: { shows: string }[]; storeys: { storey: number; rooms: { name: string; holds: object }[] }[] } | null>; view(k: number): boolean; aim(n: string): unknown };
  const house = (await c.inside('mill-house'))!;
  assert.deepEqual([house.room, house.views.map((v) => v.shows)], [false, ['storey 1 of 2, cut open from above', 'storey 2 of 2, cut open from above']]);
  assert.deepEqual(house.storeys.map((s) => [s.storey, s.rooms.map((r) => [r.name, r.holds])]), [[1, [['living', { chair: 2, table: 1 }], ['bedroom', { bed: 1 }]]], [2, [['attic', { lamp: 1 }]]]]);
  assert.deepEqual([c.view(1), c.view(2), held.length, held[1]], [true, false, 2, null], 'none by that number: the camera is let go');
  assert.equal(held[0]!.cut, 1 + 2.9 + 0.1 + 2.05);
  const room = (await c.inside('living'))!;
  assert.deepEqual([room.room, room.views.map((v) => v.shows)], [true, ['cut open from above', 'from its door']]);
  assert.equal(await c.inside('tree 14'), null);
  assert.equal(c.view(0), true); assert.ok(held.at(-1));
  c.aim('mill-house'); assert.equal(held.at(-1), null, '`aim` lets the cut go');
  // its file did not come: said as that, and the house is looked at from outside
  installCapture(host, { ...page, rooms: () => Promise.reject(new Error('404')) });
  const none = (await (host.v2!.capture as typeof c).inside('mill-house'))!;
  assert.deepEqual([none.views, none.closed], [[], 'the page could not load what shows the inside']);
});
