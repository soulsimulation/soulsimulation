import test from 'node:test'; import assert from 'node:assert/strict';
import { ALONE } from '../src/start/app-cdn.ts';
import { loadScenes, scenesPiece } from '../src/camera/scenes-load.ts';
test('a piece that does not come leaves the page as it is: both errors are noted as its own, and it can be asked for again', async () => {
  // (it waits a second before it asks again, and that wait alone keeps no process alive: this one does, till the test is over)
  const alive = setInterval(() => {}, 1000); try {
  const errors: Error[] = [], fail = async (): Promise<never> => { errors.push(new Error('gone')); throw errors.at(-1); };
  assert.equal(await loadScenes(fail), null); assert.equal(errors.length, 2); assert.equal(scenesPiece(), null);
  const noted = (globalThis as unknown as Record<string, WeakSet<object>>)[ALONE]; assert.deepEqual(errors.map((e) => noted.has(e)), [true, true]);
  const piece = {} as NonNullable<ReturnType<typeof scenesPiece>>; assert.equal(await loadScenes(async () => piece), piece); assert.equal(scenesPiece(), piece);
  } finally { clearInterval(alive); }
});
