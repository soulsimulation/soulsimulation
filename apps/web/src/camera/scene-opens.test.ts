// A scene that begins somewhere else opens wide, whatever wides there were; within it none is asked for that reason again.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Sequences, type Beat } from './broadcast-sequences.ts';
import { WIDE_LEAST } from './broadcast-wides.ts';
test('one Soul followed who goes on acting: no picture of it stands for more than half a minute', () => {
  const s = new Sequences(1), c = { key: 'scene:2', focus: 'a', members: ['a'], followed: true as const, tier: 1 }, at: number[] = []; let was: Beat | null = null;
  for (let t = 0; t < 120; t += .25) { const b = s.next(t, { ...c, ...(t < 8 ? { opens: true as const } : {}) }, null, at.at(-1) ?? 0, 0, () => true, [], { acting: new Map([['a', 0]]) } as never); if ('kind' in b && b !== was) { was = b; at.push(t); } }
  assert.ok(at[1]! >= 7, `the opening stands its time: ${at}`); at.push(120); assert.ok(at.every((t, i) => !i || t - at[i - 1]! <= 30), String(at));
});
test('a scene that begins somewhere else opens on one wide picture, one Soul\'s or a group\'s, past the share of wides too', () => {
  const g = globalThis as unknown as { __soulsRundown?: unknown[] }; g.__soulsRundown = Array.from({ length: WIDE_LEAST + 4 }, () => ({ scale: 'W' }));
  try {
    for (const group of [null, { id: 'g', age: 9, cast: ['a', 'b'], members: ['a', 'b'] }]) {
      const shown = (opens: boolean) => { const s = new Sequences(1), c = { key: 'scene:2', focus: 'a', members: group ? ['a', 'b'] : ['a'], followed: true as const, tier: 1 }, out: Beat[] = []; let was: Beat | null = null, cut = 0;
        for (let t = 0; t < 30; t += .25) { const b = s.next(t, { ...c, ...(opens && t < 8 ? { opens: true as const } : {}) }, group, cut, 0); if ('kind' in b && b !== was) { out.push(was = b); cut = t; } } return out as (Beat & { scale: string })[]; };
      const on = shown(true); assert.equal(on[0]!.scale, 'W'); assert.notEqual(shown(false)[0]!.scale, 'W', 'past the share'); assert.ok(on.slice(1).every((b) => b.scale !== 'W'), 'one is enough');
    }
  } finally { delete g.__soulsRundown; }
});
