// #9875: My Souls through the real component when the list cannot be read: the places of the last visit stay, the page
// says so and offers Try again; somebody with no Souls, and nobody signed in, see no section, as before.
import test from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';
import { publishSession, type Session } from '../account/auth-session.ts';

/** A small DOM for real React mounting and click handlers, as launcher-home-intent.test.tsx uses. */
class Node_ {
  childNodes: Node_[] = []; parentNode: Node_ | null = null; attributes: Record<string, string> = {}; style: Record<string, string> = {}; nodeValue: string | null = null;
  readonly nodeType: number; readonly nodeName: string; readonly ownerDocument: unknown;
  constructor(nodeType: number, nodeName: string, ownerDocument: unknown) { this.nodeType = nodeType; this.nodeName = nodeName; this.ownerDocument = ownerDocument; }
  get tagName() { return this.nodeName; } get namespaceURI() { return 'http://www.w3.org/1999/xhtml'; }
  get firstChild() { return this.childNodes[0] ?? null; }
  get textContent(): string { return this.nodeValue ?? this.childNodes.map((c) => c.textContent).join(''); }
  set textContent(value: string) { this.childNodes = []; if (value) this.appendChild(Object.assign(new Node_(3, '#text', this.ownerDocument), { nodeValue: value })); }
  appendChild(child: Node_) { child.parentNode?.removeChild(child); this.childNodes.push(child); child.parentNode = this; return child; }
  insertBefore(child: Node_, before: Node_ | null) { child.parentNode?.removeChild(child); const i = before ? this.childNodes.indexOf(before) : -1; if (i < 0) this.childNodes.push(child); else this.childNodes.splice(i, 0, child); child.parentNode = this; return child; }
  removeChild(child: Node_) { this.childNodes = this.childNodes.filter((c) => c !== child); child.parentNode = null; return child; }
  setAttribute(key: string, value: string) { this.attributes[key] = String(value); } removeAttribute(key: string) { delete this.attributes[key]; }
  getAttribute(key: string) { return this.attributes[key] ?? null; } hasAttribute(key: string) { return key in this.attributes; }
  addEventListener() {} removeEventListener() {} focus() {} select() {} getRootNode() { return this.ownerDocument; }
  with(what: (n: Node_) => boolean): Node_[] { return [...(what(this) ? [this] : []), ...this.childNodes.flatMap((c) => c.with(what))]; }
}
const g = globalThis as Record<string, unknown>, kept = new Map<string, string>();
const doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {} };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g,
  createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
Object.defineProperty(globalThis, 'localStorage', { configurable: true, value: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } } });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, location: new URL('https://sim.example/'), addEventListener() {}, removeEventListener() {} });
const { createRoot } = await import('react-dom/client'), { HomeSouls } = await import('./HomeSouls.tsx');
await import('./HomeSoulCards.tsx');   // its chunk, so that the cards draw within one act

const HELD = 'soul.home-souls', soul = (id: string) => ({ id, name: `Soul ${id}`, description: '', bornAt: null, photoUrl: 'data:image/png;base64,AAAA', body: null, worlds: [] });
const answers = { list: (souls: unknown[], whole = true) => async () => new Response(JSON.stringify({ contract: 'my-souls/1', souls, whole })), status: (status: number) => async () => new Response('{}', { status }) };
const signedIn: Session = { mode: 'clerk', ready: true, authed: true, label: 'a@example.test', getToken: async () => 'test-token', login() {}, logout() {} };

async function home(held: number, answer: () => Promise<Response>, session: Session = signedIn) {
  kept.clear(); if (held) kept.set(HELD, String(held));
  const saved = globalThis.fetch, box = create('div'), root = createRoot(box as unknown as Element); let next = answer;
  globalThis.fetch = (() => next()) as typeof fetch;
  const settle = () => act(async () => { for (let i = 0; i < 20; i++) await new Promise((r) => setTimeout(r, 0)); });
  publishSession(session);
  await act(async () => { root.render(<HomeSouls />); }); await settle();
  const cls = (name: string) => box.with((n) => (n.attributes.class ?? '').split(' ').includes(name));
  const again = () => box.with((n) => 'data-my-souls-again' in n.attributes)[0];
  return { box, again, sees: () => ({ cards: cls('hs-card').length - cls('hs-hold').length, places: cls('hs-hold').length, again: !!again(), held: kept.get(HELD) ?? null }),
    press: async (then: () => Promise<Response>, by = () => { const b = again() as unknown as Record<string, { onClick: () => void }>; b[Object.keys(b).find((k) => k.startsWith('__reactProps'))!]!.onClick(); }) => { next = then; await act(async () => by()); await settle(); },
    close: async () => { await act(async () => { root.unmount(); }); globalThis.fetch = saved; } };
}

test('#9875 a list that could not be read keeps the places of the last visit and says so; Try again reads it', async () => {
  for (const answer of [answers.list([], false), answers.status(503), answers.status(401), async () => { throw new TypeError('offline'); }]) {
    const page = await home(3, answer);
    try {
      assert.deepEqual(page.sees(), { cards: 0, places: 3, again: true, held: '3' });
      assert.match(page.box.textContent, /Your Souls could not be read just now/);
      await page.press(answers.status(503));
      assert.deepEqual(page.sees(), { cards: 0, places: 3, again: true, held: '3' }, 'and again, when it fails again');
      await page.press(answers.list([soul('a'), soul('b')]));
      assert.deepEqual(page.sees(), { cards: 2, places: 0, again: false, held: '2' });
      assert.doesNotMatch(page.box.textContent, /could not be read/); assert.match(page.box.textContent, /My Souls 2/);
      await page.press(answers.status(503), () => publishSession({ ...signedIn, label: 'another label' }));
      assert.deepEqual(page.sees(), { cards: 0, places: 2, again: true, held: '2' }, 'the places are those of the last whole list');
    } finally { await page.close(); }
  }
});
test('#9875 the sign-in itself fails to answer: the same', async () => {
  const page = await home(3, answers.list([]), { ...signedIn, getToken: () => { throw new Error('the sign-in broke'); } });
  try { assert.deepEqual(page.sees(), { cards: 0, places: 3, again: true, held: '3' }); } finally { await page.close(); }
});
test('#9875 a list with a part missing shows what came, and the places of the rest', async () => {
  const page = await home(3, answers.list([soul('a')], false));
  try {
    assert.deepEqual(page.sees(), { cards: 1, places: 2, again: true, held: '3' });
    assert.match(page.box.textContent, /Some of your Souls could not be read just now/); assert.doesNotMatch(page.box.textContent, /My Souls 1/, 'no count of a part');
  } finally { await page.close(); }
});
test('no Souls, and nobody signed in: no section, and no places next time, as before', async () => {
  for (const [answer, session] of [[answers.list([]), signedIn], [answers.status(503), { ...signedIn, authed: false, label: null }]] as const) {
    const page = await home(3, answer, session);
    try { assert.deepEqual([page.box.childNodes.length, page.sees().held], [0, null]); } finally { await page.close(); }
  }
});
