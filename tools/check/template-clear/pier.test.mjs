// The pier of Bombay Beach is walked onto from the sand (#10526). A thing drawn by a path has no point of its own that the walk
// check could go to, so its deck is judged here: at its landward end it lies a step or less above the ground, and it goes on
// over the water, clear of it. Offline: no world, no network.
import assert from 'node:assert/strict';
import test from 'node:test';
import { factsOf, groundOf } from './clear.mjs';
import * as L from '../../make/worlds/bombay-beach/layout.mjs';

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
