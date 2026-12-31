// node --import ./tools/test-harness/web-loader.mjs --test apps/web/src/god-ui/operator-request.test.tsx
// A login that asks to act as an operator of the site is no ordinary one: its card says what it may do, and only an
// approval from a card that said so carries the word the directory asks for (directoryd `pairing/account.rs`).
import test from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';
import { publishSession, type Session } from '../account/auth-session.ts';

/** A small DOM for real React mounting and click handlers, as home-souls-retire.test.tsx uses. */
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
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, location: new URL('https://soul.example/w/hamlet/'), addEventListener() {}, removeEventListener() {} });
const { createRoot } = await import('react-dom/client'), { ApprovalCard } = await import('./ApprovalDialog.tsx');

const signedIn: Session = { mode: 'clerk', ready: true, authed: true, label: 'a@example.test', getToken: async () => 'test-token', login() {}, logout() {} };
const id = `aq_${'c'.repeat(32)}`;
const request = { id, kind: 'login', status: 'pending', agentLabel: 'an agent', device: { name: 'studio' }, soul: null, confirm: 'K7QX', createdAt: Date.now(), inWindow: true };

/** The card of `more` on that request, approved: its words, and the body that was sent. */
async function approved(more: object) {
  const sent: unknown[] = [], saved = globalThis.fetch, box = create('div'), root = createRoot(box as unknown as Element);
  globalThis.fetch = (async (_path: string, init: RequestInit) => {
    if (init.method === 'POST') sent.push(JSON.parse(String(init.body)));
    return Response.json({ request: { ...request, ...more, status: init.method === 'POST' ? 'ready' : 'pending' } });
  }) as typeof fetch;
  publishSession(signedIn);
  const settled = async () => { for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0)); };
  try {
    await act(async () => { root.render(<ApprovalCard id={id} signedIn onDone={() => {}} />); await settled(); });
    const words = box.textContent, button = box.buttons().find((b) => b.textContent === 'Approve');
    assert.ok(button, words);
    const props = button[Object.keys(button).find((k) => k.startsWith('__reactProps$')) as keyof Node_] as unknown as { onClick(): void };
    await act(async () => { props.onClick(); await settled(); });
    return { words, sent };
  } finally { await act(async () => root.unmount()); globalThis.fetch = saved; }
}

test('an operator\'s login says what it may do before it is approved, and is approved as one', async () => {
  const { words, sent } = await approved({ operator: true });
  assert.match(words, /Operator of this site/);
  assert.match(words, /asks to act as an operator of this site for you/);
  assert.match(words, /For 30 days it will be able to edit every world of this site as its operator/);
  assert.doesNotMatch(words, /see your Souls/);
  assert.deepEqual(sent, [{ operator: true }]);
});

test('an ordinary login\'s card and approval are as they were', async () => {
  const { words, sent } = await approved({});
  assert.match(words, /asks to connect to your account\..*see your Souls on this site/);
  assert.doesNotMatch(words, /operator/i);
  assert.deepEqual(sent, [{}]);
});
