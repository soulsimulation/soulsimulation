// The approach to Eden Gardens between the last house and the greenhouse.
// Measure the opening from the baked solids, including both banner posts and the cloth above them.
import assert from 'node:assert/strict';
import test from 'node:test';
import { boxOf, factsOf, groundOf, into } from './clear.mjs';

const facts = factsOf('eden-2026'), ground = groundOf(facts.ground);
const rows = new Map(facts.things.map((r) => [r.name, r]));
const solids = facts.things.flatMap((thing) => (thing.solids ?? []).map((part) => ({ thing, ...boxOf(thing, part, ground) })));
const low = solids.filter((b) => !b.thing.door?.open && b.y0 < 1.8 && b.y1 > 0.1 && Math.abs(b.x - 61) < 10 + b.hx + b.hz && Math.abs(b.z - 35) < 6 + b.hx + b.hz);
const clear = (box, obstacles = low) => !obstacles.some((b) => into(box, b) > 1e-6);

// Find a straight strip of ground of this width anywhere in the opening. A particular route or decoration is not required.
function through(west, east, width, obstacles = low) {
  for (let x = west + width / 2; x <= east - width / 2 + 1e-6; x += 0.025) {
    if (clear({ x, z: 35, hx: width / 2, hz: 5, a: 0 }, obstacles)) return true;
  }
  return false;
}

test('the gardens have room for a small car and its riders between the house and greenhouse', () => {
  assert.ok(rows.has('eden-house-4') && rows.has('eden-greenhouse'));
  // As in car-way.test.mjs, 3.10 m includes the stands either side of the 1.70 m car.
  assert.ok(through(60, 63.8, 3.1), 'no straight passage to the garden lane');
  const post = { x: 62, z: 36, hx: 0.05, hz: 0.05, a: 0 };
  assert.equal(through(60, 63.8, 3.1, [...low, post]), false);
});

test('walkers can keep to either side of the approach and reach both doors from the garden lane', () => {
  assert.ok(through(60, 61.35, 0.7));
  assert.ok(through(62.45, 63.8, 0.7));
  for (const [name, lane] of [['eden-house-4', 38], ['eden-greenhouse', 38.7]]) {
    const t = rows.get(name), door = t.openings.find((d) => d.exterior && d.id === 'front-door');
    assert.equal(t.world[3], 0);
    const x = (t.world[0] + door.at[0]) / 1000, z = (t.world[2] + door.at[1]) / 1000;
    assert.ok(lane > z && clear({ x, z: (lane + z) / 2, hx: 0.35, hz: (lane - z) / 2, a: 0 }), name);
  }
});

test('street banners stand clear of other things at every height', () => {
  const banners = solids.filter((b) => b.thing.entry === 'eden:banner');
  assert.ok(banners.some((b) => b.y0 > 2));
  for (const a of banners) for (const b of solids) {
    if (a.thing === b.thing || a.y1 <= b.y0 || b.y1 <= a.y0 || Math.abs(a.x - b.x) > a.hx + a.hz + b.hx + b.hz) continue;
    assert.ok(into(a, b) < 1e-6, `${a.thing.name} meets ${b.thing.name}`);
  }
});
