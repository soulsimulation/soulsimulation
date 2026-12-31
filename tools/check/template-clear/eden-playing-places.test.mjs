// Project each authored player position into the baked map. A successful team
// assignment can otherwise leave a player standing in water.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { factsOf, groundOf, inside } from './clear.mjs';

const { things, ground, places } = factsOf('eden-2026');
const height = groundOf(ground);
const waters = things.filter(t => t.water?.area);
const entries = new Map(['play/petanque_piste', 'play/tennis_court', 'play/volleyball_net', 'field/football_pitch'].map(path => {
  const entry = JSON.parse(readFileSync(new URL('../../../content/kinds/' + path + '.json', import.meta.url)));
  return [entry.kind, entry];
}));

function position(thing, entry, [u, , v]) {
  if (thing.worldShape) {
    const [width, , depth] = entry.geometry.bounds_mm;
    const xs = thing.shape.area.map(p => p[0]), zs = thing.shape.area.map(p => p[1]);
    const w = Math.max(...xs) - Math.min(...xs), d = Math.max(...zs) - Math.min(...zs);
    const turned = w !== d && (width >= depth) !== (w > d);
    return [Math.min(...xs) + w * (.5 + (turned ? v / depth : u / width)),
            Math.min(...zs) + d * (.5 + (turned ? -u / width : v / depth))];
  }
  const [x, , z, yaw] = thing.world, a = yaw * Math.PI / 180000;
  const s = (thing.scale_ppm ?? 1e6) / 1e6;
  return [x + s * (u * Math.cos(a) + v * Math.sin(a)), z + s * (v * Math.cos(a) - u * Math.sin(a))];
}

test('outdoor court positions have dry footing', () => {
  const wet = [], checked = new Set();
  for (const t of things) {
    const entry = entries.get(t.entry);
    if (!entry) continue;
    const seats = Object.entries(entry.slots ?? {}).filter(([, s]) => s.admits === 'body');
    const stands = Object.entries(entry.points ?? {}).filter(([, p]) => p.role === 'stand');
    for (const [key, point] of [...seats, ...stands]) {
      const [x, z] = position(t, entry, point.at_mm);
      assert.ok(Number.isFinite(x) && Number.isFinite(z));
      checked.add(t.name);
      for (const { name, water } of waters) {
        if (inside(water.area, x, z) && height(x / 1000, z / 1000) * 1000 < water.level) wet.push([t.name, key, name]);
      }
    }
  }
  for (const name of ['sports-tennis-1', 'sports-tennis-2', 'park-volleyball-court', 'park-petanque-piste']) assert.ok(checked.has(name), name);
  assert.deepEqual(wet, []);
});

test('the park piste and all six player slots belong to the park', () => {
  const t = things.find(t => t.name === 'park-petanque-piste');
  const park = places.find(p => p.name === 'place-region-park').polygon;
  const e = entries.get(t.entry);
  const seats = Object.values(e.slots).filter(s => s.admits === 'body');
  assert.equal(seats.length, 6);
  for (const at of [[0, 0, 0], ...seats.map(s => s.at_mm)]) assert.ok(inside(park, ...position(t, e, at)));
});
