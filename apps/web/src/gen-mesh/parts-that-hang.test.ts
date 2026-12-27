// #11071: nothing in the library is drawn hanging in the air. Every kind, in every state it is drawn in, by the triangles
// the page draws: its entry's shape, and the page's own library drawing where it has one, for the page draws that one first
// (stream-scene.ts `placedDef`). A gap that belongs there is named below with its reason; a kind that is mended leaves the list.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { kitArgs } from '@souls/generators';
import type { KitShape } from '@souls/generators';
// @ts-ignore -- a plain script of tools/, with no types
import { defOf, framesOf } from '../../../../tools/entry/look.mjs';
import { coreLibrary } from '@souls/world-compiler';
import { placedDef } from '../v2-engine/source/stream-scene.ts';
import { hanging } from './parts-that-hang.ts';

const BELONGS: Record<string, string> = {
  'rides/cable_car.json': 'its towers, cable and upper station follow the hill the ride is laid on, and stand on it there; here the ground is flat',
  'celebration/toast.json': 'the cork flies from the bottle as it is opened',
};
/** Library drawings with a part in the air that are not mended yet, and one this measure takes for that. A name leaves the list
 *  with its mend; none is added. */
const LIBRARY_LATER: Record<string, string> = {
  'construction/generator.json': 'the engine, its panel and the exhaust stand clear of the frame',
  'doors/door.json': 'no fault: the page fastens the lock to the leaf (kit.mesh.ts), and here each part is measured by itself',
  'furniture/picnic_table.json': 'its legs lean the wrong way; turning them moves what the table blocks',
  'lids/recycling_bins.json': 'the open lids stand 45 mm behind the bins',
  'locks/street_cabinet.json': 'the inside stands clear of the walls',
  'plants/flower_bed.json': 'four blossoms stand beside their stems',
  'rest/hammock.json': 'the ropes end short of the cloth; mending them moves what the hammock blocks',
  'scenery/buffer_stop.json': 'the rails and the lamp stand clear of the block',
  'scenery/debris_pile.json': 'two bricks and a plank lie above the heap',
  'scenery/dome_roof.json': 'four windows stand off the dome',
  'scenery/drinks_fridge.json': 'the door handle stands 4 cm off the door',
  'scenery/family_car.json': 'bumpers, lamps and the open door stand clear of the body',
  'scenery/sandwich_board.json': 'a line of chalk stands off each board',
  'seating/theatre_seats.json': 'the seats stand 3.5 cm above their rail',
  'signage/chalkboard.json': 'the chalk tray hangs under the board',
  'storage/lockers.json': 'the door handle stands 4 cm off the door',
};
const KINDS = fileURLToPath(new URL('../../../../content/kinds/', import.meta.url));
const entry = (file: string): unknown => JSON.parse(readFileSync(KINDS + file, 'utf8'));

test('every kind of the library is one the page draws, with no part in the air in any of its states', () => {
  const found: Record<string, string> = {}, refused: string[] = []; let drawn = 0;
  for (const file of (readdirSync(KINDS, { recursive: true }) as string[]).filter((f) => f.endsWith('.json')).sort()) {
    const e = entry(file), def = defOf(e); if (!def) continue; drawn++;
    const taken = kitArgs.safeParse(def.make.args); if (!taken.success) refused.push(`${file}, ${taken.error.issues[0].path.join('.')}: ${taken.error.issues[0].message}`);
    for (const { label, state } of framesOf(e)) {
      const [h] = hanging(def.make.args, state, def); if (!h || found[file]) continue;
      const names = h.parts.map((i) => { const s = def.make.args.shapes[i]; return `${i} (${s.kind}${s.tint ? ' ' + s.tint : ''})`; });
      found[file] = `${label}: shapes ${names.join(', ')} hang ${Math.round(h.above * 1000)} mm up, ${Math.round(h.gap * 1000)} mm from what stands`;
    }
  }
  assert.ok(drawn > 400, `${drawn} kinds drawn`);
  assert.deepEqual(refused, [], 'the page takes no such drawing, and shows nothing');
  const unnamed = Object.entries(found).filter(([f]) => !BELONGS[f]).map(([f, why]) => `${f}, ${why}`);
  assert.deepEqual(unnamed, [], 'let the part reach what it is fixed to; when the gap belongs there, name it above with its reason');
  assert.deepEqual(Object.keys(BELONGS).filter((f) => !found[f]), [], 'nothing hangs here any more: take the name off the list');
});

test('what the page draws from its own library has no part in the air either', () => {
  const found: Record<string, string> = {}, refused: string[] = []; let drawn = 0;
  for (const file of (readdirSync(KINDS, { recursive: true }) as string[]).filter((f) => f.endsWith('.json')).sort()) {
    const e = entry(file) as { kind: string }, newest = placedDef(e.kind);
    // every version of it: a world that has things of an older one goes on drawing by that one
    for (const def of coreLibrary().all().filter((d) => d.name === newest?.name)) {
      const args = (def.make as { args?: { shapes?: KitShape[] } }).args;
      if (!args?.shapes) continue; drawn++;
      const taken = kitArgs.safeParse(args); if (!taken.success) refused.push(`${file}, ${taken.error.issues[0].path.join('.')}: ${taken.error.issues[0].message}`);
      // the states its entry is drawn in, and the library drawing's own switches, each way
      const own = Object.entries((def.state ?? {}) as Record<string, { type?: string }>).filter(([, f]) => f.type === 'bool');
      const frames = [...framesOf(e), ...own.flatMap(([k]) => [true, false].map((v) => ({ label: `${k}=${v}`, state: { [k]: v } })))] as { label: string; state: Record<string, unknown> }[];
      for (const { label, state } of frames) {
        const [h] = hanging({ ...args, shapes: args.shapes }, state, def as never); if (!h || found[file]) continue;
        const names = h.parts.map((i) => { const s = args.shapes![i]; return `${i} (${s.kind}${s.tint ? ' ' + s.tint : ''})`; });
        found[file] = `${def.ref}, ${label}: shapes ${names.join(', ')} hang ${Math.round(h.above * 1000)} mm up, ${Math.round(h.gap * 1000)} mm from what stands`;
      }
    }
  }
  assert.ok(drawn > 190, `${drawn} drawings of the library looked at`);
  assert.deepEqual(refused, [], 'the page takes no such drawing, and shows nothing');
  const unnamed = Object.entries(found).filter(([f]) => !LIBRARY_LATER[f]).map(([f, why]) => `${f}, ${why}`);
  assert.deepEqual(unnamed, [], 'the page draws the library\'s parts, not the entry\'s: mend core-kit too (authoring/as-entry.mjs)');
  assert.deepEqual(Object.keys(LIBRARY_LATER).filter((f) => !found[f]), [], 'nothing hangs here any more: take the name off the list');
});

test('it is found when a table loses its legs, a lamp its cord, and not when a thing hangs on a wall', () => {
  const box = (at: number[], size: number[]): KitShape => ({ kind: 'box', at, size }) as unknown as KitShape;
  const top = box([0, 0.72, 0], [1, 0.04, 1]), legs = [-0.4, 0.4].map((x) => box([x, 0.35, 0], [0.05, 0.7, 0.05]));
  const pad = box([0, 0.01, 0], [1, 0.02, 1]);
  assert.deepEqual(hanging({ shapes: [pad, top, ...legs] }), []);
  const [bare] = hanging({ shapes: [pad, top] });
  assert.deepEqual([bare.parts, Math.round(bare.above * 1000), Math.round(bare.gap * 1000)], [[1], 700, 680]);
  assert.deepEqual(hanging({ shapes: [pad, box([0, 1, 0], [0.02, 2, 0.02]), box([0, 1.98, 0.2], [0.02, 0.02, 0.4]), box([0, 1.7, 0.4], [0.1, 0.1, 0.1])] }).map((h) => h.parts), [[3]]);
  assert.deepEqual(hanging({ shapes: [box([0, 1.5, 0], [0.6, 0.4, 0.02]), box([0, 1.28, 0.01], [0.6, 0.05, 0.05])] }), []);
});
