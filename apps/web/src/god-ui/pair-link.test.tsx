// #11909, #5764: a request approved on the agent's link while the page's card asks: the card stays, says the Soul is
// arriving, and the page waits for no other. The directory answers after 60 ms, as a real one takes time: with instant
// answers the card's going was never seen.
import test from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';
class Node_ {
  childNodes: Node_[] = []; parentNode: Node_ | null = null; attributes: Record<string, string> = {}; style: Record<string, string> = {}; nodeValue: string | null = null;
  readonly nodeType: number; readonly nodeName: string; readonly ownerDocument: unknown;
  constructor(nodeType: number, nodeName: string, ownerDocument: unknown) { this.nodeType = nodeType; this.nodeName = nodeName; this.ownerDocument = ownerDocument; }
  get tagName() { return this.nodeName; } get namespaceURI() { return 'http://www.w3.org/1999/xhtml'; }
  get firstChild() { return this.childNodes[0] ?? null; }
  get textContent(): string { return this.nodeValue ?? this.childNodes.map(c => c.textContent).join(''); }
  set textContent(value: string) { this.childNodes = []; if (value) this.appendChild(Object.assign(new Node_(3, '#text', this.ownerDocument), { nodeValue: value })); }
  appendChild(child: Node_) { child.parentNode?.removeChild(child); this.childNodes.push(child); child.parentNode = this; return child; }
  insertBefore(child: Node_, before: Node_ | null) { child.parentNode?.removeChild(child); const i = before ? this.childNodes.indexOf(before) : -1; if (i < 0) this.childNodes.push(child); else this.childNodes.splice(i, 0, child); child.parentNode = this; return child; }
  removeChild(child: Node_) { this.childNodes = this.childNodes.filter(c => c !== child); child.parentNode = null; return child; }
  setAttribute(key: string, value: string) { this.attributes[key] = String(value); } removeAttribute(key: string) { delete this.attributes[key]; }
  getAttribute(key: string) { return this.attributes[key] ?? null; } hasAttribute(key: string) { return key in this.attributes; }
  addEventListener() {} removeEventListener() {} focus() {} select() {} getRootNode() { return this.ownerDocument; } querySelector() { return null; } querySelectorAll() { return []; }
  all(name: string): Node_[] { return [...(this.nodeName === name ? [this] : []), ...this.childNodes.flatMap(c => c.all(name))]; }
}
const g = globalThis as Record<string, unknown>, page = new EventTarget();
const doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {}, querySelector: () => null, createRange: () => ({ selectNodeContents() {} }) };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g, createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, getSelection: () => null, location: new URL('https://sim.example/w/eden/'),
  addEventListener: page.addEventListener.bind(page), removeEventListener: page.removeEventListener.bind(page), dispatchEvent: page.dispatchEvent.bind(page) });
const kept = () => { const m = new Map<string, string>(); return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => { m.set(k, String(v)); }, removeItem: (k: string) => { m.delete(k); } }; };
Object.assign(doc, { hidden: false });
Object.defineProperty(g, 'sessionStorage', { value: kept(), configurable: true }); Object.defineProperty(g, 'localStorage', { value: kept(), configurable: true });
Object.assign(g, { HTMLDialogElement: class {}, MutationObserver: class { observe() {} disconnect() {} } });
let waiting: unknown[] = [], souls: unknown[] = [], fail = false;
g.fetch = async (url: string) => {
  const u = String(url); await new Promise((r) => setTimeout(r, 60));
  if (u.includes('/v1/pair/waiting')) return fail ? new Response('{}', { status: 503 }) : Response.json({ waiting });
  if (u.includes('/v1/account/souls')) return Response.json({ souls });
  return Response.json({}, { status: 404 });
};
const { createRoot } = await import('react-dom/client');
const { publishSession } = await import('../account/auth-session.ts');
publishSession({ mode: 'dev', ready: true, authed: true, label: 'p', getToken: async () => 'dev:pat', login() {}, logout() {} } as never);
const { V2PairApprovals } = await import('./V2PairDialog.tsx');
const wa = await import('./window-approvals.ts') as Record<string, any>;
const wait = async (ms: number) => { for (let t = 0; t < ms; t += 10) await act(async () => { await new Promise((r) => setTimeout(r, 10)); }); };   // drawn every 10 ms, as a page does
const ask = (code: string, yours?: boolean) => ({ code, device: 'laptop', label: 'Claude Code', soul: null, age: 0, former: null, name: null, ...(yours === undefined ? {} : { yours, near: true }) });
for (const [what, yours] of [['unmarked (today\'s client)', false], ['marked', true]] as const) test(`approved on the link: ${what}`, async () => {
  waiting = []; souls = []; fail = false;
  wa.newSoulAsked?.();
  const box = create('div'), root = createRoot(box as unknown as HTMLElement);
  await act(async () => root.render(<V2PairApprovals place={{ directory: 'https://d.example' }} />));
  const code = yours ? 'LMNP-QRST' : 'BCDF-GHJK';
  waiting = [ask(code, yours)];
  for (let t = 0; t < 4000 && !box.textContent.includes(code); t += 100) await wait(100);
  assert.match(box.textContent, new RegExp(code));
  await wait(300);   // the card has read which Souls are the person's already
  waiting = []; souls = [{ soul: 'soul-new1', world: 'eden', name: 'Wren' }];
  for (let t = 0; t < 8000 && !/arriving/.test(box.textContent); t += 100) await wait(100);
  const text = box.textContent; await act(async () => root.unmount());
  assert.match(text, /arriving/);
  assert.equal(wa.newSoulAwaited(), null, 'its Soul came: this page waits for no other');
});
test('one failed poll while the card asks', async () => {
  wa.newSoulCame?.(); waiting = [ask('VWXZ-BCDF', false)]; souls = []; fail = false; wa.newSoulAsked?.();
  const box = create('div'), root = createRoot(box as unknown as HTMLElement);
  await act(async () => root.render(<V2PairApprovals place={{ directory: 'https://d.example' }} />));
  await wait(500); assert.match(box.textContent, /VWXZ/);
  fail = true; await wait(2300); const text = box.textContent; await act(async () => root.unmount());
  assert.match(text, /VWXZ/);
});
