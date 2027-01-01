// A cut that Broadcast chooses waits while somebody on screen lets go of what they did, and never for long.
// Offline: node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/camera/just-ended.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { JustEnded, MOMENT } from './just-ended.ts';
import { WorldDirector, type DirectorInput } from './WorldDirector.ts';
import { Sequences } from './broadcast-sequences.ts';

const body = (id: string, x: number, activity: string) => ({ id, p: [x, 0, 0], activity });
/** One does a thing nobody has named here until `end`; far off another dances all the while. → when the first is left. */
const left = (end: number, then = 'idle') => {
  const d = new WorldDirector(1, { cast: true });
  const at = (t: number): DirectorInput => ({ bodies: [body('a', 0, t < end ? 'dance' : then), body('b', 90, t < 9 ? 'idle' : 'dance')], speaking: new Map(), now: t, landmarks: [] });
  let on = false; for (let t = 0; t < 60; t += .05) { const c = d.choose(at(t)), a = c?.kind === 'subjects' && c.members.includes('a'); if (on && !a) return t; on ||= a; }
  return Infinity;
};

test('the director leaves somebody whose act has just ended when its moment is over, not in the middle of it', () => {
  for (const end of [12, 13.5, 15]) for (const then of ['idle', 'walk']) { const t = left(end, then) - end; assert.ok(t >= MOMENT.lasts - .06 && t <= MOMENT.most + .06, `left ${t.toFixed(2)} s after the end (${then})`); }
});

test('within a scene the next picture waits as well', () => {
  const next = (end: number) => {
    const s = new Sequences(1), group = { id: 'g', members: ['a', 'b'], cast: ['a', 'b'], age: 30 } as never, c = { key: 'group:a', members: ['a', 'b'], focus: 'a', score: 6, tier: 1 } as never, cuts: number[] = []; let was = '';
    for (let t = 0; t < 40; t += .05) {
      const e = { a: { p: [0, 0, 0], activity: t < end ? 'dance' : 'idle' }, b: { p: [1, 0, 0], activity: 'dance' } };
      const b = s.next(t, c, group, cuts.at(-1) ?? 0, 0, () => true, [], s.facts(e, group, [0, 0], 'a', t, new Map(), [], undefined, false)) as { lead?: string; why?: string; at?: number };
      const k = `${b.lead} ${b.why} ${b.at}`; if (k !== was) { cuts.push(t); was = k; }
    }
    return cuts;
  };
  const plain = next(Infinity), cut = plain.find((t) => t > 5)!; assert.ok(cut, 'it cuts');
  const held = next(cut - .1).find((t) => t > 5)!;
  assert.ok(held >= cut - .1 + MOMENT.lasts - .06 && held <= cut + MOMENT.most + .06, `${cut} → ${held}`);
});

test('ends that follow one another hold a cut no longer than one moment may; going about and talk have none', () => {
  const j = new JustEnded(); let out = Infinity;
  for (let t = 0; t < 10; t += .1) { for (const [k, id] of ['a', 'b', 'c'].entries()) j.see(id, Math.floor(t / .5 + k) % 2 ? 'dance' : 'idle', t); if (t >= 1 && !j.waits(['a', 'b', 'c'], t)) { out = t; break; } }
  assert.ok(out <= 1 + MOMENT.most + .11, `${out}`);
  for (const does of ['walk', 'idle', 'converse', 'talk-floor']) { const k = new JustEnded(); k.see('a', does, 0); k.see('a', 'idle', 1); assert.equal(k.waits(['a'], 1), false, does); }
  const on = new JustEnded(); on.see('a', 'dance', 0); on.see('a', 'idle', 1); on.see('a', 'yoga', 1.3); assert.equal(on.waits(['a'], 1.4), false, 'who goes on with something has let go already');
  const other = new JustEnded(); other.see('b', 'dance', 0); other.see('b', 'idle', 1); assert.equal(other.waits(['a'], 1.1), false, 'somebody else\'s end holds nothing');
});
