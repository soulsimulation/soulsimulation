// #9882: a world's page and settings that do not come: each try has its time, the page says so after 10 s and goes on trying.
import test, { type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { WorldBootstrapError } from './world-discovery.ts';
import { BETWEEN_MS, DROP_MS, SAY_MS, SLOW_MS, TRIES, TRY_MS, worldConfig } from './world-config.ts';

/** The page's settings under a clock of the test's own: `answers[i]` is try i's answer (ms after it was asked, and what). */
function page(t: TestContext, answers: (i: number) => { after: number; is: string | Error } | null, carried: Promise<Response> | null = null) {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const seen = { asked: [] as number[], got: [] as string[], said: [] as string[], at: 0, dropped: [] as number[], visible: true };
  worldConfig<string>({ visible: () => seen.visible, first: () => carried, read: (r) => r.text(), got: (s) => seen.got.push(s), said: (e) => seen.said.push(`${seen.at}: ${e instanceof Error ? e.message : e}`),
    ask: (signal) => { const i = seen.asked.length, a = answers(i); seen.asked.push(seen.at);
      return new Promise((ok, no) => { signal.addEventListener('abort', () => { seen.dropped.push(i); no(signal.reason); }); if (a) setTimeout(() => (a.is instanceof Error ? no(a.is) : ok(new Response(a.is))), a.after); }); } });
  const settle = async () => { for (let i = 0; i < 12; i++) await Promise.resolve(); await new Promise((r) => setImmediate(r)); };
  return { seen, to: async (ms: number) => { await settle(); while (seen.at < ms) { seen.at += 500; t.mock.timers.tick(500); await settle(); } } };
}

test('the settings the page carries are used, and nothing is asked', async (t) => {
  const p = page(t, () => null, Promise.resolve(new Response('mine')));
  await p.to(60_000);
  assert.deepEqual([p.seen.got, p.seen.asked, p.seen.said], [['mine'], [], []]);
});
test('what the page carries is used on the first try only: when it fails, the next try asks', async (t) => {
  const broken = Promise.reject(new TypeError('no use')); broken.catch(() => {});
  const p = page(t, () => ({ after: 100, is: 'settings' }), broken);
  await p.to(BETWEEN_MS + 500);
  assert.deepEqual([p.seen.asked, p.seen.got, p.seen.said], [[BETWEEN_MS], ['settings'], []]);
});
test('#9882 a request that hangs is followed by the next, and the world opens', async (t) => {
  const p = page(t, (i) => (i === 0 ? null : { after: 100, is: 'settings' }));
  await p.to(TRY_MS + BETWEEN_MS + 500);
  assert.deepEqual([p.seen.asked, p.seen.got, p.seen.said, p.seen.dropped], [[0, TRY_MS + BETWEEN_MS], ['settings'], [], [0]], 'and the hanging one is let go');
  await p.to(60_000);
  assert.deepEqual([p.seen.asked.length, p.seen.got.length, p.seen.said.length], [2, 1, 0]);
});
test('#9882 nothing comes, by hanging or by failing: said once, after 10 s, and the tries go on until the settings come', async (t) => {
  for (const bad of [null, { after: 10, is: new TypeError('Failed to fetch') }]) await t.test(bad ? 'failing' : 'hanging', async (t) => {
    let back = false; const p = page(t, () => (back ? { after: 100, is: 'settings' } : bad));
    await p.to(SAY_MS - 500); assert.deepEqual(p.seen.said, []);
    await p.to(SAY_MS); assert.equal(p.seen.said.length, 1); assert.match(p.seen.said[0]!, bad ? /^10000: Failed to fetch/ : /^10000: no answer within 5 s/);
    await p.to(40_000); back = true; await p.to(50_000);
    assert.deepEqual([p.seen.got, p.seen.said.length], [['settings'], 1]);
  });
});
test('#9882 a slow line: an answer after its time counts still', async (t) => {
  const p = page(t, () => ({ after: 7000, is: 'settings' }));
  await p.to(20_000);
  assert.deepEqual([p.seen.asked, p.seen.got, p.seen.said], [[0], ['settings'], []]);
});
test('#9882 a try that fails after its time starts no second row of tries', async (t) => {
  const p = page(t, () => ({ after: 6000, is: new Error('the server answered 503') }));
  await p.to(30_000);
  assert.deepEqual(p.seen.asked, [0, 8000, 16_000, 24_000]);
});
test('#9882 requests that hang are let go after 30 s, so that few are open at a time', async (t) => {
  const p = page(t, () => null);
  await p.to(600_000);
  assert.ok(p.seen.asked.length > TRIES);
  for (const at of p.seen.asked) { const open = p.seen.asked.filter((a) => a <= at && at < a + DROP_MS).length; assert.ok(open <= 4, `${open} open at ${at}`); }
  assert.deepEqual(p.seen.dropped, p.seen.asked.map((a, i) => (a + DROP_MS <= 600_000 ? i : -1)).filter((i) => i >= 0));
  assert.equal(p.seen.said.length, 1);
});
test('#9882 a world away for minutes opens by itself: slower after 20 tries, and only while the page is looked at', async (t) => {
  let back = false; const p = page(t, () => (back ? { after: 100, is: 'settings' } : { after: 100, is: new Error('the server answered 503') }));
  await p.to(300_000);
  const slow = p.seen.asked.slice(TRIES); assert.ok(slow.length >= 10);
  slow.slice(1).forEach((at, i) => assert.ok(at - slow[i]! >= SLOW_MS && at - slow[i]! <= SLOW_MS + 1000, `${at - slow[i]!} ms apart`));
  p.seen.visible = false; const n = p.seen.asked.length; await p.to(400_000);
  assert.equal(p.seen.asked.length, n, 'a page nobody looks at asks nothing');
  back = p.seen.visible = true; await p.to(400_000 + SLOW_MS + 1000);
  assert.deepEqual([p.seen.asked.length, p.seen.got, p.seen.said.length], [n + 1, ['settings'], 1]);
});
test('no such world: said at once, and not asked again', async (t) => {
  const p = page(t, () => ({ after: 100, is: new WorldBootstrapError('This world is not connected to this site.') }));
  await p.to(60_000);
  assert.deepEqual([p.seen.asked, p.seen.said], [[0], ['500: This world is not connected to this site.']]);
});
