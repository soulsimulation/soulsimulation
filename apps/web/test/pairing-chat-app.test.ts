import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

// Run the real card module against its HTML ids and the directory's public response shapes.
// No provider, network, browser profile or real account is used.
test('#7750: the pairing card renders and approves chat apps without exposing their redirect', { timeout: 3000 }, async () => {
  const saved = Object.getOwnPropertyDescriptors(globalThis);
  const html = readFileSync(new URL('../pair.html', import.meta.url), 'utf8');
  const chat = { code: 'BCDF-GHJK', device: 'chat: callback.example:8123', label: 'chat app', scope: 'soul', name: 'Wren', soul: null, age: 1, connected: null };
  try {
    for (const mode of ['chat', 'answered', 'creator', 'device', 'new', 'agent-approved', 'agent-declined', 'unknown', 'declines']) {
      const listeners = new Set<() => void>();
      const elements = new Map<string, any>();
      for (const match of html.matchAll(/<[^>]+\bid="([^"]+)"[^>]*>/g)) {
        elements.set(match[1], new Proxy({ textContent: '', value: '', hidden: /\bhidden\b/.test(match[0]), disabled: /\bdisabled\b/.test(match[0]) } as any, {
          set(target, key, value) { target[key] = value; for (const notify of listeners) notify(); return true; },
        }));
      }
      const el = (id: string) => { assert.ok(elements.has(id), `the HTML has ${id}`); return elements.get(id); };
      const until = (ready: () => boolean) => new Promise<void>(resolve => {
        const check = () => { if (ready()) { listeners.delete(check); resolve(); } };
        listeners.add(check); check();
      });
      const calls: { path: string; body: any }[] = [];
      // What the directory answers a device's approval, one after another (#9850); any other is approved at once
      const approvals = mode === 'device' ? [() => Response.json({ refused: 'keys-unavailable' }, { status: 503 }),
        () => { throw new Error('Failed to fetch'); }, () => Response.json({ refused: 'too-many' }, { status: 409 }), () => Response.json({ refused: 'unknown-code' }, { status: 404 })] : [];
      const document = { title: '', getElementById: el };
      Object.assign(globalThis, {
        window: new EventTarget(), document, location: new URL('http://127.0.0.1/pair?code=BCDF-GHJK'),
        fetch: async (path: string, init?: RequestInit) => {
          if (path === '/v1/auth/config') return Response.json({}, { status: 404 });
          if (path === '/w/hamlet/v1/config') return Response.json({ worldName: 'Hamlet' });
          const body = JSON.parse(String(init?.body)); calls.push({ path, body });
          assert.equal(body.test_person, 'fixture-owner');
          assert.equal(init?.method, 'POST');
          if (path === '/v1/pair/show') return mode === 'unknown' ? Response.json({ refused: 'unknown-code' }, { status: 404 })
            : mode.startsWith('agent-') ? Response.json({ answered: { scope: 'soul', label: 'Claude Code', device: 'studio laptop', name: 'Wren', world: 'hamlet', state: mode.slice(6), connected: true, at: 1_800_000_000 } }, { status: 410 })
            : mode === 'answered'
            ? Response.json({ answered: { ...chat, state: 'approved', connected: true, at: 1_800_000_000 } }, { status: 410 })
            : Response.json(mode === 'chat' ? chat : { ...chat, label: 'Claude Code', device: 'studio laptop', name: null,
              ...(mode === 'device' ? { soul: 'soul-1' } : {}), ...(mode === 'new' || mode === 'declines' ? { name: 'Wren', world: 'hamlet' } : {}), ...(mode === 'creator' ? { scope: 'creator', world: 'hamlet' } : {}) });
          if (path === '/v1/pair/decline') return Response.json({ declined: true });
          assert.equal(path, '/v1/pair/approve'); assert.equal(body.code, chat.code); assert.equal(body.confirm, true);
          return approvals.shift()?.() ?? Response.json({ approved: true, soul: `soul-${'ab'.repeat(16)}-0` });
        },
      });
      await import(`../src/pairing/card.ts?chat-app-fixture=${mode}`);
      // Settle the automatic signed-out look before the explicit local test sign-in.
      await new Promise<void>(resolve => setImmediate(resolve));
      assert.deepEqual([el('heading').textContent, el('warn').hidden], ['An agent is waiting for your approval', false]);
      el('person').value = 'fixture-owner';
      el('who').onsubmit({ preventDefault() {} });
      // #12300: signed in, nothing on the page asks for a sign-in, whatever the answer about the code
      const settled = () => assert.deepEqual([el('heading').textContent, el('warn').hidden, el('card').hidden, el('signin').hidden], ['A request from an agent', true, true, true], mode);
      if (mode === 'unknown' || mode.startsWith('agent-')) {
        await until(() => el('said').textContent !== '' && (mode !== 'agent-approved' || !el('see').hidden));
        assert.match(el('said').textContent, mode === 'unknown' ? /^Nothing to approve/ : mode === 'agent-approved' ? /^Already approved:/ : /^Already declined/);
        settled();
        assert.equal(el('see').hidden, mode !== 'agent-approved');
        if (mode === 'agent-approved') assert.deepEqual([el('see').textContent, el('see').href], ['Open Hamlet', '/w/hamlet/']);
      } else if (mode === 'declines') {
        await until(() => !el('card').hidden);
        assert.deepEqual([el('heading').textContent, el('warn').hidden], ['Wren, your new Soul in Hamlet', false]);
        await el('decline').onclick();
        assert.equal(el('said').textContent, 'Declined. Nothing joined the world.');
        settled();
      } else if (mode === 'answered') {
        await until(() => el('said').textContent.startsWith('Already approved:'));
        assert.equal(document.title, 'Approve a chat app');
        assert.match(el('said').textContent, /chat app is connected as Wren/);
        assert.doesNotMatch(el('said').textContent, /callback|8123/);
        settled();
        assert.equal(el('card').hidden, true);
      } else {
        await until(() => !el('card').hidden);
        assert.equal(el('approve').disabled, false);
        assert.equal(el('age').textContent, '1 second ago');
        if (mode === 'chat') {
          assert.equal(document.title, 'Approve a chat app');
          assert.equal(el('heading').textContent, 'A chat app is asking to act as your Soul');
          assert.equal(el('approve').textContent, 'Approve this chat app');
          assert.equal(el('device-label').hidden, true); assert.equal(el('device').hidden, true);
          assert.equal(el('device').textContent, '');
          await el('approve').onclick();
          assert.equal(el('said').textContent, 'Approved. The chat app can now act as your Soul.');
          assert.deepEqual(calls.map(c => c.path), ['/v1/pair/show', '/v1/pair/approve']);
        } else {
          assert.equal(el('approve').textContent, mode === 'new' ? 'Approve' : 'Approve this device');
          assert.equal(el('device').hidden, false); assert.equal(el('device').textContent, 'studio laptop');
          assert.equal(el('heading').textContent, mode === 'creator' ? 'An agent is asking for godmode in Hamlet' : mode === 'new' ? 'Wren, your new Soul in Hamlet' : 'A device is asking to act as your Soul');
          assert.equal(el('see').hidden, true, 'no way to the Soul before it is approved');
          if (mode === 'new') {
            await el('approve').onclick();
            assert.match(el('said').textContent, /^Approved\. Wren arrives in Hamlet/);
            assert.equal(el('card').hidden, true);
            assert.deepEqual([el('see').hidden, el('see').textContent, el('see').href], [false, 'See Wren in Hamlet', `/w/hamlet/?follow=1#soul/s_${'ab'.repeat(16)}-0`]);
          }
          if (mode === 'device') {
            // A fault of the directory's, no answer, or no room for a Soul (#9902) leaves the button to be pressed again; a refusal does not
            for (const [said, off] of [[/^Not approved yet\. .*Try again in a few seconds\.$/, false], [/^Failed to fetch$/, false],
              [/as many Souls as one account can have.*then approve this again/, false], [/no longer waiting/, true]] as const) {
              await el('approve').onclick();
              assert.match(el('said').textContent, said);
              assert.equal(el('approve').disabled, off, el('said').textContent);
            }
          }
        }
      }
    }
  } finally {
    for (const key of ['window', 'document', 'location', 'fetch']) {
      if (saved[key]) Object.defineProperty(globalThis, key, saved[key]);
      else Reflect.deleteProperty(globalThis, key);
    }
  }
});
