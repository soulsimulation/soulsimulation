import test from 'node:test';
import assert from 'node:assert/strict';
import { skyFields } from './source/sky-record.ts';
import { ruleLine, ruleOf, rulesLine, rulesOf, setWeatherRule, subscribeWeatherRule, weatherRule, worldRules } from './weather-rule.ts';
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

/** The same fields with all of the world's rules, `rows` by their number. */
const ruled = (rows: [number, unknown][]) => structuredClone(skyFields(new Map<number, unknown>([[60, 86_400], [170, new Map<number, unknown>([[1, new Map(rows)], [2, 5_000_000n]])]])))!;
const HASH = new Uint8Array([0x12, 32, 7]), PACE = ['rule:rain_pace', HASH, 7_000_000n], ACT = ['rule:one-each', HASH, 9_000_000];

test('every rule of its own is read, each with its own time, and told in one line; a number this page does not know is passed over', () => {
  const rules = rulesOf(ruled([[1, RAIN], [2, PACE], [3, ACT], [4, ['rule:tomorrow', HASH, 1]]]));
  assert.deepEqual(rules, [{ on: 1, name: 'evening_rain', since: 5_000_000 }, { on: 2, name: 'rain_pace', since: 7_000_000 }, { on: 3, name: 'one-each', since: 9_000_000 }]);
  assert.equal(rulesLine(rules), 'This world has rules of its own: the weather (“evening rain”), how fast everybody goes (“rain pace”), what may be done (“one each”).');
  assert.equal(rulesLine(rulesOf(ruled([[3, ACT]]))), 'This world has rules of its own: what may be done (“one each”).');
  assert.equal(ruleOf(ruled([[2, PACE]])), null, 'a pace is no weather');
  for (const bad of [[], [[2, 'rule:x']], [[2, ['rule:<b>x</b>', HASH, 1]]], [[3, [`rule:${'x'.repeat(41)}`, HASH, 1]]]]) assert.equal(rulesLine(rulesOf(ruled(bad as [number, unknown][]))), null);
});

test('a change of the pace alone is told, and the weather\'s line is not made again for it', () => {
  setWeatherRule(ruled([[1, RAIN]]));
  const weather = weatherRule(), all = worldRules(); let told = 0; const stop = subscribeWeatherRule(() => told++);
  setWeatherRule(ruled([[1, RAIN]])); assert.deepEqual([told, worldRules()], [0, all]);
  setWeatherRule(ruled([[1, RAIN], [2, PACE]]));
  assert.deepEqual([told, weatherRule() === weather, worldRules().length], [1, true, 2]);
  setWeatherRule(ruled([])); assert.deepEqual([told, weatherRule(), worldRules().length], [2, null, 0]);
  stop();
});
