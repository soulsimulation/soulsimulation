// The way from the camp to Bombay Beach by car, counted (#10526): a car's outline swept along it both ways, on the middle of
// the road and in each lane, meets no thing, leaves the road nowhere and finds no steep ground. Offline: no world, no network.
import assert from 'node:assert/strict';
import test from 'node:test';
import { boxOf, corners, factsOf, groundOf, inside, into } from './clear.mjs';
import * as L from '../../make/worlds/bombay-beach/layout.mjs';

/** A small open car: its body, the room beside it for who steps off, the tightest circle of its middle; metres. */
const CAR = { long: 3.7, wide: 1.7, clear: 3.1, high: 1.6, turn: 4.5 }, LANE = 1.75;
const ROADS = ['camp-road', 'north-road', 'highway-111', 'town-entry', 'avenue-a'];
const facts = factsOf('mars-bombay-beach'), ground = groundOf(facts.ground);
const solids = facts.things.flatMap((t) => (t.solids ?? []).map((b) => ({ name: t.name ?? t.ref, ...boxOf(t, b, ground) })))
  .filter((b) => { const g = ground(b.x, b.z); return b.y0 - g < CAR.high && b.y1 - g > 0.1; });
const paved = facts.things.filter((t) => ROADS.includes(t.name)).flatMap((t) => t.floors.map((f) => f.polygon.map(([x, z]) => [x / 1000, z / 1000])));
const middle = L.CAR_WAY.map(([x, z]) => [x, z]);
/** The car every quarter of a metre along a line, turned the way it goes; sharp corners on its tightest circle. */
function* drive(line) {
  const way = L.rounded(line, CAR.turn);
  for (let i = 1; i < way.length; i++) {
    const [a, b] = [way[i - 1], way[i]], l = Math.hypot(b[0] - a[0], b[1] - a[1]), n = Math.ceil(l / 0.25);
    for (let k = 0; k < n; k++) yield { x: a[0] + ((b[0] - a[0]) * k) / n, z: a[1] + ((b[1] - a[1]) * k) / n, a: Math.atan2(b[0] - a[0], b[1] - a[1]), hx: CAR.wide / 2, hz: CAR.long / 2 };
  }
}
const back = middle.toReversed(), WAYS = { 'on the middle': middle, 'to town in its lane': L.right(middle, LANE), 'to the camp in its lane': L.right(back, LANE), 'to town in the other lane': L.right(middle, -LANE) };

test('the ways are as wide as they say, and the whole is about 3 km', () => {
  for (const name of ROADS) { const t = facts.things.find((q) => q.name === name); assert.ok(t.shape.width >= 7000, `${name}: ${t.shape.width} mm`); }
  const long = middle.slice(1).reduce((s, p, i) => s + Math.hypot(p[0] - middle[i][0], p[1] - middle[i][1]), 0);
  assert.ok(long > 2800 && long < 3100, `${long} m`);
  assert.equal(paved.length, ROADS.length);
});
for (const [name, line] of Object.entries(WAYS)) test(`${name}: nothing stands in the way, the road is under it, the ground is level`, () => {
  let was = null, seen = 0;
  for (const car of drive(line)) {
    seen++;
    const at = `at ${car.x.toFixed(1)}, ${car.z.toFixed(1)}`, room = { ...car, hx: CAR.clear / 2 };
    for (const b of solids) if (Math.abs(b.x - car.x) < 30 && Math.abs(b.z - car.z) < 30) assert.equal(into(room, b), 0, `${b.name} ${at}`);
    for (const [x, z] of corners(car)) assert.ok(paved.some((p) => inside(p, x, z)), `off the road ${at}`);
    const y = corners(car).map(([x, z]) => ground(x, z)), g = ground(car.x, car.z);
    assert.ok(Math.max(...y) - Math.min(...y) <= CAR.wide / 6, `steep ${at}`);
    assert.ok(was === null || Math.abs(g - was) < 0.1, `a step ${at}`);
    was = g;
  }
  assert.ok(seen > 11000, `${seen} places`);
});
// Every paved way of the town and the highway, both ways: a car in the middle of its own half, and beside each edge the room to get out.
const [[west, north], [east, south]] = L.TOWN_BOX, KERB = 1.6;
const STREETS = [['highway-111', L.HIGHWAY, L.WIDTH.highway], ['town-entry', L.ENTRY, L.WIDTH.street], ...L.AVENUES.map(([id]) => [`avenue-${id}`, [[L.avenueX(id), north], [L.avenueX(id), south]], L.WIDTH.street]),
  ...L.STREETS.map(([id]) => [`street-${id}`, [[west, L.streetZ(id)], [east, L.streetZ(id)]], L.WIDTH.street])];
/** What stands in a strip beside a line, a metre at a time: `off` to its right, `hx` to either side of that. */
function* met(line, off, hx, hz) {
  const l = L.right(line, off);
  for (let i = 1; i < l.length; i++) {
    const [a, b] = [l[i - 1], l[i]], d = Math.hypot(b[0] - a[0], b[1] - a[1]);
    for (let t = 1; t < d - 1; t++) { const at = { x: a[0] + ((b[0] - a[0]) * t) / d, z: a[1] + ((b[1] - a[1]) * t) / d, a: Math.atan2(b[0] - a[0], b[1] - a[1]), hx, hz }; for (const s of solids) if (Math.abs(s.x - at.x) < 30 && Math.abs(s.z - at.z) < 30 && into(at, s) > 0) yield `${s.name} at ${s.x.toFixed(1)}, ${s.z.toFixed(1)}`; }
  }
}
test('on every street, avenue and the highway both halves are free for a car, and so is the ground beside both edges', () => {
  for (const [name, line, wide] of STREETS) {
    const t = facts.things.find((q) => q.name === name); assert.ok(t && t.shape.width === wide * 1000, `${name}: ${t?.shape.width} mm`);
    for (const way of [line, line.toReversed()]) {
      assert.deepEqual([...new Set(met(way, wide / 4, CAR.wide / 2 + 0.15, CAR.long / 2))], [], `${name}: in the lane`);
      assert.deepEqual([...new Set(met(way, wide / 2 + KERB / 2, KERB / 2, 0.5))], [], `${name}: beside the edge`);
    }
  }
  assert.ok([...met(STREETS.find(([id]) => id === 'avenue-b')[1], 7, 3, 0.5)].length > 20, 'it sees the fences farther off');
});
test('the tyre ring, which has no solid parts, lies clear of it', () => {
  const { at: [cx, cz], rx, rz, yaw } = L.RING, c = Math.cos(yaw), s = Math.sin(yaw);
  const ring = Array.from({ length: 360 }, (_, i) => { const w = (i * Math.PI) / 180, u = rx * Math.cos(w), v = rz * Math.sin(w); return [cx + u * c + v * s, cz - u * s + v * c]; });
  let near = Infinity;
  for (const car of drive(middle)) for (const [x, z] of ring) near = Math.min(near, Math.hypot(x - car.x, z - car.z));
  assert.ok(near > 15, `${near.toFixed(1)} m: tyres lie up to 12 m outside the ring`);
});
test('it sees a thing that is put on the road, and a road that is not there', () => {
  const post = { x: -300, z: -412.3, hx: 0.1, hz: 0.1, a: 0 };
  assert.ok([...drive(middle)].some((car) => into(car, post) > 0));
  assert.ok(![[-300, -300]].some(([x, z]) => paved.some((p) => inside(p, x, z))));
});
