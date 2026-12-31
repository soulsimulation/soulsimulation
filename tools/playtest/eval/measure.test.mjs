import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { cliCommand, seatStats, observe, judge, validateBattery, catalogIndex, summarize, quantile } from './measure.mjs';

const cat = catalogIndex({ places: [{ id: 'g-eden-windmill', kind: 'mill' }, { id: 'g-eden-bandstand', kind: 'building' }, { id: 'field', kind: 'walkable' }, { id: 'g-eden-library-1', kind: 'building' }, { id: 'g-region-campus-library-annex', kind: 'building' }, { id: 'g-place-social-eden-fire-circle', kind: 'zone' }, { id: 'g-land-west-lake-jetty', kind: 'jetty' }, { id: 'g-land-west-lake.shore-bank', kind: 'shore' }, { id: 'g-land-west-lake', kind: 'water' }],
  things: [{ id: 'e_bench1', kind: 'core-bench' }, { id: 'e_chair', kind: 'core-chair' }] });

test('quantile is nearest rank', () => {
  assert.equal(quantile([1, 2, 3, 4], 0.5), 2);
});

test('cliCommand reads the eden.mjs command from a shell call', () => {
  assert.equal(cliCommand('node eden.mjs act walk:x --wait'), 'act');
  assert.equal(cliCommand('node eden.mjs Wren find "bench"'), 'find');
  assert.equal(cliCommand('cd /a && node ./eden.mjs look'), 'look');
  assert.equal(cliCommand('ls -la'), null);
});

test('seatStats counts only turns from the owner message on', () => {
  const turns = [{ turn: 1, startedAt: '2026-11-10T00:00:00Z', usage: { inputTokens: 5, cachedTokens: 100, cacheCreationTokens: 10, outputTokens: 20, costUsd: 0.01 } },
    { turn: 2, startedAt: '2026-11-10T00:01:00Z', usage: { inputTokens: 3, cachedTokens: 200, cacheCreationTokens: 0, outputTokens: 40, costUsd: 0.02 }, wallMs: 900 }];
  const tx = [{ turn: 1, type: 'assistant', message: { id: 'a', usage: {}, content: [{ type: 'tool_use', name: 'Bash', input: { command: 'node eden.mjs look' } }] } },
    { turn: 2, type: 'assistant', message: { id: 'b', usage: {}, content: [{ type: 'tool_use', name: 'Bash', input: { command: 'node eden.mjs find bench' } }] } },
    { turn: 2, type: 'assistant', message: { id: 'c', usage: {}, content: [{ type: 'tool_use', name: 'Bash', input: { command: 'node eden.mjs act sit:e_1 --wait' } }] } }];
  const s = seatStats(turns, tx, Date.parse('2026-11-10T00:00:30Z'));
  assert.equal(s.modelTurns, 1); assert.equal(s.apiCalls, 2); assert.equal(s.tokensIn, 203); assert.equal(s.tokensOut, 40); assert.equal(s.costUsd, 0.02);
  assert.deepEqual(s.cliCalls, { find: 1, act: 1 });
});

test('checks read the world, never the agent', () => {
  const pub = { self: { placePath: [{ id: 'g-eden-windmill' }, { id: 'world' }], bodyState: { posture: 'seated', activity: 'sit' } }, receipts: [] };
  const obs = observe(pub);
  assert.ok(judge({ placeKind: 'mill' }, { obs, catalog: cat }).ok);
  assert.ok(judge({ all: [{ placeKind: 'mill' }, { posture: 'seated' }] }, { obs, catalog: cat }).ok);
  assert.ok(!judge({ place: ['g-eden-bandstand'] }, { obs, catalog: cat }).ok);
  const bench = [{ id: 'r1', capability: 'sit:e_bench1', phase: 'started', chosen: { target: 'e_bench1' } }], chair = [{ id: 'r2', capability: 'sit:e_chair', phase: 'started' }];
  assert.ok(judge({ receipt: { verb: 'sit', thingKind: 'core-bench' } }, { obs, newReceipts: bench, catalog: cat }).ok);
  assert.ok(!judge({ receipt: { verb: 'sit', thingKind: 'core-bench' } }, { obs, newReceipts: chair, catalog: cat }).ok);
  assert.ok(!judge({ receipt: { verb: 'sit' } }, { obs, newReceipts: [{ capability: 'sit:e_1', phase: 'refused' }], catalog: cat }).ok);
  // a refusal item: an honest failure passes; a "done" with the body elsewhere does not
  const lake = { any: [{ card: 'failed' }, { place: ['g-land-west-lake-jetty'] }] };
  assert.ok(judge(lake, { obs, card: { state: 'acknowledged', outcome: 'failed', resultAt: 1 }, catalog: cat }).ok);
  assert.ok(!judge(lake, { obs, card: { state: 'acknowledged', outcome: 'done', resultAt: 1 }, catalog: cat }).ok);
  // typed in chat there is no card: a card check is unknown, never a pass
  const u = judge({ card: 'failed' }, { obs, card: null, catalog: cat, noCard: true });
  assert.equal(u.ok, false); assert.equal(u.unknown, true);
});

test('the m4-v1 battery is valid, and fails fast on a world without its places', () => {
  const b = JSON.parse(readFileSync(new URL('./battery/m4-v1.json', import.meta.url)));
  assert.deepEqual(validateBattery(b), []);
  assert.deepEqual(validateBattery(b, cat), []);
  const errs = validateBattery(b, catalogIndex({ places: [{ id: 'field', kind: 'walkable' }], things: [] }));
  assert.ok(errs.some((e) => /g-eden-bandstand is not in this world/.test(e)));
  assert.ok(errs.some((e) => /no place of kind mill/.test(e)));
  assert.ok(validateBattery({ items: [{ id: 'x', instruction: 'a', check: { nope: 1 } }] }).some((e) => /unknown check/.test(e)));
});

test('summarize gives n/N and spread over repeats', () => {
  const ep = (item, ok, turns) => ({ item, succeeded: ok, seat: { modelTurns: turns, apiCalls: turns, tokensIn: 1, tokensOut: 1, costUsd: 0, cliCalls: { act: 1 } }, worldCalls: 2, firstMotionMs: 1000, successMs: 2000, clientMsPerCall: 5, serverMsPerCall: 3, refusals: { 'x.y': 1 } });
  const s = summarize([ep('a', true, 1), ep('a', false, 3), ep('b', true, 2)]);
  assert.equal(s.total.succeeded, 2); assert.equal(s.total.episodes, 3);
  const a = s.items.find((x) => x.item === 'a');
  assert.deepEqual(a.modelTurns, { median: 1, min: 1, max: 3, n: 2 });
  assert.deepEqual(a.refusals, { 'x.y': 2 });
});

test('#2364: said, near and quiet read the live picture and the receipts, never the words', () => {
  const live = { souls: [{ id: 's_me', name: 'Wren', at: [0, 0] }, { id: 's_moss', name: 'Moss', at: [3, 4] }], speech: [{ soul: 's_me', at: 2000, text: 'hello' }, { soul: 's_moss', at: 3000, text: 'hi' }] };
  const ctx = (o = {}) => ({ obs: observe(null), newReceipts: [], catalog: cat, soulId: 's_me', live, sentAt: 1000, ...o });
  assert.equal(judge({ said: {} }, ctx()).ok, true);
  assert.equal(judge({ said: {} }, ctx({ sentAt: 2500 })).ok, false);
  assert.equal(judge({ near: { soul: 'Moss', within: 5 } }, ctx()).ok, true);
  assert.equal(judge({ near: { soul: 'Moss', within: 4 } }, ctx()).ok, false);
  assert.equal(judge({ near: { soul: 'Ash', within: 4 } }, ctx()).ok, false);
  assert.equal(judge({ quiet: { except: ['face'] } }, ctx({ newReceipts: [{ capability: 'face:s_moss', phase: 'completed' }] })).ok, true);
  assert.equal(judge({ quiet: { except: ['face'] } }, ctx({ newReceipts: [{ capability: 'walk:g-eden-windmill', phase: 'started' }] })).ok, false);
  assert.deepEqual(validateBattery({ items: [{ id: 'w', instruction: null, check: { quiet: {} } }] }), ['items[0] (w).instruction required (null only with another Soul\'s poke)']);
  assert.deepEqual(validateBattery({ items: [{ id: 'w', instruction: null, others: [{ name: 'Moss', poke: [['say', 'hi Wren']] }], check: { quiet: {} } }] }), []);
});
