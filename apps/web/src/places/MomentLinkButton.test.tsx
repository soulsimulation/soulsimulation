// #9874: the time panel's link button through the real component: Copied only when the link is on the clipboard.
import test from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';

/** A small DOM for real React mounting and click handlers, as god-ui/launcher-home-intent.test.tsx uses. */
class Node_ {
  childNodes: Node_[] = []; parentNode: Node_ | null = null; attributes: Record<string, string> = {}; style: Record<string, string> = {}; nodeValue: string | null = null; selected = false; value = '';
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
  addEventListener() {} removeEventListener() {} focus() {} select() { this.selected = true; } getRootNode() { return this.ownerDocument; }
  all(name: string): Node_[] { return [...(this.nodeName === name ? [this] : []), ...this.childNodes.flatMap((c) => c.all(name))]; }
}
const g = globalThis as Record<string, unknown>;
const doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {} };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g,
  createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true });
const { createRoot } = await import('react-dom/client'), { MomentLinkButton } = await import('./MomentLinkButton.tsx'), { manualCopyHint } = await import('../hud/clipboard.ts');

const clipboard = (value: unknown) => Object.defineProperty(globalThis, 'navigator', { configurable: true, value: { clipboard: value } });
const press = async (button: Node_) => { const key = Object.keys(button).find((k) => k.startsWith('__reactProps'))!; await act(async () => { (button as unknown as Record<string, { onClick: () => void }>)[key]!.onClick(); }); };

test('#9874 the link button says Copied only when the link is on the clipboard; refused, it shows the link to copy by hand', async (t) => {
  const before = Object.getOwnPropertyDescriptor(globalThis, 'navigator'), box = create('div'), root = createRoot(box as unknown as Element), written: string[] = [];
  t.mock.timers.enable({ apis: ['setTimeout'] });
  try {
    let moment = 7;
    await act(async () => { root.render(<MomentLinkButton link={() => `https://soul.example/w/eden#t=${moment}`} />); });
    const button = box.all('BUTTON')[0]!, says = () => button.textContent, field = () => box.all('INPUT')[0];
    // refused, and a page where there is no clipboard at all
    for (const refuses of [{ writeText: async () => { throw new Error('denied'); } }, undefined]) {
      clipboard(refuses); moment++;
      await press(button);
      assert.equal(says(), 'Link to this moment');
      assert.equal(field()?.value, `https://soul.example/w/eden#t=${moment}`, 'the link of the moment it was pressed at');
      assert.ok(field()!.selected, 'selected');
      assert.ok(box.textContent.includes(manualCopyHint));
    }
    await act(async () => { t.mock.timers.tick(60_000); });
    assert.ok(field(), 'it stays: copying by hand takes a while');
    // allowed
    clipboard({ writeText: async (text: string) => { written.push(text); } });
    await press(button);
    assert.deepEqual([written, says(), field()], [[`https://soul.example/w/eden#t=${moment}`], 'Copied', undefined]);
    await act(async () => { t.mock.timers.tick(4000); });
    assert.equal(says(), 'Link to this moment');
    // no moment yet: nothing to press
    await act(async () => { root.render(<MomentLinkButton link={null} />); });
    assert.ok(button.hasAttribute('disabled') || (button as unknown as { disabled?: boolean }).disabled);
  } finally { await act(async () => { root.unmount(); }); if (before) Object.defineProperty(globalThis, 'navigator', before); }
});
