// #10095: a sound tied to a named event is heard once each time its event comes, at its thing. The wind chime's own
// entry, its rings as the stream's parts tell them (`rings` set one higher), and the looks the sound layer takes.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { WorldFacts } from '../camera/world-facts.ts';
import type { NodeRec, PartRec } from '../v2-engine/source/source.ts';
import { falloff, specsOf } from './sound-plan.ts';
import { Strikes, strikesOf, type Struck } from './struck.ts';

const KINDS = new URL('../../../../content/kinds/', import.meta.url), Q = 2 ** 30;
const chime = readFileSync(new URL('music/wind_chime.json', KINDS));
const node = (id: string, kind: string, parent: string | null, extra: Partial<NodeRec> = {}): NodeRec => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, ...extra });
const part = (n: number, happened: PartRec['happened'] = [], nodes: NodeRec[] = []): PartRec => ({ number: n, from: n * 1e6, to: (n + 1) * 1e6, nodes, removed: [], samples: [], hash: true, happened });
const garden = (entry: Uint8Array = chime) => {
  const f = new WorldFacts();
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', null), node('k1', 'souls:kind@1', null, { defines: 'eden:wind_chime@9', entry }), node('c1', 'eden:wind_chime@9', 'ground', { pos: [4_000_000, 0, 2_000_000] })] });
  return f;
};
const ring = (at: number, to: number) => ({ at, node: 'c1', field: 28, to });
/** What the sound layer hears of `f`, looking every 100 ms of world time from `from` to `to` (µs). */
const heard = (f: WorldFacts, from: number, to: number) => {
  const ear = new Strikes(), out: Struck[] = [];
  for (let t = from; t <= to; t += 100_000) out.push(...ear.due(f.struck(), t));
  return out;
};

test('the wind chime is heard once a ring, at its place, as loud as its row says and not out of its reach', () => {
  const f = garden();
  assert.deepEqual(specsOf({ components: {}, make: { args: { looks_table: JSON.parse(String(chime)).looks.table } } } as never), [], 'no lasting sound: only its event\'s');
  f.part(part(1, [ring(1_500_000, 1)]));
  const one = heard(f, 1_000_000, 3_000_000);
  assert.deepEqual(one.map((s) => [s.at, s.place, s.sounds.map((h) => [h.sound, h.volume_permille, h.reach_mm])]), [[1_500_000, [4, 0, 2], [['chime', 350, 10000]]]]);
  f.part(part(3, [ring(3_200_000, 2), ring(3_900_000, 3)]));
  assert.deepEqual(heard(f, 3_000_000, 5_000_000).map((s) => s.at), [3_200_000, 3_900_000], 'two rings, twice');
  assert.ok(falloff(1, 10, 0.35) > 0 && falloff(10, 10, 0.35) === 0);
});

test('a ring from before the page listened, over a jump, or of another field or thing is not heard', () => {
  const f = new WorldFacts();
  f.part(part(0, [ring(500_000, 1)], [node('ground', 'eden:ground@1', null), node('k1', 'souls:kind@1', null, { defines: 'eden:wind_chime@9', entry: chime }), node('c1', 'eden:wind_chime@9', 'ground')]));
  assert.deepEqual(f.struck(), [], 'the first look');
  f.part(part(1, [ring(1_500_000, 2), { at: 1_600_000, node: 'c1', field: 29, to: 1 }, { at: 1_600_000, node: 'ground', field: 28, to: 1 }, { at: 1_700_000, node: 'c1', name: 'souls:effect' }]));
  assert.deepEqual(f.struck().map((s) => s.at), [1_500_000]);
  assert.deepEqual(new Strikes().due(f.struck(), 2_000_000), [], 'the first look of the sound layer');
  const slept = new Strikes(); slept.due([], 1_000_000);
  assert.deepEqual(slept.due(f.struck(), 9_000_000), [], 'a tab that slept');
});

test('a ring whose part comes after its moment was shown is heard, once', () => {
  const f = garden(), ear = new Strikes();
  assert.deepEqual(ear.due(f.struck(), 2_400_000), []);
  f.part(part(1, [ring(1_500_000, 1), ring(2_600_000, 2)]));
  assert.deepEqual(ear.due(f.struck(), 2_500_000).map((s) => s.at), [1_500_000], 'a second late');
  assert.deepEqual(ear.due(f.struck(), 2_500_000), []);
  assert.deepEqual(ear.due(f.struck(), 2_700_000).map((s) => s.at), [2_600_000]);
  assert.deepEqual(ear.due(f.struck(), 1_000_000), [], 'nor again after a step back');
  assert.deepEqual(ear.due(f.struck(), 2_700_000), []);
});

test('an effect that sets a value strikes on that value alone', () => {
  const entry = { state: { on: { n: 30 } }, looks: { table: [{ do: 'sound', sound: 'bell', mode: 'once', event: 'rang', level: 500, reach_mm: 9000 }] },
    forms: { ring: { effects: [{ change: 'set', field: 'on', to: true, event: 'rang' }] }, still: { effects: [{ change: 'set', field: 'on', to: false, event: 'stilled' }] } } };
  assert.deepEqual(strikesOf(entry).map((s) => [s.field, s.to, s.sounds.length]), [[30, 1, 1], [30, 0, 0]]);
  const f = garden(Buffer.from(JSON.stringify(entry)));
  f.part(part(1, [{ at: 1_200_000, node: 'c1', field: 30, to: 1 }, { at: 1_800_000, node: 'c1', field: 30, to: 0 }]));
  assert.deepEqual(f.struck().map((s) => s.at), [1_200_000]);
});

test('what the record cannot tell apart sounds nothing: two events of one change, a word, an argument, a transfer, a draw', () => {
  const row = (event: string, sound: string) => ({ do: 'sound', sound, mode: 'once', event, level: 500, reach_mm: 9000 });
  const of = (...effects: object[]) => strikesOf({ state: { n: { n: 30 }, m: { n: 31 } }, looks: { table: [row('a', 'bell'), row('a2', 'bell'), row('b', 'chime')] },
    forms: Object.fromEntries(effects.map((e, i) => [`f${i}`, { effects: [e] }])) }).map((s) => [s.to, s.sounds.map((h) => h.sound).join()]);
  const by = (event?: string) => ({ change: 'set', field: 'n', by: 1, event }), a = by('a');
  assert.deepEqual(of(a), [[null, 'bell']]);
  assert.deepEqual(of(a, by('a2')), [[null, 'bell']], 'they sound alike');
  assert.deepEqual(of(a, by('b')), []);
  assert.deepEqual(of(a, by('silent')), []);
  assert.deepEqual(of({ change: 'set', field: 'n', to: 'waltz', event: 'a' }), [], 'a word');
  assert.deepEqual(of({ change: 'set', field: 'n', to: { arg: 'which' }, event: 'a' }), [], 'an argument');
  assert.deepEqual(of(a, { change: 'set', field: 'n', to: { arg: 'which' }, event: 'a' }), []);
  assert.deepEqual(of(a, { change: 'transfer', field: 'n', from: 'this', into: 'this', into_field: 'm', amount: 1, event: 'a' }), []);
  assert.deepEqual(of(a, { change: 'draw', outcomes: [{ name: 'x', weight: 1, event: 'a', set: [{ field: 'n', to: 3 }] }] }), []);
  assert.deepEqual(of({ change: 'timer', form: 'f0', after_us: 1, event: 'a' }), []);
  // put back to 0: a set to that value, and not one more
  assert.deepEqual(of(a, { change: 'set', field: 'n', to: 0, event: 'reset' }), [[0, ''], [null, 'bell']]);
});

test('every shipped kind with a sound tied to an event has a set the page can hear it by', () => {
  const silent: string[] = []; let n = 0;
  for (const file of readdirSync(KINDS, { recursive: true }) as string[]) {
    if (!file.endsWith('.json')) continue;
    const e = JSON.parse(readFileSync(new URL(file, KINDS), 'utf8')), events = (e.looks?.table ?? []).filter((r: { do: string; event?: string }) => r.do === 'sound' && r.event !== undefined);
    if (!events.length) continue; n++;
    if (!strikesOf(e).length) silent.push(e.kind);
  }
  assert.ok(n > 0); assert.deepEqual(silent, []);
});
