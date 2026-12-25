// The pier of Bombay Beach is walked onto from the sand (#10526). A thing drawn by a path has no point of its own that the walk
// check could go to, so its deck is judged here: at its landward end it lies a step or less above the ground, and it goes on
// over the water, clear of it. Offline: no world, no network.
import assert from 'node:assert/strict';
import test from 'node:test';
import { factsOf, groundOf } from './clear.mjs';
import * as L from '../worlds/bombay-beach/layout.mjs';
import { KINDS } from '../worlds/bombay-beach/kinds.mjs';

/** What a walker takes without a tread, metres (the engine's STEP). */
const STEP = 0.22;
const facts = factsOf('mars-bombay-beach'), ground = groundOf(facts.ground), pier = facts.things.find((t) => t.name === 'the-pier');
const decks = pier.floors.map((f) => { const p = f.polygon.map(([x, z]) => [x / 1000, z / 1000]); return { up: f.y / 1000, abs: f.abs, x: p.reduce((s, q) => s + q[0], 0) / p.length, z: p.reduce((s, q) => s + q[1], 0) / p.length }; });

test('the pier is one level deck, and somebody on the beach steps onto its first metres', () => {
  assert.ok(decks.length > 20 && decks.every((d) => d.abs && d.up === decks[0].up), JSON.stringify(decks.slice(0, 3)));
  const land = decks.filter((d) => d.z < L.PIER.from[1] + 10);
  assert.ok(land.length >= 3);
  for (const d of land) { const up = d.up - ground(d.x, d.z); assert.ok(up > 0.02 && up <= STEP, `${up.toFixed(2)} m above the ground at ${d.x.toFixed(1)}, ${d.z.toFixed(1)}`); }
});
test('it lies clear of the water and reaches out over it', () => {
  assert.ok(decks[0].up >= L.SEA_LEVEL + 0.4, `${decks[0].up} m over water at ${L.SEA_LEVEL} m`);
  assert.ok(decks.filter((d) => d.z > L.shoreZ(d.x)).length > decks.length / 2);
});
test('the swing in the sea: its four legs stand in the water and in the bed, its seats hang 0.3 m or more above the water', () => {
  const t = facts.things.find((q) => q.name === 'swing-in-the-sea'), [x, y, z, turn] = t.world.map((v) => v / 1000), a = (turn * Math.PI) / 180, shapes = KINDS.find((k) => k.name === 'sea-swing').make.args.shapes;
  const legs = shapes.filter((s) => s.pitch), seats = shapes.filter((s) => s.tint === 'seat');
  assert.deepEqual([legs.length, seats.length], [4, 2]);
  for (const l of legs) { const u = l.at[0], v = l.at[2] - (l.h / 2) * Math.sin(l.pitch), gx = x + u * Math.cos(a) + v * Math.sin(a), gz = z - u * Math.sin(a) + v * Math.cos(a), bed = ground(gx, gz), foot = y + l.at[1] - (l.h / 2) * Math.cos(l.pitch);
    assert.ok(foot <= bed && L.SEA_LEVEL - bed > 0.15, `foot ${foot.toFixed(2)}, bed ${bed.toFixed(2)}, water ${L.SEA_LEVEL}`); }
  for (const s of seats) { const over = y + s.at[1] - s.size[1] / 2 - L.SEA_LEVEL; assert.ok(over >= 0.3, `${over.toFixed(2)} m`); }
});
