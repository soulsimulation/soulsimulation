// node --import ./tools/test-harness/web-loader.mjs --test apps/web/src/god-ui/home-souls-retire.test.tsx
// #9902: a Soul whose world is archived is retired from its card on the home page, through the real component: asked
// once, sent only on the owner's yes, and never offered for a Soul whose own world's page opens.
import test from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';
import { publishSession, type Session } from '../account/auth-session.ts';
import type { HomeSoul, HomeWorld } from './HomeSouls.tsx';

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
  addEventListener() {} removeEventListener() {} focus() {} getRootNode() { return this.ownerDocument; }
  buttons(): Node_[] { return [...(this.nodeName === 'BUTTON' ? [this] : []), ...this.childNodes.flatMap((c) => c.buttons())]; }
}
const g = globalThis as Record<string, unknown>;
const doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {} };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g,
  createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, location: new URL('https://sim.example/'), addEventListener() {}, removeEventListener() {} });
const { createRoot } = await import('react-dom/client'), { default: HomeSoulCards } = await import('./HomeSoulCards.tsx');

const signedIn: Session = { mode: 'clerk', ready: true, authed: true, label: 'a@example.test', getToken: async () => 'test-token', login() {}, logout() {} };
const soul = (name: string, n: number, world: HomeWorld, bornAt: number | null = null): HomeSoul => ({ id: `s_a${n}-0`, name, description: '', bornAt, photoUrl: null, body: null, worlds: [world] });
const gale = soul('Gale', 1, { slug: 'orchard', name: 'The Orchard', url: null, archived: true });
const fern = soul('Fern', 2, { slug: 'fresh', name: 'Fresh Fields', url: '/w/fresh/' });

/** The cards with `souls`, and what each POST was; `answers` are the directory's, one after another. */
async function cards(souls: HomeSoul[], answers: (() => Response)[] = []) {
  const sent: { path: string; auth: string | null; body: unknown }[] = [], saved = globalThis.fetch;
  const box = create('div'), root = createRoot(box as unknown as Element);
  globalThis.fetch = (async (path: string, init: RequestInit) => { sent.push({ path, auth: new Headers(init.headers).get('authorization'), body: JSON.parse(String(init.body)) }); return answers.shift()!(); }) as typeof fetch;
  publishSession(signedIn);
  await act(async () => { root.render(<HomeSoulCards souls={souls} />); });
  const click = (label: string) => act(async () => {
    const button = box.buttons().find((b) => b.textContent.includes(label)); assert.ok(button, `${label} in: ${box.textContent}`);
    const props = button[Object.keys(button).find((k) => k.startsWith('__reactProps$')) as keyof Node_] as unknown as { onClick(): void };
    props.onClick(); for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0));
  });
  return { box, sent, click, labels: () => box.buttons().map((b) => b.textContent), done: async () => { await act(async () => root.unmount()); globalThis.fetch = saved; } };
}

test('a Soul of an archived world is retired from its card: asked once, a No sends nothing, a Yes retires that Soul', async () => {
  const at = await cards([gale, fern], [() => Response.json({ refused: 'store' }, { status: 500 }), () => Response.json({ ok: true })]);
  try {
    await at.click('Gale');
    assert.match(at.box.textContent, /Gale is not retired, and nothing of it is lost/);
    await at.click('Retire Gale');
    assert.match(at.box.textContent, /Retire Gale for good\? Gale leaves every world and cannot come back\./);
    await at.click('Keep Gale');
    assert.doesNotMatch(at.box.textContent, /for good/);
    assert.deepEqual(at.sent, [], 'nothing is sent before a yes');
    await at.click('Retire Gale'); await at.click('Retire for good');
    assert.match(at.box.textContent, /Not retired\. Try again in a moment\./, 'a failure is said, and the button stays');
    await at.click('Retire for good');
    assert.deepEqual(at.sent, Array(2).fill({ path: '/v1/account/souls/retire', auth: 'Bearer test-token', body: { soul: 'soul-a1-0', confirm: true } }));
    assert.match(at.box.textContent, /Gale is retired and has left for good\./);
    assert.doesNotMatch(at.box.textContent, /not retired|World archived/i, 'the card and its details say one thing');
    assert.ok(!at.labels().some((l) => l.startsWith('Retire')));
  } finally { await at.done(); }
});

test('one the directory says is retired already is a retire done', async () => {
  const at = await cards([gale], [() => Response.json({ refused: 'soul-retired' }, { status: 400 })]);
  try { await at.click('Gale'); await at.click('Retire Gale'); await at.click('Retire for good'); assert.match(at.box.textContent, /Gale is retired and has left for good/); } finally { await at.done(); }
});

test('no Retire on the home for a Soul whose world opens, nor for one the directory does not hold', async () => {
  for (const other of [fern, soul('Moss', 3, { slug: 'old', name: 'Old', url: null, archived: true }, 1_700_000_000_000)]) {
    const at = await cards([other]);
    try { await at.click(other.name); assert.ok(!at.labels().some((l) => l.startsWith('Retire')), at.labels().join()); } finally { await at.done(); }
  }
});
