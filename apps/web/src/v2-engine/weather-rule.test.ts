import test from 'node:test';
import assert from 'node:assert/strict';
import { skyFields } from './source/sky-record.ts';
import { ruleLine, ruleOf, setWeatherRule, subscribeWeatherRule, weatherRule } from './weather-rule.ts';
import { WorldState } from './world-state.ts';

/** The world node's sky fields as the reader worker posts them, its rule's row `[name, module]` or none. */
const sky = (row: unknown[] | null, since: number | bigint = 5_000_000n) =>
  structuredClone(skyFields(new Map<number, unknown>([[60, 86_400], [170, new Map<number, unknown>([[1, new Map(row ? [[1, row]] : [])], [2, since]])]])))!;
const RAIN = ['rule:evening_rain', new Uint8Array([0x12, 32, 7])];

test('#11040: the weather\'s rule is read off the world\'s own node, and told in one line from the moment it was set', () => {
  const rule = ruleOf(sky(RAIN));
  assert.deepEqual(rule, { name: 'evening_rain', since: 5_000_000 });
  const line = 'The weather here comes from a rule of this world\'s creator: evening rain.';
  assert.deepEqual([ruleLine(rule, null), ruleLine(rule, 5_000_000), ruleLine(rule, 4_999_999)], [line, line, null]);
  assert.equal(ruleLine(null, null), null);
});

test('a world without one, one that was cleared and a name no rule can have give no line', () => {
  for (const s of [undefined, null, skyFields(new Map([[60, 86_400]])), sky(null), sky(['evening_rain', new Uint8Array(1)]), sky(['rule:<b>x</b>', new Uint8Array(1)]), sky([7])]) assert.equal(ruleOf(s), null);
});

test('the page\'s world state tells it, and tells it once', () => {
  const world = new WorldState(), told: (string | null)[] = [], stop = subscribeWeatherRule(() => told.push(weatherRule()?.name ?? null));
  const says = (row: unknown[] | null) => world.receive({ t: 'snapshot', s: { nodes: [{ id: 'w-0', kind: 'souls:place', parent: null, sky: sky(row) }], removed: [] } } as never);
  says(null); says(RAIN); says(RAIN); says(null);
  assert.deepEqual(told, ['evening_rain', null]);
  stop(); setWeatherRule(sky(RAIN));
  assert.equal(told.length, 2);
});
