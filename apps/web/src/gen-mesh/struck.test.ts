// #10095: a sound tied to a named event is heard once each time its event comes, at its thing. The wind chime's own
// entry, its rings as the stream's parts tell them (`rings` set one higher), and the looks the sound layer takes.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { WorldFacts } from '../camera/world-facts.ts';
import type { NodeRec, PartRec } from '../v2-engine/source/source.ts';
import { falloff, specsOf } from './sound-plan.ts';
import { strikesDue, strikesOf, type Struck } from './struck.ts';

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
  const out: Struck[] = []; let last: number | null = null;
  for (let t = from; t <= to; t += 100_000) { out.push(...strikesDue(f.struck(), last, t)); last = t; }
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
  assert.deepEqual(strikesDue(f.struck(), null, 2_000_000), [], 'the first look of the sound layer');
  assert.deepEqual(strikesDue(f.struck(), 1_000_000, 9_000_000), [], 'a tab that slept');
  assert.deepEqual(strikesDue(f.struck(), 2_000_000, 1_600_000), [], 'a step back');
});

test('an effect that sets a value strikes on that value alone', () => {
  const entry = { state: { on: { n: 30 } }, looks: { table: [{ do: 'sound', sound: 'bell', mode: 'once', event: 'rang', level: 500, reach_mm: 9000 }] },
    forms: { ring: { effects: [{ change: 'set', field: 'on', to: true, event: 'rang' }] }, still: { effects: [{ change: 'set', field: 'on', to: false, event: 'stilled' }] } } };
  assert.deepEqual(strikesOf(entry).map((s) => [s.field, s.to]), [[30, 1]]);
  const f = garden(Buffer.from(JSON.stringify(entry)));
  f.part(part(1, [{ at: 1_200_000, node: 'c1', field: 30, to: 1 }, { at: 1_800_000, node: 'c1', field: 30, to: 0 }]));
  assert.deepEqual(f.struck().map((s) => s.at), [1_200_000]);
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
