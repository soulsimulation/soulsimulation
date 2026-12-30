// #12214: the pool table the page draws (the library's picture, its balls and cues from the kind's own entry): after every
// shot the balls lie differently, on the cloth and never one in another; after the last only the white one is up.
//   node --test packages/world-compiler/src/core-kit/pool-table.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { looks, type LookRow } from '../../../form-rules/src/looks.ts';
import { coreLibrary } from '../library.ts';

type Shape = { kind: string; at: [number, number, number]; r?: number; role?: string };
const args = (coreLibrary().get('core/pool-table@1')!.make as unknown as { args: { shapes: Shape[]; looks_table?: LookRow[] } }).args;
const table = args.looks_table ?? [];
const entry = JSON.parse(readFileSync(join(import.meta.dirname, '../../../../content/kinds/play/pool_table.json'), 'utf8')) as { state: Record<string, { max: number }>; looks: { table: LookRow[] } };
/** Where each ball that is up lies after `shots` shots, m. */
function lie(shots: number): Record<string, [number, number]> {
  const now = looks({ table, state: { shots, cues: 2 } }), out: Record<string, [number, number]> = {};
  args.shapes.filter((s) => s.kind === 'sphere').forEach((s, i) => {
    const p = s.role ? now[s.role] : undefined, by = p?.slide_mm ?? [0, 0, 0];
    if (p?.show !== false) out[`${s.role ?? 'still'}#${i}`] = [s.at[0] + by[0] / 1000, s.at[2] + by[2] / 1000];
  });
  return out;
}
const last = entry.state.shots?.max ?? 5;

test('after every shot the balls lie differently, on the cloth, none in another; after the last only the white one is up', () => {
  const seen = new Set<string>();
  for (let n = 0; n <= last; n++) {
    const balls = Object.values(lie(n)), text = JSON.stringify(lie(n));
    assert.ok(!seen.has(text), `after ${n} shots they lie as before`); seen.add(text);
    for (const [x, z] of balls) assert.ok(Math.abs(x) < 1.06 && Math.abs(z) < 0.52, `after ${n}: a ball off the cloth at ${x}, ${z}`);
    balls.forEach((a, i) => balls.slice(i + 1).forEach((b) => assert.ok(Math.hypot(a[0] - b[0], a[1] - b[1]) > 0.05, `after ${n}: two balls in one place at ${a}`)));
  }
  assert.deepEqual(Object.keys(lie(last)).map((k) => k.split('#')[0]), ['still']);
});

test('the library draws the table by its entry: the same rows, each for a part it has', () => {
  assert.deepEqual(table, entry.looks.table);
  const parts = new Set(args.shapes.map((s) => s.role)); for (const row of table) assert.ok(parts.has(row.part), `${row.part} is no part of the picture`);
});

test('a cue that a player has is gone from the table', () => {
  const on = (cues: number) => Object.entries(looks({ table, state: { shots: 0, cues } })).filter(([part, p]) => table.some((r) => r.part === part && r.field === 'cues') && p.show !== false).length;
  assert.deepEqual([0, 1, 2].map(on), [0, 1, 2]);
});
