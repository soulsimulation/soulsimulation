// #9959: the New Soul window ends by itself when the owner's new Soul has arrived, unless they still need it.
import test from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';

/** A small DOM for real React mounting and handlers, as god-ui/launcher-home-intent.test.tsx uses. */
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
const { createRoot } = await import('react-dom/client');
const { NewSoulDialog } = await import('./BringAgent.tsx');
const { onFollowSoulRequest, requestFollowSoul } = await import('../souls/follow-soul-request.ts');

const props = (node: Node_) => Object.entries(node).find(([key]) => key.startsWith('__reactProps'))![1] as { onClick(): void; onCopy(): void; onChange(e: { target: { value: string } }): void };
/** The open window: `press` a button or link by its words, `name` the Soul, `arrives` as the approval card or the page's own watch says it. */
async function opened() {
  const box = create('div'), root = createRoot(box as unknown as HTMLElement); let closed = 0; doc.activeElement = null;
  await act(async () => root.render(<NewSoulDialog worldUrl="https://sim.example/w/eden" worldName="Eden" onClose={() => { closed++; }}/>));
  const input = () => box.all('INPUT')[0]!;
  return {
    box, input, closed: () => closed, end: () => act(async () => root.unmount()),
    press: (words: string) => act(async () => { props([...box.all('BUTTON'), ...box.all('A')].find((b) => b.textContent.startsWith(words))!).onClick(); }),
    selects: () => act(async () => { props(box.all('P').find((p) => p.getAttribute('class') === 'bring-agent-prompt')!).onCopy(); }),
    name: (value: string) => act(async () => { props(input()).onChange({ target: { value } }); }),
    arrives: (approved = true) => act(async () => { requestFollowSoul('s_abc-7', window, approved); }),
    here: () => box.textContent.includes('Your new Soul is here.'),
  };
}

test('its line copied, by the button or by hand, or the chat app\'s address taken: the window closes when the Soul arrives', async () => {
  for (const take of [
    async (w: Awaited<ReturnType<typeof opened>>) => { await w.name('Ada'); await w.press('Copy prompt'); },
    async (w: Awaited<ReturnType<typeof opened>>) => { await w.selects(); },
    async (w: Awaited<ReturnType<typeof opened>>) => { await w.press('I use a chat app'); await w.press('Copy address'); },
    async (w: Awaited<ReturnType<typeof opened>>) => { await w.press('I use a chat app'); await w.press('Add Souls to Claude'); },
    async (w: Awaited<ReturnType<typeof opened>>) => { await w.press('I use a chat app'); await w.press('ChatGPT'); await w.press('Open ChatGPT Plugins'); },
  ]) {
    const w = await opened();
    await take(w); assert.equal(w.closed(), 0);
    await w.arrives(false); assert.equal(w.closed(), 0, 'the camera going to another Soul is no arrival');
    await w.arrives(); assert.equal(w.closed(), 1);
    await w.end();
  }
});

test('it stays while the person types in it or has not copied its line yet, says so, and one button goes to the Soul', async () => {
  for (const [why, busy] of Object.entries({
    'nothing copied': async () => {},
    'another name since': async (w: Awaited<ReturnType<typeof opened>>) => { await w.press('Copy prompt'); await w.name('Bea'); },
    typing: async (w: Awaited<ReturnType<typeof opened>>) => { await w.press('Copy prompt'); doc.activeElement = w.input(); },
  })) {
    const w = await opened(); await busy(w); assert.equal(w.here(), false);
    await w.arrives(); assert.deepEqual([w.closed(), w.here()], [0, true], why);
    const asked: string[] = [], off = onFollowSoulRequest((id) => asked.push(id));
    await w.press('Go to your Soul'); off(); assert.deepEqual([w.closed(), asked], [1, ['s_abc-7']], why);
    await w.end();
  }
});
