// V13c (#3418) A2: the page loads the sign-in provider's script behind the site's configuration and signs in from it: a
// fresh token at each request, the account of now, and a test name on a local world alone. Trial of 0.137: the /pair
// card's first look opens nothing.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { type PageEnv, type Provider, browserSession, frontendApi, localTestSignIn, providerScript, providerSession, sessionRequest } from '../src/pairing/signin.ts';

const HOST = 'example-app.clerk.accounts.dev';
const KEY = `pk_test_${btoa(`${HOST}$`)}`;
const CFG = { authProvider: 'clerk', clerkPublishableKey: KEY, clerkIssuer: `https://${HOST}` };
const PAGE = 'https://world.example.test/pair?code=BCDF-GHJK';

/** A page with no provider yet: appending the script "loads" it, which puts `provider` on the global scope. */
function page(provider: Provider) {
  const appended: { src: string; attrs: Record<string, string>; async: boolean; crossOrigin: string }[] = [];
  const navigated: string[] = [];
  const global: { Clerk?: Provider } = {};
  const env: PageEnv = {
    href: PAGE,
    global,
    navigate: (u) => void navigated.push(u),
    document: {
      createElement: () => {
        const attrs: Record<string, string> = {};
        const on: Record<string, () => void> = {};
        return { src: '', async: false, crossOrigin: '', attrs, setAttribute: (k: string, v: string) => void (attrs[k] = v),
          addEventListener: (e: string, f: () => void) => void (on[e] = f), on } as unknown as HTMLScriptElement;
      },
      head: {
        appendChild: (n: any) => {
          appended.push({ src: n.src, attrs: n.attrs, async: n.async, crossOrigin: n.crossOrigin });
          setTimeout(() => ((global.Clerk = provider), n.on.load()), 0);
        },
      },
    },
  };
  return { env, appended, navigated };
}

test('V13c A2: the provider script is the one today\'s site loads, behind the same configuration', () => {
  assert.equal(frontendApi(KEY), HOST);
  assert.deepEqual(providerScript(CFG, 'https://world.example.test'), {
    src: `https://${HOST}/npm/@clerk/clerk-js@6/dist/clerk.browser.js`,
    uiSrc: `https://${HOST}/npm/@clerk/ui@1/dist/ui.browser.js`,
    attributes: { 'data-clerk-publishable-key': KEY },
  });
  // The same rule as today's site: no provider without `clerk`, its key and its issuer.
  assert.equal(providerScript({ ...CFG, authProvider: 'none' }, 'https://world.example.test'), null);
  assert.equal(providerScript({ ...CFG, clerkIssuer: undefined }, 'https://world.example.test'), null);
  assert.equal(providerScript({}, 'https://world.example.test'), null);
  // A live key on the site's own origin: the key's host. On a satellite's own origin, the satellite's `clerk.` host.
  const live = `pk_live_${btoa('clerk.soul.example$')}`;
  assert.deepEqual(providerScript({ ...CFG, clerkPublishableKey: live }, 'https://soul.example'), {
    src: 'https://clerk.soul.example/npm/@clerk/clerk-js@6/dist/clerk.browser.js',
    uiSrc: 'https://clerk.soul.example/npm/@clerk/ui@1/dist/ui.browser.js',
    attributes: { 'data-clerk-publishable-key': live },
  });
  const sat = { ...CFG, clerkPublishableKey: live, clerkSatellite: { domain: 'world.example.test', signInUrl: 'https://soul.example/sign-in' } };
  assert.deepEqual(providerScript(sat, 'https://world.example.test'), {
    src: 'https://clerk.world.example.test/npm/@clerk/clerk-js@6/dist/clerk.browser.js',
    uiSrc: 'https://clerk.world.example.test/npm/@clerk/ui@1/dist/ui.browser.js',
    attributes: { 'data-clerk-publishable-key': live, 'data-clerk-domain': 'world.example.test' },
  });
});

test('V13c A2: a signed-in owner signs in from the script: the exchange carries the provider\'s fresh token', async () => {
  let loaded: object | null = null, asked = 0;
  const provider: Provider = {
    load: async (o) => void (loaded = o ?? null),
    session: { getToken: async () => `session-${++asked}` },
    openSignIn: () => assert.fail('signed in: no sign-in opens'),
    buildSignInUrl: () => assert.fail('not a satellite'),
  };
  const { env, appended } = page(provider);
  const session = await providerSession(CFG, env);
  assert.deepEqual(appended, [{ src: `https://${HOST}/npm/@clerk/clerk-js@6/dist/clerk.browser.js`,
    attrs: { 'data-clerk-publishable-key': KEY }, async: true, crossOrigin: 'anonymous' },
  { src: `https://${HOST}/npm/@clerk/ui@1/dist/ui.browser.js`, attrs: {}, async: true, crossOrigin: 'anonymous' }]);
  assert.deepEqual(loaded, { ui: { ClerkUI: undefined } });
  assert.ok(session && 'bearer' in session);
  // The session's token goes out as the bearer, a fresh one each time.
  for (const n of [1, 2]) {
    const sent = await sessionRequest(session, 'account');
    assert.equal((sent.headers as Record<string, string>).authorization, `Bearer session-${n}`);
    assert.ok(!String(sent.body).includes('session-'));
  }
});

test('V13c A2: signed out, the provider\'s sign-in opens and returns to this page; no config loads no script', async () => {
  let opened: unknown = null;
  const provider: Provider = {
    load: async () => {},
    session: null,
    openSignIn: (o) => void (opened = o),
    buildSignInUrl: () => assert.fail('not a satellite'),
  };
  const { env, navigated } = page(provider);
  assert.equal(await providerSession(CFG, env), null);
  assert.deepEqual(opened, { forceRedirectUrl: PAGE, signUpForceRedirectUrl: PAGE });
  assert.deepEqual(navigated, [], 'it opens over the page, which stays');
  const bare = page(provider);
  assert.equal(await providerSession({}, bare.env), null);
  assert.deepEqual(bare.appended, []);
});

test('W18: installed config reaches fresh provider requests for account, pairing, world creation and creator exchange', async () => {
  let asked = 0;
  const provider: Provider = { load: async () => {}, session: { getToken: async () => `fresh-${++asked}` }, openSignIn() {}, buildSignInUrl: () => '' };
  const { env } = page(provider);
  const reads: { path: string; init: RequestInit }[] = [];
  const config = (async (path: string, init: RequestInit) => {
    reads.push({ path, init });
    return new Response(JSON.stringify(CFG));
  }) as typeof fetch;
  const session = await browserSession(undefined, env, config);
  assert.ok(session && 'bearer' in session);
  for (const [kind, body] of [['account', {}], ['account', { code: 'PAIR', confirm: true }], ['world', { name: 'new-world' }], ['world', {}]] as const) {
    const req = await sessionRequest(session, kind, body);
    assert.equal((req.headers as Record<string, string>).authorization, `Bearer fresh-${asked}`);
    assert.equal(req.credentials, 'omit');
    assert.equal(req.redirect, 'error');
    assert.ok(!String(req.body).includes('test_person'));
  }
  assert.equal(asked, 4);
  assert.equal(reads[0].path, '/v1/auth/config');
  assert.deepEqual(reads[0].init, { credentials: 'omit', cache: 'no-store', redirect: 'error' });
});

test('W18: missing provider refuses usefully on public pages; local-only test fallback never replaces configured sign-in', async () => {
  for (const href of ['https://world.example.test/', 'http://world.example.test/', 'https://localhost/', 'http://localhost.example.test/']) assert.equal(localTestSignIn(href), false);
  for (const href of ['http://localhost/', 'http://127.0.0.1/', 'http://[::1]/']) assert.equal(localTestSignIn(href), true);
  const { env } = page({ load: async () => {}, session: null, openSignIn() {}, buildSignInUrl: () => '' });
  const missing = (async () => new Response('{}', { status: 503 })) as typeof fetch;
  await assert.rejects(browserSession('maker', env, missing), /Sign-in is not configured/);
  env.href = 'http://localhost/';
  const local = await browserSession('maker', env, missing);
  assert.deepEqual(local, { testName: 'maker' });
  assert.deepEqual(JSON.parse((await sessionRequest(local!, 'account')).body as string), { test_person: 'maker' });
  assert.equal((await sessionRequest(local!, 'world')).headers && ((await sessionRequest(local!, 'world')).headers as Record<string, string>).authorization, 'Bearer test:maker');
  const configured = (async () => new Response(JSON.stringify(CFG))) as typeof fetch;
  assert.equal(await browserSession('maker', env, configured), null);
  await assert.rejects(sessionRequest({ bearer: async () => '' }, 'account'), /Sign-in expired/);
});

test('W18: bearer follows the current provider account and refuses logout without reusing its old SDK session', async () => {
  let oldCalls = 0, newCalls = 0;
  const provider: Provider = { load: async () => {}, session: { getToken: async () => { oldCalls++; return 'old-account'; } }, openSignIn() {}, buildSignInUrl: () => '' };
  const { env } = page(provider);
  const session = await providerSession(CFG, env);
  assert.ok(session && 'bearer' in session);
  assert.equal((await sessionRequest(session, 'account')).headers && oldCalls, 1);
  provider.session = { getToken: async () => { newCalls++; return 'new-account'; } };
  const switched = await sessionRequest(session, 'account');
  assert.equal((switched.headers as Record<string, string>).authorization, 'Bearer new-account');
  assert.equal(oldCalls, 1); assert.equal(newCalls, 1);
  provider.session = null;
  await assert.rejects(sessionRequest(session, 'account'), /Sign-in expired/);
  assert.equal(oldCalls, 1); assert.equal(newCalls, 1);
});

test('W18: stable provider identity refresh is ignored; switch, logout and registration races revoke and unsubscribe', async () => {
  const callbacks: { deliver?: ((state: { session: Provider['session']; user: Provider['user'] }) => void) } = {};
  let unsubscribed = 0, during: (() => void) | null = null;
  const make = (id: string) => ({ id, getToken: async () => id });
  const provider: Provider = {
    load: async () => {}, session: make('session-a'), user: { id: 'user-a' },
    openSignIn() {}, buildSignInUrl: () => '',
    addListener(listener) { callbacks.deliver = listener; during?.(); listener({ session: this.session, user: this.user }); return () => { unsubscribed++; delete callbacks.deliver; }; },
  };
  const { env } = page(provider);
  const session = await providerSession(CFG, env);
  assert.ok(session?.subscribeIdentity);
  let changes = 0;
  const stop = session.subscribeIdentity(() => changes++);
  provider.session = make('session-a');
  callbacks.deliver!({ session: provider.session, user: { id: 'user-a' } });
  assert.equal(changes, 0, 'same identity with a refreshed SDK object');
  provider.session = make('session-b'); provider.user = { id: 'user-b' };
  callbacks.deliver!({ session: provider.session, user: provider.user });
  assert.equal(changes, 1);
  stop(); assert.equal(unsubscribed, 1); assert.equal(callbacks.deliver, undefined);
  const logout = await providerSession(CFG, env);
  const stopLogout = logout!.subscribeIdentity!(() => changes++);
  provider.session = null; provider.user = null;
  callbacks.deliver!({ session: null, user: null });
  assert.equal(changes, 2); stopLogout();
  provider.session = make('session-c'); provider.user = { id: 'user-c' };
  const before = await providerSession(CFG, env);
  provider.session = make('session-d');
  const stopBefore = before!.subscribeIdentity!(() => changes++);
  assert.equal(changes, 3, 'change before registration is not missed'); stopBefore();
  const at = await providerSession(CFG, env);
  during = () => { provider.session = make('session-e'); provider.user = { id: 'user-e' }; };
  const stopAt = at!.subscribeIdentity!(() => changes++);
  assert.equal(changes, 4, 'change during registration is not missed'); stopAt();
  assert.equal(unsubscribed, 4);
});

test('trial of 0.137: a silent look is signed in from an existing session, and opens no sign-in when signed out', async () => {
  let opened = 0;
  const signedIn: Provider = { load: async () => {}, session: { id: 'sess', getToken: async () => 'tok' }, user: { id: 'u' },
    openSignIn: () => void opened++, buildSignInUrl: () => '' };
  const inside = page(signedIn);
  const s = await providerSession(CFG, inside.env, true);
  assert.ok(s && 'bearer' in s);
  assert.equal(await s.bearer(), 'tok');
  const signedOut: Provider = { load: async () => {}, session: null, openSignIn: () => void opened++, buildSignInUrl: () => '' };
  const outside = page(signedOut);
  assert.equal(await providerSession(CFG, outside.env, true), null);
  assert.equal(opened, 0, 'nothing opened on the first look');
  assert.deepEqual([inside.navigated, outside.navigated], [[], []], 'a silent look never navigates');
  assert.equal(await providerSession(CFG, page(signedOut).env), null);
  assert.equal(opened, 1, 'Sign in still opens the provider\'s sign-in');
});
