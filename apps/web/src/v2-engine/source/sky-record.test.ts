// The world node's sky fields as the page's reader takes them (V19c #3521, #3695): each under its own number, plain.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { F, skyFields } from './sky-record.ts';

const HOUR = 3_600_000_000n;

test('A1: the sky date, palette, mist and strike are read at their own field numbers, as plain numbers; the clock\'s 66 to 68 are not among them', () => {
  const read = skyFields(new Map<number, unknown>([[60, 86_400n], [61, 0n], [62, [[0n, -5n * HOUR]]], [66, 5n], [67, 7n], [68, [1n, 1n]],
    [69, [1n, 2n, 3n]], [75, 'souls:clear'], [88, [6n, 5n]], [89, 'souls:eden-summer'], [90, [6n * HOUR, 2n * HOUR, 100n]], [91, 9n * HOUR]]));
  assert.deepEqual(read, { [F.dayS]: 86_400, [F.origin]: 0, [F.offsets]: [[0, -5 * Number(HOUR)]], [F.strike]: [1, 2, 3], [F.weather]: 'souls:clear',
    [F.skyDate]: [6, 5], [F.palette]: 'souls:eden-summer', [F.mist]: [6 * Number(HOUR), 2 * Number(HOUR), 100], [F.skyHour]: 9 * Number(HOUR) });
});

test('a node with neither a calendar nor a light is not the world\'s: no sky is read from it', () => {
  assert.equal(skyFields(new Map<number, unknown>([[75, 'souls:rain'], [89, 'souls:mars-desert']])), undefined);
  assert.deepEqual(skyFields(new Map<number, unknown>([[F.light, 'souls:day']])), { [F.light]: 'souls:day' });
});
