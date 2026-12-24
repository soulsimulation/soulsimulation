import test from 'node:test';
import assert from 'node:assert/strict';
import * as L from './bombay-beach/layout.mjs';

const off = (p, a, b) => { const [dx, dz] = [b[0] - a[0], b[1] - a[1]], l2 = dx * dx + dz * dz, t = Math.max(0, Math.min(1, ((p[0] - a[0]) * dx + (p[1] - a[1]) * dz) / l2)); return { d: Math.hypot(a[0] + dx * t - p[0], a[1] + dz * t - p[1]), right: dx * (p[1] - a[1]) - dz * (p[0] - a[0]) > 0 }; };
const nearest = (p, line) => line.slice(1).map((b, i) => off(p, line[i], b)).sort((a, b) => a.d - b.d)[0];

test('the bus round is one closed way, and every stop stands beside it on the door’s side', () => {
  assert.deepEqual(L.BUS_ROUND[0], L.BUS_ROUND.at(-1));
  assert.deepEqual(L.STOPS.map((s) => s.id).sort(), ['beach', 'cafe', 'camp', 'inn']);
  for (const s of L.STOPS) { const n = nearest(s.at, L.BUS_ROUND); assert.ok(Math.abs(n.d - 3.5) < 0.1, `${s.id} ${n.d}`); assert.equal(n.right, L.DOOR === 'right', s.id); }
});
test('no house stands in the bus’s way, on another house, or where the inn and the café are', () => {
  const h = L.houses(); assert.equal(h.length, L.HOUSES);
  for (const a of h) {
    assert.ok(nearest(a.p, L.BUS_ROUND).d > 11, `${a.p}`);
    for (const q of [L.INN.at, L.CAFE.at]) assert.ok(Math.hypot(a.p[0] - q[0], a.p[1] - q[1]) > 25, `${a.p}`);
    for (const b of h) assert.ok(a === b || Math.hypot(a.p[0] - b.p[0], a.p[1] - b.p[1]) > 18, `${a.p} ${b.p}`);
  }
});
test('the camp and the whole town lie inside every size of the world', () => {
  for (const [name, [x0, z0, x1, z1]] of Object.entries(L.STAGES)) for (const [x, z] of [[0, 0], ...L.TOWN_BOX, L.BEACH, L.PIER.to, ...L.BUS_ROUND]) assert.ok(x > x0 + 20 && x < x1 - 20 && z > z0 + 20 && z < z1 - 20, `${name} ${x},${z}`);
});
