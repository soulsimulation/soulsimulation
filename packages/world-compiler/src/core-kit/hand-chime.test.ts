// What a hand pulls on the wind chime swings whole (#11220): version 2 finds these parts in version 1's drawing.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { HAND_CHIME } from './hand-chime.ts';

type Part = { kind: string; tint?: string; role?: string; pivot?: number[]; at: number[]; h?: number };
test('the pendant, its cord and the sail turn about one point, and the cord reaches from there to the pendant', () => {
  const pulled = (HAND_CHIME.make as unknown as { args: { shapes: Part[] } }).args.shapes.filter((s) => s.role === 'rope');
  assert.deepEqual(pulled.map((s) => `${s.kind} ${s.tint}`).sort(), ['box wood', 'cyl cord', 'sphere wood']);
  for (const s of pulled) assert.deepEqual(s.pivot, [0, 1.6, 0], `${s.kind} ${s.tint}`);
  const cord = pulled.find((s) => s.tint === 'cord')!, sail = pulled.find((s) => s.kind === 'box')!, near = (a: number, b: number) => Math.abs(a - b) < 1e-9;
  assert.ok(near(cord.at[1]! + cord.h! / 2, 1.6) && near(cord.at[1]! - cord.h! / 2, sail.at[1]!), 'from the turning point to the sail');
});
