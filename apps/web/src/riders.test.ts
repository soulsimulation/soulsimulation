// #12194: whoever sits in a thing that goes rides it, at every place in it: by the thing the take says they are in, not by how far they are from its middle.
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { carrierPoses, recordedCarriers } from './ride-carriers.ts';
import { V2Bridge } from './v2-engine/bridge.ts';
import { bodySlotsOf } from './v2-engine/take-bodies.ts';
import { directed, ridingCarrier } from './WorldBroadcast.ts';
import { candidates, WorldDirector } from './WorldDirector.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, rot = [Q, 0, 0, 0] as const;
test('every place of every boat, car and bicycle of the library is one to ride in, and all who sit in one are one choice', () => {
  const dir = new URL('../../../content/kinds/', import.meta.url); let places = 0, far = 0;
  for (const f of readdirSync(dir, { recursive: true }) as string[]) {
    if (!f.endsWith('.json')) continue; const entry = JSON.parse(readFileSync(new URL(f, dir), 'utf8')); if (!entry.vehicle) continue;
    const slots = bodySlotsOf(entry).map((s) => s.row), node = (id: string, kind: string, more: object) => ({ id, kind, parent: 'w.0', slot: null, pos: [0, 0, 0], rot, at: null, ...more });
    const riders = slots.map((s, i) => node(`b.${i + 1}`, 'souls:body@1', { parent: 'w.9', slot: s[0], at: T0, soul: `soul-abc-${i + 1}` }));
    const b = new V2Bridge({ rulesVersion: 'test/1' });
    b.receive({ t: 'snapshot', s: { nodes: [{ ...node('w.0', 'souls:place@1', {}), parent: null }, node('w.9', `${entry.kind}@1`, { pos: [9e6, 0, 4e6], slots, course: new Uint8Array([1]) }), ...riders, node('b.99', 'souls:body@1', { pos: [9e6, 0, 14e6], at: T0, soul: 'soul-abc-99' })], removed: [] } } as never);
    for (let n = 0; n < 6; n++) b.receive({ t: 'part', p: { number: n, from: T0 + n * 5e5, to: T0 + (n + 1) * 5e5, nodes: [], removed: [], samples: [] } } as never);
    const take = b.view.takes.chunks[0].take as unknown as Take & { finalState: { entities: Record<string, never> } }, records = take.finalState.entities, frame = sampleTake(take, 1).entities as Record<string, never>, carriers = carrierPoses(recordedCarriers(records), frame as never);
    assert.equal(carriers.length, 1, entry.kind);
    const bodies = Object.keys(frame).filter((id) => (records[id] as { kind?: string })?.kind === 'human').map((id) => directed(id, frame[id], records[id], carriers, undefined)), ride = bodies.filter((x) => x.riding);
    assert.deepEqual([ride.length, new Set(ride.map((x) => x.ride)).size], [slots.length, 1], `${entry.kind}: ${slots.length} places`);
    const rides = candidates({ bodies, speaking: new Map(), now: 0, landmarks: [] }).filter((c) => c.key.startsWith('ride:'));
    assert.deepEqual(rides.map((c) => c.kind === 'subjects' && c.members.length), [slots.length], entry.kind);
    places += slots.length; far += ride.filter((x) => !ridingCarrier(x.p, carriers)).length;
  }
  assert.ok(places > 20 && far > 5, `${places} places, ${far} of them out of a basket's reach`);
});

test('a chair is no ride, nor is what one sits in when the page has no carrier of that name: then only the basket one stands in', () => {
  const basket = [{ id: 'balloon', p: [0, 20, 0], yaw: 0 }, { id: 'boat', p: [8, 0, 0], yaw: 0 }];
  assert.equal(ridingCarrier([4, 0, 0], basket, 'chair'), null);
  assert.equal(ridingCarrier([0, 20, 0], basket, 'chair')?.id, 'balloon');
  assert.equal(ridingCarrier([10.5, .8, 0], basket, 'boat')?.id, 'boat');
  assert.equal(ridingCarrier([10.5, .8, 0], basket), null);
});

test('two in one boat are one choice, of the one the camera can see; two in two boats are two', () => {
  const at = (ride: string, id: string, x: number) => ({ id, p: [x, 0, 0], activity: 'sit', riding: true, ride }), keys = (bodies: object[], shut?: Set<string>) => candidates({ bodies, speaking: new Map(), now: 0, landmarks: [], ...(shut ? { shut } : {}) } as never).map((c) => `${c.key}=${c.kind === 'subjects' ? c.members.join('') : ''}`);
  assert.deepEqual(keys([at('x', 'a', 0), at('x', 'b', 1)]), ['ride:a=ab']);
  assert.deepEqual(keys([at('x', 'a', 0), at('x', 'b', 1)], new Set(['a'])), ['ride:b=b']);
  assert.deepEqual(keys([at('x', 'a', 0), at('y', 'b', 9)]), ['ride:a=a', 'ride:b=b']);
});

test('a talk on board is a talk: it has as much of the time as the same talk on a bench; the ride alone keeps its share', () => {
  const run = (aboard: boolean, talk: boolean) => { let on = 0; const d = new WorldDirector(4, { cast: true }), seat = aboard ? { riding: true, ride: 'boat' } : {};
    for (let t = 0; t < 900; t += .25) {
      const bodies = [{ id: 'a', p: [0, 0, 0], activity: 'sit', ...seat }, { id: 'b', p: [1, 0, 0], activity: 'sit', ...seat }, { id: 'reader', p: [60, 0, 0], activity: 'read', acts: true }, { id: 'writer', p: [-60, 0, 30], activity: 'write', acts: true }];
      const c = d.choose({ bodies, speaking: talk ? new Map([['a', { thread: 'c', at: 1000 + Math.floor(t / 8) * 8 }], ['b', { thread: 'c', at: 1000 + Math.floor((t + 4) / 8) * 8 - 4 }]]) : new Map(), now: 1000 + t, landmarks: [{ id: 'v', label: 'v', p: [35, 20, 35], target: [8, 1, 0] }] } as never);
      if (c?.kind === 'subjects' && c.members.includes('a')) on += .25 / 900; }
    return on; };
  const bench = run(false, true), boat = run(true, true); assert.ok(bench > .4 && Math.abs(boat - bench) < .05, `${boat} aboard, ${bench} on the bench`);
  const alone = run(true, false); assert.ok(alone < boat - .05, `nobody talks: a ride's smaller share, ${alone}`);
});
