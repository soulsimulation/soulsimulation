// #11039: the subtitles come as a part of their own. One that does not come is no reason to load the page anew, and is asked for again.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { ALONE } from '../src/app-cdn.ts';
import { loadSubtitles, subtitlesPiece, type SubtitlesPiece } from '../src/subtitles-load.ts';

test('the subtitles do not come: the page goes on without them; the next time they are asked for they are there', async () => {
  const alive = setInterval(() => {}, 100), error = new Error('offline'), part = { Subtitles: () => null } as unknown as SubtitlesPiece; let asked = 0; try {
    const wait = loadSubtitles(async () => { asked++; throw error; }); assert.equal(loadSubtitles(), wait, 'asked for once'); assert.equal(await wait, null);
    assert.equal(asked, 2, 'tried once more'); assert.equal(subtitlesPiece(), null); assert.ok((globalThis as unknown as Record<string, WeakSet<object>>)[ALONE].has(error), 'the page is not loaded anew for it');
    assert.equal(await loadSubtitles(async () => part), part); assert.equal(subtitlesPiece(), part);
  } finally { clearInterval(alive); }
});
