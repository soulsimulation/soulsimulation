// #10212: the cover of a world goes once the graphics card is through with the picture under it.
import test, { mock } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import type { Entity, StoredDef } from '@souls/world-compiler';
import { arrivalMark } from '../arrival-marks.ts';
import { arrivalGate, assetShown, planEager } from '../gen-mesh/lazy-assets.ts';
import { PictureThrough, THROUGH_MS } from './picture-through.ts';

/** A graphics card that is through with what it was given only when the test says so. */
const card = () => {
  const c = { done: false, lost: false, fences: 0, left: 0 };
  const gl = { SYNC_GPU_COMMANDS_COMPLETE: 1, SYNC_STATUS: 2, UNSIGNALED: 3, fenceSync: () => { if (c.lost) return null; c.fences++; c.left++; return {}; }, deleteSync: () => { c.left--; }, flush() {}, isContextLost: () => c.lost, getSyncParameter: () => c.done ? 4 : 3 };
  return Object.assign(c, { gl: gl as unknown as WebGL2RenderingContext });
};

test('a picture handed over is not a picture seen: it counts once the card is through with it', () => {
  const c = card(), p = new PictureThrough(c.gl); assert.equal(p.waits(0), false, 'nothing drawn yet: nothing to wait for'); assert.equal(p.seen, -1);
  p.drawn(0, 0); assert.equal(p.waits(10), true); assert.equal(p.seen, -1); p.drawn(2, 20); assert.equal(c.fences, 1, 'one at a time');
  c.done = true; assert.equal(p.waits(1900), false); assert.equal(p.seen, 0, 'with what stood in it, not with what came since');
  p.drawn(0, 1950); assert.equal(c.fences, 1, 'the same picture is not asked for again'); c.done = false; p.drawn(2, 2000); assert.equal(p.waits(2010), true); c.done = true; assert.equal(p.waits(2020), false); assert.equal(p.seen, 2); assert.equal(c.left, 0);
});

test('where the signal never comes, or the context is gone, the page opens all the same and asks no second time', () => {
  const never = card(), p = new PictureThrough(never.gl); p.drawn(0, 100); assert.equal(p.waits(99 + THROUGH_MS), true); assert.equal(p.waits(100 + THROUGH_MS), false); assert.equal(p.seen, Infinity);
  p.drawn(5, 9000); assert.equal(never.fences, 1); assert.equal(p.waits(9001), false);
  const gone = card(), q = new PictureThrough(gone.gl); q.drawn(0, 0); gone.lost = true; assert.equal(q.waits(1), false); assert.equal(q.seen, Infinity);
  const none = card(); none.lost = true; const r = new PictureThrough(none.gl); r.drawn(0, 0); assert.equal(r.waits(1), false); assert.equal(r.seen, Infinity);
});

const sha = (c: string) => c.repeat(64);
/** A page at its start whose first view has these models, the clock in the test's hand. */
const opens = (t: { after(fn: () => void): void }, ...models: string[]) => {
  let now = 1000; const real = performance.now; performance.now = () => now; mock.timers.enable({ apis: ['setTimeout'] });
  t.after(() => { planEager({ entities: [] }, () => undefined, () => null); performance.now = real; mock.timers.reset(); });
  planEager({ entities: models.map((asset) => ({ id: asset, def: asset }) as unknown as Entity), assetBytes: Object.fromEntries(models.map((m) => [m, 1000])) }, (ref) => ({ ref, make: { kind: 'mesh', asset: ref }, size: { box: [6, 6, 6] } }) as unknown as StoredDef, () => [0, 0], [0, 0], [0, 60]);
  return { wait: (ms: number) => { now += ms; mock.timers.tick(ms); } };
};

test('a page where nobody watches the card (a phone): the cover goes when the last model stands, as before', (t) => {
  opens(t, sha('a')); assert.equal(arrivalGate.pending(), true); assetShown(sha('a')); assert.equal(arrivalGate.pending(), false);
});

test('the last model stands: the cover waits until the card is through with a picture of it, and is told', (t) => {
  opens(t, sha('b'), sha('c')); arrivalGate.watch(); arrivalGate.throughWith(arrivalGate.standing()); let told = 0; t.after(arrivalGate.subscribe(() => told++));
  assetShown(sha('b')); assert.equal(arrivalGate.complete(), false); assetShown(sha('c')); assert.equal(arrivalGate.complete(), true); assert.equal(arrivalGate.pending(), true);
  told = 0; arrivalGate.throughWith(arrivalGate.standing() - 1); assert.equal(arrivalGate.pending(), true, 'a picture from before the last one'); arrivalGate.throughWith(arrivalGate.standing()); assert.equal(arrivalGate.pending(), false); assert.ok(told > 0);
});

test('nobody ever says so: the cover goes after the limit, and is told', (t) => {
  const clock = opens(t, sha('d')); arrivalGate.watch(); assetShown(sha('d')); clock.wait(THROUGH_MS - 10); assert.equal(arrivalGate.pending(), true);
  let told = 0; t.after(arrivalGate.subscribe(() => told++)); clock.wait(100); assert.equal(arrivalGate.pending(), false); assert.ok(told > 0);
});

test('a cover that has gone never comes back for it', async (t) => {
  opens(t, sha('e')); arrivalGate.watch(); arrivalMark('card-done'); await Promise.resolve(); assetShown(sha('e')); assert.equal(arrivalGate.pending(), false);
});

test('the page: phones are left out, the first picture counts only once it is through, and in plain view nothing rests for it', () => {
  const page = readFileSync(new URL('../LiveWorld.tsx', import.meta.url), 'utf8');
  assert.match(page, /const through=shotMode\|\|eyes\|\|quality\.tier==='phone'\?null:new PictureThrough\(/);
  assert.match(page, /\|\|!arrivalCardDone&&!!through\?\.waits\(now\)/);
  assert.match(page, /first&&\(!through\|\|arrivalCardDone\|\|through\.seen>=0\)\)initialGate\.firstFrame\(/);
});
