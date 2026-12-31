import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

// node --import ./tools/test-harness/web-loader.mjs --test apps/web/test/pairing-operator.test.ts
// The link `login --operator` prints opens /pair?request=...: both pages that serve it, run whole against their own HTML
// and a stand-in that answers as the directory does (v2/crates/directoryd/src/pairing/account.rs). No provider, network,
// browser or real account is used.
const ID = `aq_${'0'.repeat(32)}`;
const PAGES = [['/pair', '../pair.html', '../src/pairing/card.ts'], ["the directory's own page", '../../../v2/crates/directoryd/src/pairing/card.html', '../../../v2/web/src/pairing/card.ts']] as const;

/** Opens the page for one login request, signs the test person in and gives its elements and what it posted. */
async function opened(html: string, script: string, request: Record<string, unknown>, role: boolean) {
  const elements = new Map<string, any>();
  for (const m of readFileSync(new URL(html, import.meta.url), 'utf8').matchAll(/<[^>]+\bid="([^"]+)"[^>]*>/g)) {
    elements.set(m[1], { textContent: '', value: '', hidden: /\bhidden\b/.test(m[0]), disabled: /\bdisabled\b/.test(m[0]) });
  }
  const el = (id: string) => { assert.ok(elements.has(id), `the HTML has ${id}`); return elements.get(id); };
  const sent: Record<string, unknown>[] = [];
  Object.assign(globalThis, {
    window: new EventTarget(), document: { title: '', getElementById: el, cookie: '' }, location: new URL(`http://127.0.0.1/pair?request=${ID}`),
    fetch: async (path: string, init?: RequestInit) => {
      if (path === '/v1/auth/config') return Response.json({}, { status: 404 });
      const body = JSON.parse(String(init?.body));
      if (path === `/v1/account/requests/${ID}`) return Response.json({ request });
      assert.equal(path, `/v1/account/requests/${ID}/approve`);
      sent.push(body);
      const no = (refused: string) => Response.json({ refused, device: null }, { status: 409 });
      if (body.confirm !== true) return no('confirm');
      if (request.operator === true && body.operator !== true) return no('operator-confirm');
      if (request.operator === true && !role) return no('not-an-operator');
      return Response.json({ request: { ...request, status: 'ready' } });
    },
  });
  await import(`${script}?operator-fixture=${Math.random()}`);
  await new Promise<void>((r) => setImmediate(r));
  el('person').value = 'fixture-owner';
  el('who').onsubmit({ preventDefault() {} });
  for (let i = 0; i < 200 && el('card').hidden; i++) await new Promise((r) => setTimeout(r, 5));
  assert.equal(el('card').hidden, false, el('said').textContent);
  return { el, sent, shown: () => ['heading', 'warn', 'soul', 'connected'].map((id) => elements.get(id)?.textContent ?? '').join(' ') };
}

const login = { id: ID, kind: 'login', status: 'pending', agentLabel: 'an agent', device: { name: 'a computer' }, confirm: 'WXYZ', createdAt: Date.now(), inWindow: false, soul: null, ended: null };

for (const [name, html, script] of PAGES) {
  test(`${name}: an operator's login is shown as one, and its approval says that it was`, { timeout: 5000 }, async () => {
    const saved = Object.getOwnPropertyDescriptors(globalThis);
    try {
      const { el, sent, shown } = await opened(html, script, { ...login, operator: true }, true);
      assert.match(el('heading').textContent, /operator of this site/);
      assert.match(shown(), /30 days/); assert.match(shown(), /every world of this site/);
      assert.match(shown(), /build, undo, and upload and remove files/);
      assert.doesNotMatch(shown(), /list and adopt your Souls/, 'an ordinary login\'s words are not an operator\'s');
      await el('approve').onclick();
      assert.equal(sent.at(-1)?.operator, true);
      assert.match(el('said').textContent, /^Approved\. .*operator/);

      const without = await opened(html, script, { ...login, operator: true }, false);
      await without.el('approve').onclick();
      assert.match(without.el('said').textContent, /this account is not an operator of this site/);
      assert.doesNotMatch(without.el('said').textContent, /not-an-operator|new code/);
    } finally { restore(saved); }
  });

  test(`${name}: an ordinary login reads as before, and its approval never says operator`, { timeout: 5000 }, async () => {
    const saved = Object.getOwnPropertyDescriptors(globalThis);
    try {
      const { el, sent, shown } = await opened(html, script, login, true);
      assert.equal(el('heading').textContent, 'Connect this computer to your account');
      assert.match(shown(), /this agent may list and adopt your Souls/);
      assert.doesNotMatch(shown(), /operator/);
      await el('approve').onclick();
      assert.equal('operator' in sent.at(-1)!, false);
      assert.equal(el('said').textContent, 'Approved. This computer can now connect to your account.');
    } finally { restore(saved); }
  });
}

function restore(saved: Record<string, PropertyDescriptor>) {
  for (const key of ['window', 'document', 'location', 'fetch']) {
    if (saved[key]) Object.defineProperty(globalThis, key, saved[key]);
    else Reflect.deleteProperty(globalThis, key);
  }
}
