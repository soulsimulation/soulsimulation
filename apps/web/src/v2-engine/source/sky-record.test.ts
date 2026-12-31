// The world's sky as its record holds it (V19c #3521, #3695): each setting under its own field number, a malformed one none.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { F, readSky, skyFields } from './sky-record.ts';

const HOUR = 3_600_000_000;
const CALENDAR = { [F.dayS]: 86_400, [F.origin]: 0, [F.offsets]: [[0, 0]] };

test('A1: the record reads the sky date, palette and mist; malformed ones read as none', () => {
  const eden = skyFields(new Map<number, unknown>([[F.dayS, 86_400], [F.origin, Date.UTC(2026, 10, 19, 5) * 1000], [F.offsets, [[0, -5 * HOUR]]],
    [F.weather, 'souls:clear'], [F.skyDate, [6, 5]], [F.palette, 'souls:eden-summer'], [F.mist, [6.5 * HOUR, 2.5 * HOUR, 100]]]))!;
  const r = readSky(eden)!;
  assert.deepEqual([r.skyDate, r.palette, r.mist], [[6, 5], 'souls:eden-summer', [6.5 * HOUR, 2.5 * HOUR, 100]]);
  const bad = readSky({ ...CALENDAR, [F.skyDate]: [2, 30], [F.mist]: [25 * HOUR, HOUR, 50] })!;
  assert.deepEqual([bad.skyDate, bad.palette, bad.mist], [null, null, null]);
});

test('the record reads the strike and the sky settings at their own field numbers, apart from the clock (66 to 68)', () => {
  const r = readSky({ ...CALENDAR, [F.strike]: [1, 2, 3], [F.palette]: 'souls:mars-desert', 66: 5, 67: 7, 68: [1, 1] });
  assert.deepEqual(r?.strike, [1, 2, 3]);
  assert.equal(r?.palette, 'souls:mars-desert', 'the clock\'s 67 is not the palette');
  assert.equal(r?.skyDate, null);
  assert.deepEqual(readSky({ ...CALENDAR, [F.strike]: [1, 'x', 3] })?.strike, null);
});
