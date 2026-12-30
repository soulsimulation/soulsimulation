// #11661: what a world draws of a ride and what its entry says (its seats, its stops, its way) are in the same place. A
// world keeps the drawing it was made with; its entry's own look is the library's.
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {defOf} from './look.mjs';

const root = new URL('../../', import.meta.url), read = p => JSON.parse(readFileSync(new URL(p, root), 'utf8'));
const shapesOf = def => (def?.make?.args ?? def?.args)?.shapes ?? [];
/** The points a shape is drawn at, metres: its middle, or its path's. */
const points = s => s.path ?? (s.at ? [s.at] : []);

test('#11661: Eden draws each ride where its entry has it', () => {
  const template = read('worlds/templates/eden-2026.json'), rows = read('content/worlds/eden/map.json').rows;
  const own = new Map(template.batches.flatMap(b => b.ops).filter(o => o.def?.name).map(o => [o.def.name, o.def]));
  let seen = 0;
  for (const file of readdirSync(new URL('content/kinds/rides/', root)).filter(f => f.endsWith('.json'))) {
    const entry = read(`content/kinds/rides/${file}`), at = shapesOf(defOf(entry)).flatMap(points);
    for (const row of rows.filter(r => r.entry === entry.kind)) {
      const drawn = shapesOf(own.get(row.def.split('@')[0])).flatMap(points);
      if (!drawn.length || !at.length) continue; // drawn by the library's own look
      seen++;
      // No part of the library's is farther than 7 m from one drawn there: Eden's cable car has its cabins in the station,
      // the library's before its door, where they are boarded.
      const far = Math.max(...at.map(p => Math.min(...drawn.map(q => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2])))));
      assert.ok(far <= 7, `${row.def}: ${entry.kind} has a part ${far.toFixed(1)} m from anything drawn there`);
    }
  }
  assert.ok(seen >= 3, 'its cable car, its wheel and its balloon');
});
