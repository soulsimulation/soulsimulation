// #6357: the history reader keeps answers, never failures (history-keep.ts).
import { mock, test } from 'node:test';
import assert from 'node:assert/strict';
import { dayKeeper, lastKept, named, once } from './history-keep.ts';
import { lateWords } from './history-nodes.ts';

test('once: a load that fails is not kept, so the next call loads again and that answer is kept', async () => {
  let calls = 0;
  const get = once(async () => { if (++calls === 1) throw new Error('503'); return 'header'; });
  await assert.rejects(get(), /503/);
  assert.equal(await get(), 'header', 'the second call reads again');
  assert.equal(await get(), 'header');
  assert.equal(calls, 2, 'kept once it succeeded');
});

test('once: callers while a load is under way share it; a load that throws at once is a rejection, not a throw', async () => {
  let calls = 0;
  const get = once(async (x: number) => { calls++; return x; });
  const [a, b] = await Promise.all([get(1), get(2)]);
  assert.deepEqual([a, b, calls], [1, 1, 1], 'the call that starts the load gives its arguments');
  let n = 0;
  const bad = once((): Promise<number> => { if (++n === 1) throw new Error('no'); return Promise.resolve(n); });
  await assert.rejects(bad(), /no/);
  assert.equal(await bad(), 2);
});

test('dayKeeper: a past day\'s index that fails once is asked again, then kept', async () => {
  let calls = 0;
  const day = dayKeeper(async (d: number) => { if (++calls === 1) throw new Error('503'); return [[d]]; }, () => 0);
  await assert.rejects(day(3, 10), /503/);
  assert.deepEqual(await day(3, 10), [[3]], 'asked again after the failure');
  assert.deepEqual(await day(3, 10), [[3]]);
  assert.equal(calls, 2, 'kept once it resolved');
});

test('dayKeeper: a past day that has no index (404, a true "none") is asked once', async () => {
  let calls = 0;
  const day = dayKeeper(async () => { calls++; return null; }, () => 0);
  assert.equal(await day(3, 10), null);
  assert.equal(await day(3, 10), null);
  assert.equal(calls, 1);
});

test('dayKeeper: today\'s index is kept five seconds, then read again', async () => {
  let calls = 0, clock = 0;
  const day = dayKeeper(async () => ++calls, () => clock);
  assert.equal(await day(10, 10), 1);
  clock = 4999;
  assert.equal(await day(10, 10), 1, 'within five seconds: kept');
  clock = 5000;
  assert.equal(await day(10, 10), 2, 'after: read again');
});

test('lastKept: one answer, by its name, until another is read, its time is over or it failed', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  const last = lastKept<string>(60_000);
  let reads: string[] = [];
  const read = (key: string) => last(key, async () => { reads.push(key); if (key === 'bad') throw new Error('503'); return `read ${key}`; });
  assert.equal(last('a'), undefined, 'nothing read yet');
  assert.equal(await read('a'), 'read a');
  assert.equal(await read('a'), 'read a');
  assert.equal(await last('a'), 'read a');
  assert.equal(last('b'), undefined, 'a question does not let the kept one go');
  assert.equal(await read('b'), 'read b');
  assert.equal(last('a'), undefined, 'one only');
  assert.deepEqual(reads, ['a', 'b']);
  mock.timers.tick(59_999); assert.equal(await last('b'), 'read b', 'asked for: kept a minute more');
  mock.timers.tick(59_999); assert.equal(await last('b'), 'read b');
  mock.timers.tick(60_000); assert.equal(last('b'), undefined);
  reads = [];
  await assert.rejects(read('bad'), /503/); await assert.rejects(read('bad'), /503/);
  assert.deepEqual(reads, ['bad', 'bad'], 'a failure is not kept');
  mock.timers.reset();
});

test('#10267: an index that names a copy the world has let go is read again, once, and what it names now is read', async () => {
  let served = { day: 9, key: 'old' }, reads: string[] = [], indexes = 0;
  const kept = new Set(['old']);
  const day = dayKeeper(async () => { indexes++; return served; }, () => 0);
  const seek = () => named(() => day(9, 10), async (key) => { reads.push(key); if (!kept.has(key)) throw new Error('404'); return `read ${key}`; }, day.forget);
  assert.deepEqual(await seek(), { found: served, read: 'read old' });
  // the past day's index is kept for good; its last minute has been written anew since
  served = { day: 9, key: 'new' }; kept.delete('old'); kept.add('new'); reads = [];
  assert.deepEqual(await seek(), { found: served, read: 'read new' });
  assert.deepEqual([reads, indexes], [['old', 'new'], 2]);
  // nothing there at all: told, after one more look, and asked for again by the next seek
  kept.clear(); reads = [];
  await assert.rejects(seek(), /404/);
  assert.deepEqual([reads, indexes], [['new', 'new'], 3]);
  assert.equal(await named(async () => null, async () => 1, day.forget), null);
});

test('#10251: a bundle with records older than the one before them says so once, with the first one\'s number', () => {
  const said = new Set<string>();
  assert.equal(lateWords(said, 'b1', undefined), null, 'nothing late, nothing said');
  assert.match(lateWords(said, 'b1', [2, 23587]) ?? '', /^history: 2 of the records in b1 .*record 23587/);
  assert.equal(lateWords(said, 'b1', [2, 23587]), null, 'a second look at the same minute says nothing');
  assert.match(lateWords(said, 'b2', [1, 9]) ?? '', /b2/);
});
