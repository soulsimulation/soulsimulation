import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { OWN_LIMITS, OWN_LOOPS, OWN_ONCE, commonMove, drawnFrom, keepOwn, learnFrom, learnOwn, oneHanded, ownActivity, ownDrawing } from './own-drawings.ts';

const read = (path: string) => JSON.parse(readFileSync(new URL(`../../../../${path}`, import.meta.url), 'utf8'));
type Case = { case: string; refused: string | null; entry: { moves?: Record<string, unknown> } };
const cases: Case[] = read('packages/form-rules/cases/words/own-moves.json').cases;
const salute = () => structuredClone(cases[0].entry.moves!.salute) as { phases: Record<string, number>; draw: { loop?: boolean; keys: { hands: unknown }[] } };

void test('the page draws within the limits the world has', () => {
  const { limits, values, clips } = read('content/own-moves.json');
  assert.deepEqual([OWN_LIMITS.us, OWN_LIMITS.keys, OWN_LIMITS.key_gap_us, OWN_LIMITS.hand_mm], [limits.us, limits.keys, limits.key_gap_us, limits.hand_mm]);
  assert.deepEqual(OWN_LIMITS.values, Object.fromEntries(Object.entries(values).map(([k, v]) => [k, (v as { range: number[] }).range])));
  assert.deepEqual(OWN_LIMITS.clips, clips);
});

void test('every movement the world takes is drawn, and none whose drawing it refuses', () => {
  for (const c of cases) for (const [name, m] of Object.entries(c.entry.moves ?? {})) {
    if (c.refused === null) assert.ok(drawnFrom(m), `${c.case}: ${name}`);
    // What the page does not read (claims, a reach, a key it has no use for) is the world's to refuse.
    else if (/\.(at_permille|hands|\w+_mrad|hop_mm|feet_mm|clip|mode|body|fit_us)\b.*: (?!it moves|a clip moves)|\.curl_permille: \[|phases\.\w+: whole|phases: from|draw: (required|a table|keys)/.test(c.refused)) assert.equal(drawnFrom(m), null, c.case);
  }
});

void test('a movement is drawn under an id its page had from the start, and stays under it', () => {
  const heard = new Set<string>();
  keepOwn(heard, oneHanded);
  learnOwn('mine:board@12ab', { salute: salute() });
  const id = ownActivity('mine:board@12ab/salute');
  assert.ok(id && OWN_ONCE.includes(id) && heard.has(id));
  assert.equal(ownDrawing(id)?.us, 1_400_000);
  const other = salute(); other.phases.recovery_us = 5_000_000;
  learnOwn('mine:board@12ab', { salute: other });
  assert.equal(ownActivity('mine:board@12ab/salute'), id);
  assert.equal(ownDrawing(id)?.us, 1_400_000);
  learnOwn('mine:board@34cd', { salute: { ...other, draw: { ...other.draw, loop: true } } });
  assert.ok(OWN_LOOPS.includes(ownActivity('mine:board@34cd/salute')!));
});

void test('the movements of a definition are read from its bytes, and bytes that are no record teach nothing', () => {
  const bytes = (text: string) => new TextEncoder().encode(text);
  learnFrom('mine:post@12ab', bytes(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:post', moves: { salute: salute() } })));
  assert.ok(ownActivity('mine:post@12ab/salute'));
  for (const text of ['{"moves"', '[{"moves":{}}]', '{"moves":[]}', '{"moves":{"salute":null}}', '{}']) learnFrom('mine:post@34cd', bytes(text));
  assert.equal(ownActivity('mine:post@34cd/salute'), null);
});

void test('no name of an object the page has is a movement, and an own movement is never read as a common one', () => {
  for (const n of ['constructor', '__proto__', 'mine:board@12ab/constructor', 'mine:board@12ab/wave', 'wave']) assert.equal(ownActivity(n), null, n);
  learnOwn('mine:board@56ef', JSON.parse('{"__proto__":{"phases":{}},"Salute":{}}'));
  assert.equal(ownActivity('mine:board@56ef/__proto__'), null);
  assert.deepEqual(['wave', 'souls:wave', 'wave@2', 'souls:wave@2', 'mine:board@12ab/wave'].map(commonMove), ['wave', 'wave', 'wave', 'wave', null]);
});
