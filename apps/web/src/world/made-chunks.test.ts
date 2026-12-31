// A chunk the page makes itself is frozen where it stands and its shape is not checked again for each one (owned-live-chunks.ts
// ownMadeChunk). The whole check, which a chunk from outside goes through (ownLiveChunk), is run here instead, over chunks of made-up
// bodies and things that walk, turn, sit, ride, hold, reach, point, dance, speak and leave.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { recordedTakeChunkSchema } from '@souls/protocol';
import { ownedLiveChunk, ownLiveChunk, ownMadeChunk } from './owned-live-chunks.ts';
import { V2Bridge } from '../v2-engine/bridge.ts';
import { chunkOf, type Body, type Thing } from '../v2-engine/takes.ts';

const TICK = 50_000, NOW = 40_000;
let s = 5; const roll = () => (s = (s * 1_664_525 + 1_013_904_223) >>> 0) / 2 ** 32, any = <T,>(of: readonly T[]) => of[Math.floor(roll() * of.length)];
const MOVES = ['dance', 'read', 'reach', 'wave', 'jumping-jacks', 'eat', 'point', 'play-music'];
/** A body with up to a minute and a half behind it. `look` is the page's own, shared by every chunk; the gestures' records are the bridge's. */
function body(i: number): Body {
  const samples: Record<string, unknown>[] = [], from = (NOW - Math.floor(roll() * 1600)) * TICK, look = Object.freeze({ frame: 'fem', hair: Object.freeze(['bob']) });
  let at = from, p = [roll() * 9000, 0, roll() * 9000], seat: Record<string, unknown> | null = null;
  for (let k = Math.floor(roll() * 200) + 1; k > 0; k--) {
    if (roll() < 0.08) seat = seat ? null : { height: 450 * roll(), heading: roll() * 6 - 3, of: 'eden:bench', in: `v2:t_${i}`, ...(roll() < 0.3 ? { ride: true } : roll() < 0.3 ? { lie: true } : {}) };
    else if (!seat && roll() > 0.3) p = [p[0] + (roll() - 0.5) * 900, 0, p[2] + (roll() - 0.5) * 900];
    samples.push({ at, p, ...(seat ? { seat, atSlot: true } : {}) });
    at += TICK * (1 + Math.floor(roll() * 9));
  }
  const when = () => Math.floor(from + roll() * (at - from + 4e6)), some = <T extends { at?: number; start?: number }>(n: number, make: () => T) => Array.from({ length: Math.floor(roll() * n) }, make).sort((a, b) => (a.at ?? a.start)! - (b.at ?? b.start)!);
  return { node: `b.${i}`, entity: `v2:b_${i}`, soul: `s${i}`, name: `Soul ${i}`, heading: roll() * 6 - 3, samples, look, size: 1.1,
    said: [{ id: i, tick: NOW + 3, at: (NOW + 3) * TICK, from: `v2:b_${i}`, to: '', fromName: 'A', toName: '', act: 'say', text: 'Hello', place: null }],
    held: some(5, () => ({ at: when(), prop: any([null, 'mug', 'book']) })), turns: some(6, () => ({ at: when(), from: roll(), to: roll() * 6 - 3 })),
    gestures: some(9, () => { const start = when(); return { activity: any(MOVES), start, end: start + Math.floor(roll() * 5e6) + TICK, hand: any(['left', 'right'] as const), ...(roll() < 0.5 ? { target: `b.${Math.floor(roll() * 12)}`, hold: roll() < 0.4 } : { toward: [roll() * 9000, roll() * 9000, 900] }), ...(roll() < 0.6 ? { touch: [roll() * 9000, roll() * 9000, 700] } : {}) }; }),
    seatMoves: some(4, () => { const start = when(); return { kind: any(['sit', 'rise'] as const), start, contact: start + 8e5, end: start + 14e5 }; }),
    ...(roll() < 0.1 ? { until: (NOW - Math.floor(roll() * 4) * 10) * TICK + 1 } : {}) } as unknown as Body;
}
const boat: Thing = { entity: 'v2:t_1', label: 'Boat', def: 'rowing_punt', carrier: true, at: (t) => ({ p: [t / 1e6 % 900, 0, 4], yaw: 0.3 }) };
const make = (bodies: Body[], from = NOW) => chunkOf(bodies, from, { rulesVersion: 'x/1', datetime: '2027-01-01T12:00:00Z' }, 10, [boat]);
/** A body that is there at NOW. */
const one = (): Body => { for (;;) { const b = body(1); if ('v2:b_1' in (make([b]).take as { tracks: object }).tracks) return b; } };
/** The first part of a value that can be changed, by its path; null where all is frozen. */
const open = (v: unknown, path = 'chunk'): string | null => { if (!v || typeof v !== 'object') return null; if (!Object.isFrozen(v)) return path; for (const [k, x] of Object.entries(v)) { const at = open(x, `${path}.${k}`); if (at) return at; } return null; };

test('a chunk made here is what the whole check lets through, all of it frozen, and known as the page’s own', () => {
  const written = new Set<string>();
  for (let round = 0; round < 60; round++) {
    const bodies = Array.from({ length: 12 }, (_, i) => body(i)), from = NOW - Math.floor(roll() * 4) * 10;
    const checked = ownLiveChunk(make(bodies, from)), plain = recordedTakeChunkSchema.safeParse(make(bodies, from)), own = ownMadeChunk(make(bodies, from))!;
    assert.ok(checked && plain.success && own, `round ${round}: the check refuses it`);
    assert.deepEqual(own, checked); assert.equal(open(own), null); assert.equal(ownedLiveChunk(own), own);
    for (const c of own.take.changes) written.add(c[2]);
  }
  for (const what of ['activity', 'speed', 'body', 'seatHeight', 'seatIn', 'seatMove', 'handHold', 'partner', 'handAt', 'gestureHand', 'prop', 'leaving']) assert.ok(written.has(what), `no chunk here has '${what}'`);
});

// fixtures/six-walkers.json: what the page's reader handed the bridge in twelve seconds of a throwaway Eden, cut to six of its walking
// Souls and the ground they stand on, each with the page's clock. An integer JSON can't hold is written { "$n": "…" }.
test('so is every chunk the bridge makes of a recorded stream', (t) => {
  const messages = JSON.parse(readFileSync(new URL('../fixtures/six-walkers.json', import.meta.url), 'utf8'), (_, v) => (v && typeof v === 'object' && '$n' in v ? BigInt(v.$n) : v)) as [number, Parameters<V2Bridge['receive']>[0]][];
  const bridge = new V2Bridge({ rulesVersion: 'x/1' }), seen = new Set<object>(); let at = 0, walked = 0; t.mock.method(performance, 'now', () => at);
  for (const [when, message] of messages) {
    at = when; bridge.receive(message);
    for (const c of bridge.view.takes.chunks) {
      if (seen.has(c)) continue; seen.add(c);
      assert.equal(ownedLiveChunk(c), c, 'the bridge does not keep it as its own'); assert.equal(open(c), null);
      const copy = structuredClone(c), checked = ownLiveChunk(copy);
      assert.ok(recordedTakeChunkSchema.safeParse(copy).success && checked, `the check refuses the chunk from ${c.fromTick}`); assert.deepEqual(checked, copy);
      for (const [, , what, value] of checked.take.changes) if (what === 'speed' && (value as number) > 0) walked++;
    }
  }
  assert.ok(seen.size > 15 && walked > 50, `${seen.size} chunks, ${walked} times a body walked`);
});

test('what is somebody else’s is not frozen under them, and what they do to it later does not reach the chunk', () => {
  const bodies = [one()], move = { step: 1, at: [1, 2] }, look = { frame: 'masc', hair: ['bob'] };
  const raw = make([{ ...bodies[0], look } as unknown as Body]), changes = (raw.take as { changes: unknown[][] }).changes;
  changes.push([9, 'v2:b_1', 'holdLine', move]);
  const own = ownMadeChunk(raw)!, before = JSON.stringify(own);
  move.at[0] = 7; look.hair.push('long');
  assert.equal(JSON.stringify(own), before); assert.equal(open(own), null);
});

test('a number that is none refuses the chunk, wherever it stands', () => {
  const spoil: [string, (take: { tracks: Record<string, number[][]>; changes: unknown[][]; finalState: { entities: Record<string, { pose: { p: number[] } }> } }) => void][] = [
    ['a place', (t) => { t.tracks['v2:b_1'][0][1] = NaN; }], ['a change’s time', (t) => { t.changes[0][0] = Infinity; }],
    ['a change’s value', (t) => { t.changes.push([1, 'v2:b_1', 'speed', NaN]); }], ['where it ends', (t) => { t.finalState.entities['v2:b_1'].pose.p[0] = NaN; }]];
  for (const [where, how] of spoil) {
    const b = one(), own = make([b]), all = make([b]); how(own.take as never); how(all.take as never);
    assert.equal(ownMadeChunk(own), null, where); assert.equal(ownLiveChunk(all), null, where);
  }
});
