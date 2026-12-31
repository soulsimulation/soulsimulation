// #11962: the replica's memory grows once for a world's first file (room.ts), and a replica that refuses or cannot be asked is left as it is.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { roomFor, takeRoom } from './room.ts';

test('the room follows the world: Eden\'s, a small world\'s, and what each came to when nothing was taken before', () => {
  const MB = 1e6;
  for (const [file, records, came] of [[9_411_616, 11_021, 180.7], [2_194_514, 3947, 54.2], [5_435_383, 201, 34.8], [11_010_718, 759, 70.9]] as const) {
    const room = roomFor(file, records) / MB; assert.ok(came <= room && came > room * 0.88, `${file}: ${room} MB for ${came}`);
  }
  const few = roomFor(9_411_616, 11_021, true) / MB; assert.ok(121.7 <= few && few < 125, `Eden read in batches came to 121.7 MB: ${few}`);
  assert.ok(roomFor(20_000, 12) < MB, 'a world with next to nothing in it takes next to nothing');
});
test('it is taken in one step and given back to the replica\'s own allocator', () => {
  const told: unknown[] = []; takeRoom({ __wbindgen_malloc: (n: number, a: number) => { told.push(['take', n, a]); return 64; }, __wbindgen_free: (p: number, n: number, a: number) => { told.push(['back', p, n, a]); } }, 5e6);
  assert.deepEqual(told, [['take', 5e6, 1], ['back', 64, 5e6, 1]]);
});
test('refused, or a replica that cannot be asked: nothing happens', () => {
  let back = 0; takeRoom({ __wbindgen_malloc() { throw new Error('unreachable'); }, __wbindgen_free() { back++; } }, 5e6); assert.equal(back, 0);
  for (const x of [undefined, null, {}, { memory: {} }]) takeRoom(x, 5e6);
});
