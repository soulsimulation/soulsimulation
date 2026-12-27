// #11301: the hands of the kit's tops. A source's finger has three bones or four; which of the kit's they ride on decides
// whether the fingers begin at the knuckles or at the wrist.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
// @ts-expect-error a build tool without types
import { fingerNames } from '../../../tools/humanoid/finger-joints.mjs';

const sides = (names: string[]) => names.flatMap((n) => [`${n}L`, `${n}R`]);
const three = sides(['Hand', ...['Index', 'Middle', 'Ring', 'Pinky', 'Thumb'].flatMap((f) => [1, 2, 3].map((k) => f + k))]);

test('a finger with three bones rides on the kit\'s last three, one with four on all of them, the thumb on its own', () => {
  const short = fingerNames(three), long = fingerNames([...three, ...sides(['Index4', 'Middle4', 'Ring4', 'Pinky4'])]);
  assert.deepEqual(['Index1L', 'Middle2R', 'Pinky3L', 'Thumb1L', 'HandR'].map(short), ['Index2L', 'Middle3R', 'Pinky4L', 'Thumb1L', 'HandR']);
  assert.deepEqual(['Index1L', 'Middle2R', 'Pinky3L', 'Pinky4L', 'Thumb1L'].map(long), ['Index1L', 'Middle2R', 'Pinky3L', 'Pinky4L', 'Thumb1L']);
});

test('with its arms out, every top reaches as far as the others: no hand is short of its palm', () => {
  const { parts } = JSON.parse(readFileSync(new URL('../../../mars/viewer/public/modular/humanoid/kit.json', import.meta.url), 'utf8')) as { parts: { top: Record<string, { landmarks: Record<string, { min: number[]; max: number[] }> }> } };
  for (const frame of ['fem', 'masc']) {
    const reach = Object.entries(parts.top).map(([id, t]) => [id, Math.min(t.landmarks[frame].max[0], -t.landmarks[frame].min[0])] as const), most = Math.max(...reach.map(([, m]) => m));
    for (const [id, m] of reach) assert.ok(most - m < 0.01, `${id}, ${frame}: ${((most - m) * 100).toFixed(1)} cm short`);
  }
});
