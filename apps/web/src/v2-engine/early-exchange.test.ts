// A returning owner's God Mode waits for the world's exchange. It is asked beside the world's sign-in check, not after it, and
// once: for the hint's own sign-in only (god-early.ts `exchangeBesideCheck`, creator-socket.ts `who`).
import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { Session } from '../account/auth-session.ts';
const store = new Map<string, string>();
Object.assign(globalThis, { window: globalThis, location: new URL('https://soul.example/w/eden/'),
  localStorage: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => { store.set(k, v); }, removeItem: (k: string) => { store.delete(k); } },
  __simConfig: { v2Stream: '/s/w/x-0/views/a/b/', v2Gateway: '/v2/ws', v2Directory: '/' },
  WebSocket: class { close() {} send() {} } });
const { publishSession } = await import('../account/auth-session.ts');
const early = await import('../god-ui/god-early.ts');
const { V2Creator } = await import('./creator-socket.ts');
const { v2World } = await import('./owner-mailbox.ts');

const GRANT = `creator-${'ab'.repeat(16)}-3`;
const sign = (scope: string | null) => publishSession({ mode: 'clerk', ready: scope !== null, authed: scope !== null, scope, label: null, getToken: async () => (scope ? `token of ${scope}` : null), login() {}, logout() {} } as Session);
/** Every exchange the page sent, by its sign-in; every other request waits for good, as behind a busy line. */
function exchanges(answer: () => Response | Promise<Response> = () => Response.json({ token: 't', grant: GRANT, agent: { grant: GRANT, connected: false } })) {
  const sent: string[] = [];
  globalThis.fetch = ((url: string, init?: RequestInit) => {
    if (!String(url).endsWith('/v2/creator-token')) return new Promise(() => {});
    sent.push((init!.headers as Record<string, string>).authorization!);
    return Promise.resolve(answer());
  }) as typeof fetch;
  return sent;
}
/** An earlier visit: the world's check bound the provider's sign-in to the account, and the world called it the owner. */
function visited() {
  store.clear();
  early.boundSignIn('acct_god', 'user_god');
  early.keepGodHint('acct_god');
}

test('a returning owner\'s exchange goes out before the sign-in check answers, and God Mode takes it: one request', async () => {
  visited();
  sign(null);
  const sent = exchanges();
  await early.exchangeBesideCheck('user_god', 'provider token');
  assert.deepEqual(sent, ['Bearer provider token'], 'sent while the page is still signing in');
  sign('acct_god');
  const creator = new V2Creator(v2World()!);
  assert.deepEqual(await creator.who(), { creator: true, grant: GRANT });
  assert.equal((await creator.inbox()).connected, false, 'and its word on the agent, which the panel waits for');
  assert.equal(sent.length, 1, 'no second exchange');
  await new V2Creator(v2World()!).who();
  assert.equal(sent.length, 2, 'the answer is taken once');
});

test('an early exchange that failed, or was refused, is asked again at once with the page\'s own sign-in: never the world\'s answer', async () => {
  const good = () => Response.json({ token: 't', grant: GRANT });
  const bad: [string, () => Response | Promise<Response>][] = [
    ['a gateway that cannot say now', () => new Response('{}', { status: 503 })],
    ['a token refused', () => Response.json({ refused: 'session-refused' }, { status: 401 })],
    ['a line that dropped', () => Promise.reject(new TypeError('Failed to fetch'))],
  ];
  for (const [what, first] of bad) {
    visited();
    sign(null);
    let n = 0;
    const sent = exchanges(() => (n++ ? good() : first()));
    await early.exchangeBesideCheck('user_god', 'provider token');
    sign('acct_god');
    assert.deepEqual(await new V2Creator(v2World()!).who(), { creator: true, grant: GRANT }, what);
    assert.deepEqual(sent, ['Bearer provider token', 'Bearer token of acct_god'], what);
  }
});

test('nobody else\'s sign-in asks early, and an early answer is never another account\'s', async () => {
  visited();
  sign(null);
  const sent = exchanges();
  await early.exchangeBesideCheck('user_other', 'other token');
  assert.deepEqual(sent, [], 'another sign-in on this browser');
  await early.exchangeBesideCheck('user_god', 'provider token');
  assert.equal(sent.length, 1);
  sign('acct_other');
  void new V2Creator(v2World()!).who();   // checked against the directory's view first, which does not answer here
  await new Promise((ok) => setTimeout(ok, 20));
  assert.equal(sent.length, 1, 'the other account is not given it, and asks nothing');
  early.dropGodHint();
  assert.equal(early.ownsHint('user_god'), false, 'forgotten with the hint');
  store.clear();
  early.boundSignIn('acct_other', 'user_other');
  assert.equal(store.size, 0, 'nothing is kept for an account that is not this world\'s owner');
});

test('the sign-in asks it before the world\'s check, not after its answer', () => {
  const bridge = readFileSync(new URL('../account/ClerkBridge.tsx', import.meta.url), 'utf8');
  const early = bridge.indexOf('exchangeBesideCheck(subject, token)'), check = bridge.indexOf("fetch(apiPath('/v1/account/session')");
  assert.ok(early > 0 && early < check);
});
