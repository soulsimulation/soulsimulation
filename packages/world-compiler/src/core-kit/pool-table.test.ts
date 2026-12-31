// #12214: the pool table the page draws (the library's picture, its balls and cues from the kind's own entry): after every
// shot the balls lie differently, on the cloth and never one in another; after the last only the white one is up. During a
// shot the white one rolls first, the one it strikes from then on, and that is gone only when it is in the pocket.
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
const WHITE = 'slide';
/** Where each ball that is up lies after `shots` shots, m; with `t_us`, so long after the last of them. */
function lie(shots: number, t_us?: number): Record<string, [number, number]> {
  const now = looks({ table, state: { shots, cues: 2 }, ...(t_us === undefined ? {} : { prev: { shots: shots - 1, cues: 2 }, t_us }) }), out: Record<string, [number, number]> = {};
  args.shapes.filter((s) => s.kind === 'sphere').forEach((s, i) => {
    const p = s.role ? now[s.role] : undefined, by = p?.slide_mm ?? [0, 0, 0];
    if (p?.show !== false) out[s.role ?? `still#${i}`] = [s.at[0] + by[0] / 1000, s.at[2] + by[2] / 1000];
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
  assert.deepEqual(Object.keys(lie(last)), [WHITE]);
});

test('during a shot the white ball rolls to the one it strikes, that one rolls from then on, and one that is put down goes at the pocket', () => {
  const apart = (a: [number, number], b: [number, number]) => Math.hypot(a[0] - b[0], a[1] - b[1]);
  const pockets = args.shapes.filter((s) => s.kind === 'cyl' && s.at[1] > 0.7 && (s.r ?? 0) > 0.05).map((s) => [s.at[0], s.at[2]] as [number, number]);
  assert.equal(pockets.length, 6);
  for (let n = 1; n <= last; n++) {
    const before = lie(n - 1), early = lie(n, 300_000), met = lie(n, 600_000), late = lie(n, 900_000), end = lie(n, 1_199_999), after = lie(n, 1_200_000);
    assert.ok(apart(before[WHITE]!, early[WHITE]!) > 0.056, `shot ${n}: the white ball stands still`);
    const struck = Object.keys(before).filter((k) => k !== WHITE && apart(before[k]!, end[k]!) > 0.01);
    assert.ok(struck.length > 0, `shot ${n}: no ball is struck`);
    assert.ok(struck.some((k) => apart(met[WHITE]!, met[k]!) < 0.062), `shot ${n}: the white ball touches none it strikes`);
    for (const k of struck) {
      for (const at of [early, met]) assert.ok(apart(before[k]!, at[k]!) < 0.001, `shot ${n}: ${k} is off before it is struck`);
      assert.ok(apart(before[k]!, late[k]!) > 0.05 && apart(late[k]!, end[k]!) > 0.05, `shot ${n}: ${k} does not roll`);
      if (!after[k]) assert.ok(pockets.some((p) => apart(p, end[k]!) < 0.02), `shot ${n}: ${k} goes at ${end[k]}, at no pocket`);
    }
    // on their way no ball goes through another
    for (let t = 0; t < 1_200_000; t += 20_000) { const b = Object.entries(lie(n, t)); b.forEach(([i, p], x) => b.slice(x + 1).forEach(([j, q]) => assert.ok(apart(p, q) > 0.05, `shot ${n}, ${t / 1000} ms: ${i} and ${j} in one place`))); }
  }
});

test('the library draws the table by its entry: the same rows, each for a part it has', () => {
  assert.deepEqual(table, entry.looks.table);
  const parts = new Set(args.shapes.map((s) => s.role)); for (const row of table) assert.ok(parts.has(row.part), `${row.part} is no part of the picture`);
});

test('a cue that a player has is gone from the table', () => {
  const on = (cues: number) => Object.entries(looks({ table, state: { shots: 0, cues } })).filter(([part, p]) => table.some((r) => r.part === part && r.field === 'cues') && p.show !== false).length;
  assert.deepEqual([0, 1, 2].map(on), [0, 1, 2]);
});
