// A page that goes out as a live stream (the stream tool's `?onair=1`): no line on it asks a visitor to press, open or reload something.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/start/on-air.test.ts
import test from 'node:test';
import assert from 'node:assert/strict';
import { hintDue } from '../camera/SceneLine.tsx';
import { plainPage } from '../souls/StrangerLine.tsx';
import { tellsViewer } from './drawn-part.ts';
import { onAir } from './on-air.ts';

test('a live stream shows none of the lines for a visitor: a missing part, "Get a Soul", the keys for scenes; a visitor\'s own page shows each', () => {
  const at = { search: '' }; Object.assign(globalThis, { window: Object.assign(globalThis, { self: globalThis, top: globalThis }), location: at });
  const fresh = { getItem: () => null }, lines = (search: string) => { at.search = search; return [tellsViewer({ search, framed: false }), plainPage(), hintDue(fresh, search)]; };
  for (const search of ['', '?camera=orbit', '?onairs=1']) assert.deepEqual(lines(search), [true, true, true], search);
  for (const search of ['?onair=1', '?camera=orbit&onair=1']) { assert.ok(onAir(search)); assert.deepEqual(lines(search), [false, false, false], search); }
});

test('the keys for scenes are told once in a browser, and never where that cannot be kept', () => {
  assert.equal(hintDue({ getItem: () => '1' }, ''), false); assert.equal(hintDue(null, ''), false);
});
