// The first Soul of an empty world stood there as a simple figure until the page had fetched what drawing any Soul takes.
import { registerHooks } from 'node:module';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { HumanoidKit, humanoidKit } from '../humanoid/compose.ts';
import { WorldBodyModels } from '../people/WorldBodyModels.ts';
import { onSoulExpected, soulExpected } from './soul-expected.ts';

test('the code does not come: every part that failed is noted, so the page is not loaded anew under the person', async () => {
  const noted = () => (globalThis as unknown as Record<string, WeakSet<object> | undefined>).__soulsAlone, errors: Error[] = [];
  const hook = registerHooks({ resolve(at, ctx, next) { if (/\/(compose|people)\.ts$/.test(at) && ctx.parentURL?.includes('/WorldBodyModels.ts')) { errors.push(Error('not there')); throw errors.at(-1); } return next(at, ctx); } });
  new WorldBodyModels({} as GLTFLoader, () => assert.fail('no word to the person')).expect();
  for (let i = 0; i < 200 && !errors.length; i++) await new Promise((r) => setTimeout(r, 5));
  await new Promise((r) => setTimeout(r, 20)); hook.deregister();
  assert.ok(errors.length); assert.deepEqual(errors.map((e) => noted()?.has(e) ?? false), errors.map(() => true));
});

test('New Soul opened: whoever draws bodies hears it once, also one that comes later, never one that is gone', () => {
  const heard: string[] = [], gone = new AbortController(), here = new AbortController();
  onSoulExpected(() => heard.push('here'), here.signal); onSoulExpected(() => heard.push('gone'), gone.signal); gone.abort();
  assert.equal(heard.length, 0);
  soulExpected(); soulExpected();
  assert.deepEqual(heard, ['here']);
  onSoulExpected(() => heard.push('later'), here.signal);
  assert.deepEqual(heard, ['here', 'later']);
});

test('what is fetched ahead: the list and every skeleton, once, and no look\'s own parts', async () => {
  const asked: string[] = [], list = new TextEncoder().encode(JSON.stringify({ contract: 'humanoid-kit/1', frames: { masc: { rig: 'a.glb' }, fem: { rig: 'b.glb' } }, parts: {} })).buffer as ArrayBuffer;
  const kit = new HumanoidKit({ parseAsync: () => new Promise(() => {}) } as unknown as GLTFLoader, '/kit/', async (url) => { asked.push(url); return list; });
  void kit.warm(); void kit.warm(); for (let i = 0; i < 9; i++) await new Promise((r) => setImmediate(r));
  assert.deepEqual(asked, ['/kit/kit.json', '/kit/a.glb', '/kit/b.glb']);
});

test('a fetch ahead that fails says nothing: the first look asks again and says it', async (t) => {
  const loader = {} as GLTFLoader, warm = t.mock.method(humanoidKit(loader), 'warm', async () => { throw Error('offline'); });
  new WorldBodyModels(loader, () => assert.fail('no word to the person')).expect();
  for (let i = 0; i < 200 && !warm.mock.callCount(); i++) await new Promise((r) => setTimeout(r, 10));
  await new Promise((r) => setTimeout(r, 20));
  assert.equal(warm.mock.callCount(), 1);
});

test('held (a phone while its page opens): nothing until it is released, then once', async (t) => {
  const loader = {} as GLTFLoader, warm = t.mock.method(humanoidKit(loader), 'warm', async () => {}), m = new WorldBodyModels(loader, () => {});
  const settle = async () => { for (let i = 0; i < 9; i++) await new Promise((r) => setImmediate(r)); };
  m.held = true; m.expect(); m.sync({}, {}); await settle(); assert.equal(warm.mock.callCount(), 0);
  m.held = false; m.sync({}, {}); m.sync({}, {}); await settle(); assert.equal(warm.mock.callCount(), 1);
});
