import test from 'node:test';
import assert from 'node:assert/strict';
import { CORE_KIT } from './core-kit.ts';
import { coreLibrary, finishLibrary, finishedLibrary, type FinishedLibrary } from './library.ts';

// #11010: a built page takes the core library finished; it must be the one that everybody else builds.
test('the finished library, sent as text, is the built one: every def, hash, name and the version', () => {
  const built = coreLibrary(), sent = JSON.stringify(finishLibrary('core', CORE_KIT)), got = finishedLibrary(JSON.parse(sent) as FinishedLibrary, CORE_KIT), plain = (v: unknown) => JSON.parse(JSON.stringify(v)) as unknown; // -0 is 0 there, as in every stored world
  assert.equal(got.id, built.id); assert.equal(got.version, built.version); assert.equal(got.all().length, built.all().length); assert.ok(got.all().length > 900);
  assert.deepEqual(plain(got.all()), plain(built.all()));
  for (const d of built.all()) for (const k of [d.ref, `sha:${d.hash}`, ...(d.ref.startsWith('core-') ? [`core/${d.ref.slice(5)}`] : [])]) assert.deepEqual(plain(got.get(k)), plain(built.get(k)), k);
  assert.equal(got.get('core/no-such-thing@1'), undefined);
});
test('two defs of a finished library share nothing: a change to one does not reach another', () => {
  const two = CORE_KIT.filter((d) => !d.params && !d.budget).slice(0, 2);
  const [a, b] = finishedLibrary(finishLibrary('two', two), two).all(); (a.params as Record<string, unknown>).only = 1; assert.ok(!('only' in b.params)); (a.budget as { tris: number }).tris = 7; assert.notEqual(b.budget?.tris, 7);
});
test('a def that breaks its schema stops the build', () => { assert.throws(() => finishLibrary('bad', [{ ...CORE_KIT[0], form: 'no-such-form' as never }])); });
test('a finished form of another kit is refused', () => { const f = finishLibrary('one', CORE_KIT.slice(0, 1)); assert.throws(() => finishedLibrary(f, CORE_KIT.slice(0, 2)), /another kit/); });
