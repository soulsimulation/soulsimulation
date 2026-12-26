// #10147: a Soul with its hands on a load says so on its card and label, now and in a look back, in the client's words (soul#593).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sampleTake } from '../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { pastDoing, pastDoingAt } from './past-doing.ts';
import { doingText } from './place-names.ts';
import { BEHIND_US, V2Bridge } from './v2-engine/bridge.ts';
import { loadOf, pastLoad, setCarryPage } from './v2-engine/carry-page.ts';
import { doingOf, loadWords, thingWords } from './v2-engine/doing.ts';
import type { Seeked } from './v2-engine/history-worker.ts';
import { V2History } from './v2-engine/history.ts';
import { crewMembers } from './v2-engine/source/carry-fields.ts';
import { nodeRec } from './v2-engine/history-nodes.ts';
import { CarriedParts } from './v2-engine/take-parts.ts';
import { activitiesOf } from './v2-engine/past-activities.ts';
import { DT, TICK_US, type RecordedChunk } from './v2-engine/takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, S = 1_000_000, PART = 500_000;
type V3 = [number, number, number];
const node = (id: string, parent: string | null, extra: object = {}) =>
  ({ id, kind: 'souls:place@1', parent, slot: null, pos: [0, 0, 0] as V3, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
const member = (body: string, role: string) => ({ role, body, soul: 's', link: 'l', intent: 'i' });
const members = [member('b.1', 'souls:front'), member('b.2', 'souls:back')];
const holds = ['b.1', 'b.2'].map((b, i) => ({ body: b, grip: `point:${i}`, gripUm: [0, 0, 0] as V3, handsUm: [[0, 0, 0], [0, 0, 1000]] as [V3, V3] }));
const grips = (phase: string, sinceUs: number, more: object = {}) => ({ crew: 'c.1', load: 'f.1', phase, sinceUs, holds, ...more });
/** Ada and Bo stand at a frame, take hold at 2 s, walk with it from 4 s to 7 s, hold it still, and let go at 9 s. Cy has a cup. */
const HOLD = 2 * S, WALK = 4 * S, STOP = 7 * S, GO = 9 * S, END = 12 * S;
const x = (t: number) => Math.min(Math.max(t - WALK, 0), STOP - WALK);
const who = (id: string, name: string, z: number) => node(id, 'w.0', { kind: 'souls:body@1', soul: `soul-${id}`, name, pos: [0, 0, z], at: T0 });
const nodes = (names: boolean) => {
  const all = [node('w.0', null), node('site.1', 'w.0', { kind: 'mars:rack_bay@1', placeName: 'rack bay' }), node('run.1', 'site.1', { kind: 'mars:carry_activity@1' }),
    node('c.1', 'w.0', { kind: 'mars:carry_activity@1', crewMembers: members, carryField: 'absent', partOf: 'run.1' }), node('f.1', 'c.1', { kind: 'mars:rack_upright@1', placeName: 'frame 1' }),
    who('b.1', 'Ada', 0), who('b.2', 'Bo', S), who('b.3', 'Cy', 5 * S), node('cup.1', 'b.3', { kind: 'eden:cup@1', slot: 1, placeName: 'cup' })];
  // a world's history gives no names (its records hold them by reference)
  return names ? all : all.map((n) => ({ ...n, name: undefined, placeName: undefined }));
};
const changes = [{ at: T0 + HOLD, node: 'c.1', grips: grips('souls:carry', T0 + HOLD) }, { at: T0 + STOP, node: 'c.1', grips: grips('souls:held', T0 + STOP) },
  { at: T0 + GO, node: 'c.1', grips: grips('souls:released', T0 + GO) }];
const samples = (from: number, to: number) => { const out: [string, string, number | null, number, number, number, number][] = [];
  for (let t = Math.max(from, WALK - 200_000); t < Math.min(to, STOP + 1); t += 100_000) for (const [id, z] of [['b.1', 0], ['b.2', S]] as const) out.push([id, 'w.0', null, T0 + t, x(t), 0, z]);
  return out; };

/** The live page: the parts' records first, then the bridge, as use-v2-souls.ts wires them. Its card's words at each part's shown time. */
function live(): Map<number, Record<string, string>> {
  const parts = new CarriedParts({ apply: () => {} }), bridge = new V2Bridge({ rulesVersion: 'test/1' }), said = new Map<number, Record<string, string>>();
  setCarryPage(parts);
  bridge.loadOf = (body, at) => loadOf(parts.recorded, body, at);
  const give = (m: object) => { parts.receive(m as never); bridge.receive(m as never); };
  give({ t: 'snapshot', s: { nodes: nodes(true), removed: [] } });
  for (let n = 0; n * PART < END; n++) {
    const from = n * PART, to = from + PART, carryChanges = changes.filter((c) => c.at > T0 + from && c.at <= T0 + to);
    give({ t: 'part', p: { number: n, from: T0 + from, to: T0 + to, nodes: [], removed: [], samples: samples(from, to), carryChanges } });
    said.set(to - BEHIND_US, Object.fromEntries([...bridge.view.souls.values()].map((s) => [s.name, doingText(s.doing, 'idle', s.id)])));
  }
  return said;
}

async function past(): Promise<V2History> {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: END, next: null, nodes: nodes(false), samples: samples(0, END), carryChanges: changes, timeline: { from: T0, transitions: [] } } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  return new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, undefined, new CarriedParts({ apply: () => {} }));
}

test('who holds a frame still is holding it, who walks with it is carrying it; a cup in one hand and an ended hold say nothing', () => {
  const said = live(), at = (t: number) => said.get(t - BEHIND_US)!;
  assert.deepEqual(at(1.5 * S), { Ada: 'Standing', Bo: 'Standing', Cy: 'Standing' });
  assert.deepEqual(at(3 * S), { Ada: 'Holding frame 1 with Bo, for rack bay', Bo: 'Holding frame 1 with Ada, for rack bay', Cy: 'Standing' });
  assert.equal(at(6 * S).Ada, 'Carrying frame 1 with Bo, for rack bay');
  assert.equal(at(8.5 * S).Ada, 'Holding frame 1 with Bo, for rack bay', 'held in its place');
  assert.deepEqual(at(11 * S), { Ada: 'Standing', Bo: 'Standing', Cy: 'Standing' });
});

test('a look back says the same as the page said then, and only what the past has a record of', async () => {
  const said = live(), h = await past(), from = T0 / TICK_US;
  assert.equal(pastDoing(h, { id: 's_1', entityId: 'v2_b_1' }, 'idle', from + 3 / DT, DT), 'Standing around', 'no record of that time yet: as before');
  const chunks = await h.chunks(from, from + (END - 2 * S) / TICK_US, 20);
  let compared = 0;
  for (const [t, words] of said) {
    const tick = (T0 + t) / TICK_US, c = chunks.find((k) => k.fromTick <= tick && tick < k.toTick); if (!c) continue;
    const entities = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities as Record<string, { activity?: string }>;
    for (const [name, b] of [['Ada', 'b_1'], ['Bo', 'b_2'], ['Cy', 'b_3']]) {
      const entityId = Object.keys(entities).find((e) => e.startsWith(`v2_${b}`))!, then = pastDoing(h, { id: `s_${b}`, entityId }, entities[entityId].activity, tick, DT);
      if (/^(Holding|Carrying)/.test(words[name]) || /^(Holding|Carrying)/.test(then)) { assert.equal(then, words[name], `${name} at ${t / S} s`); compared++; }
    }
  }
  assert.ok(compared >= 24, `${compared} moments of a hold compared`);
  h.stop();
});

test('#10151: the side card, which has no picture in hand, says at every moment what the label beside the body says', async () => {
  const h = await past(), from = T0 / TICK_US, ada = { id: 's_1', entityId: '' }, ids = new Set<string>();
  assert.equal(pastDoingAt(h, { id: 's_1', entityId: 'v2_b_1' }, from + 20, DT), null, 'no past at hand yet: nothing is said');
  const chunks = await h.chunks(from, from + (END - 2 * S) / TICK_US, 20), heard = new Set<string>();
  for (let tick = from; tick < chunks.at(-1)!.toTick; tick += 0.7) {
    const c = chunks.filter((k) => k.fromTick <= tick).at(-1)!, drawn = sampleTake(c.take as unknown as Take, (tick - c.fromTick) * DT).entities as Record<string, { activity?: string }>;
    for (const [entityId, e] of Object.entries(drawn)) {
      const soul = { ...ada, entityId }, said = pastDoingAt(h, soul, tick, DT); ids.add(entityId); heard.add(said!.split(' ')[0]);
      assert.equal(said, pastDoing(h, soul, e.activity, tick, DT), `${entityId} at tick ${tick - from}`);
    }
  }
  assert.ok(ids.size === 3 && heard.has('Carrying') && heard.has('Holding') && heard.has('Standing'), [...heard].join(', '));
  assert.equal(pastDoingAt(h, { id: 's_9', entityId: 'v2_b_9' }, from + 20, DT), null, 'a Soul that was not there: nothing is said');
  assert.equal(pastDoingAt(h, { id: 's_1', entityId: [...ids][0] }, from + 1e6, DT), null, 'a moment the past at hand does not hold');
  assert.equal(pastDoingAt(null, ada, from, DT), null);
  // an activity that changes within a recorded second, and a second the record at hand skips
  const cy = { ...ada, entityId: [...ids].find((e) => e.startsWith('v2_b_3'))! }, one = structuredClone(chunks[0]) as unknown as { fromTick: number; toTick: number; take: Take };
  one.take.changes = [...one.take.changes.filter((c) => c[1] !== cy.entityId || c[2] !== 'activity'), [0, cy.entityId, 'activity', 'sit'], [12, cy.entityId, 'activity', 'dance']].sort((x, y) => (x[0] as number) - (y[0] as number)) as Take['changes'];
  const later = { ...one, fromTick: one.toTick + 40, toTick: 2 * one.toTick - one.fromTick + 40 }, next = (c: typeof one, take: object) => ({ fromTick: c.toTick, toTick: 2 * c.toTick - c.fromTick, take: { ...one.take, ...take } as Take });
  const goes = next(later, { changes: [...one.take.changes, [8, cy.entityId, 'present', false]] }), none = next(goes, { tracks: {}, changes: [] }), activity = activitiesOf([none, later, one, goes] as unknown as RecordedChunk[]), two = { carry: (at: number) => { const c = h.carry(at); return c && { ...c, activity }; } };
  assert.deepEqual([2, 10, 13, 18].map((k) => pastDoingAt(two, cy, one.fromTick + k, DT)), ['Sitting', 'Sitting', 'Dancing', 'Dancing']);
  assert.deepEqual([pastDoingAt(two, cy, one.toTick + 20, DT), pastDoingAt(two, cy, later.fromTick + 2, DT)], [null, 'Sitting'], 'in the gap the last thing seen is not said again');
  assert.deepEqual([5, 10].map((k) => pastDoingAt(two, cy, goes.fromTick + k, DT)), ['Sitting', null], 'gone within the second');
  const other = { ...ada, entityId: [...ids].find((e) => e !== cy.entityId)! };
  assert.ok(pastDoingAt(two, other, goes.fromTick + 10, DT)); assert.equal(pastDoingAt(two, other, none.fromTick + 3, DT), null, 'gone from the next one');
  h.stop();
});

test('the record of the holds: run out, let go, a crew that is gone, or a record with a fault says nothing; read once for all who ask at a moment', () => {
  const parts = new CarriedParts({ apply: () => {} }), r = parts.recorded;
  const part = (n: number, extra: object) => parts.receive({ t: 'part', p: { number: n, from: T0 + n * PART, to: T0 + (n + 1) * PART, nodes: [], removed: [], samples: [], ...extra } } as never);
  parts.receive({ t: 'snapshot', s: { nodes: nodes(true), removed: [] } } as never);
  part(0, { carryChanges: [{ at: T0, node: 'c.1', grips: grips('souls:lift', T0, { untilUs: T0 + S }) }] });
  assert.equal(loadOf(r, 'b.1', T0 + S - 1)?.what, 'frame 1');
  assert.equal(r.loadsAt(T0 + S - 1), r.loadsAt(T0 + S - 1), 'the same answer, not made again');
  assert.equal(loadOf(r, 'b.1', T0 + S), null, 'run out');
  part(2, { carryChanges: [{ at: T0 + S, node: 'c.1', grips: grips('souls:carry', T0 + S) }] });
  assert.equal(loadOf(r, 'b.1', T0 + 1.2 * S)?.what, 'frame 1');
  part(2, { nodes: [node('c.2', 'w.0', { kind: 'mars:carry_activity@1', crewMembers: members, carryField: 'valid' }), node('f.2', 'c.2', { kind: 'mars:rack_upright@1', placeName: 'frame 2' })],
    carryChanges: [{ at: T0 + 1.3 * S, node: 'c.2', grips: { ...grips('souls:carry', T0 + 1.3 * S), crew: 'c.2', load: 'f.2' } }] });
  assert.deepEqual([loadOf(r, 'b.1', T0 + 1.2 * S)?.what, loadOf(r, 'b.1', T0 + 1.4 * S)?.what], ['frame 1', 'frame 2'], 'of two crews that name one body, the newer hold');
  part(3, { removed: ['c.1', 'c.2'] });
  assert.deepEqual([loadOf(r, 'b.1', T0 + 1.2 * S)?.what, loadOf(r, 'b.1', T0 + 1.6 * S)], ['frame 1', null], 'the crew is gone');
  r.error = 'fault';
  part(4, {});
  assert.equal(loadOf(r, 'b.1', T0 + 1.2 * S), null);
  assert.equal(pastLoad(null, 'v2_b_1', T0), null);
});

test('the words: alone, for nothing built, a thing without a name; a sentence and a wind-down word go first', () => {
  assert.equal(loadWords({ what: 'the piano', with: [], site: null }, true), 'carrying the piano');
  assert.equal(loadWords({ what: thingWords(null, 'mars:rack_upright@1220ab'), with: ['Bo', 'Cy'], site: thingWords(null, 'mars:rack_bay') }, false), 'holding a rack upright with Bo, Cy, for a rack bay');
  assert.equal(thingWords(null, 'eden:easel'), 'an easel');
  const load = { what: 'frame 1', with: [], site: null }, n = { slot: null };
  assert.equal(doingOf(n, [], T0, true, undefined, 'idle', undefined, load), 'speaking');
  assert.equal(doingOf(n, [], T0, false, { at: T0, word: 'zombie' }, 'idle', undefined, load), 'zombie');
  assert.equal(doingOf(n, [], T0, false, undefined, 'look-around', undefined, load), 'holding frame 1');
  assert.match(doingOf(n, [], T0, false, undefined, 'ride', 5, load), /^aboard/, 'waiting for a ride it is about to take is said first');
  assert.equal(doingText('holding frame 1', 'look-around', 's_1'), 'Holding frame 1', 'what the body does beside it is not said over it');
});

test('a crew for one part of a build names the build it is for (field 158); nothing else does', () => {
  const id = (n: number) => [new Uint8Array(16).fill(1), n], row = ['souls:front', id(1), id(2), id(3), id(4)];
  const rec = (fields: [number, unknown][]) => nodeRec(new Map<number, unknown>([[1, id(9)], [2, 'mars:carry_activity@1'], [6, new Map(fields)]]));
  assert.ok(crewMembers([row]));
  assert.equal(rec([[4, [row]], [158, id(7)]]).partOf, `${'01'.repeat(16)}.7`);
  assert.equal(rec([[4, [row]]]).partOf, undefined);
  assert.equal(rec([[158, id(7)]]).partOf, undefined, 'no crew');
  assert.equal(rec([[4, [row]], [158, 'x']]).partOf, undefined, 'not an id');
});

test('#10989: a look back says who was a zombie or asleep then, as its body\'s record of then has it', async () => {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const at = (n: number, windDown?: object) => nodes(false).filter((x) => x.id === `b.${n}`).map((x) => ({ ...x, ...(windDown ? { windDown } : {}) }));
  const asleep = { at: T0 - 100 * S, word: 'asleep' }, zombie = { at: T0 + 3 * S, word: 'zombie' }, awake = { at: T0 + 6 * S, word: 'awake' };
  const rest = nodes(false).filter((x) => !['b.1', 'b.3'].includes(x.id));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s = { seq: m.seq, at: m.at, start: T0, length: END, next: null, nodes: [...rest, ...at(1, asleep), ...at(3)], samples: [], carryChanges: [],
      timeline: { from: T0, transitions: [{ at: zombie.at, nodes: at(3, zombie), removed: [], samples: [] }, { at: awake.at, nodes: at(1, awake), removed: [], samples: [] }] } } as unknown as Seeked;
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const h = new V2History('/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' }, undefined, new CarriedParts({ apply: () => {} })), from = T0 / TICK_US;
  const chunks = await h.chunks(from, from + (END - 2 * S) / TICK_US, 20), ids = new Set(chunks.flatMap((c) => Object.keys((c.take as { tracks: object }).tracks)));
  const says = (b: string, t: number) => pastDoing(h, { id: `s_${b}`, entityId: [...ids].find((e) => e.startsWith(`v2_${b}`))! }, 'idle', from + t / DT, DT);
  assert.deepEqual([1, 5, 7].map((t) => says('b_1', t)), ['Asleep', 'Asleep', 'Standing around'], 'asleep since before the bundle, awake at 6 s');
  assert.deepEqual([1, 5, 7].map((t) => says('b_3', t)), ['Standing around', 'Zombie', 'Zombie'], 'a zombie from 3 s on');
  assert.equal(says('b_2', 5), 'Standing around', 'its record says nothing');
  h.stop();
});
