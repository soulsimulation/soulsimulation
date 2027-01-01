// The time panel's own part: opened before it is here, it shows when it comes; closed again, it does not; ahead of all that it is
// fetched in a quiet moment.   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/hud/time-panel-part.test.tsx
import test from 'node:test';
import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { act, type ComponentProps } from 'react';

// The part itself, held back until `come` is called; `asked` counts how often the page asked for it.
let asked = 0, come = () => {};
(globalThis as { __part?: Promise<void> }).__part = new Promise<void>((ok) => { come = ok; });
registerHooks({
  resolve: (to, from, next) => { if (to !== './TimePanel.tsx' || !/\/time-panel-part\.tsx(\?|$)/.test(from.parentURL ?? '')) return next(to, from); asked++; return { url: `data:text/javascript,await globalThis.__part; if (globalThis.__gone) throw Error('gone'); export const TimePanel = (p) => p.was; //${asked}`, shortCircuit: true }; },
});

/** A small DOM for real React mounting, as MomentLinkButton.test.tsx uses. */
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
  addEventListener() {} removeEventListener() {} getRootNode() { return this.ownerDocument; }
}
const g = globalThis as Record<string, unknown>, doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {} };
Object.assign(doc, { createElement: (n: string) => new Node_(1, n.toUpperCase(), doc), defaultView: g, createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
const heard = new EventTarget();
Object.assign(g, { addEventListener: heard.addEventListener.bind(heard), removeEventListener: heard.removeEventListener.bind(heard), document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true });
const { createRoot } = await import('react-dom/client'), { TimePanel, fetchTimePanel } = await import('./time-panel-part.tsx');
const mount = () => { const box = new Node_(1, 'DIV', doc), root = createRoot(box as unknown as Element); return { box, show: (was: string | null) => act(async () => { root.render(<main>world{was !== null && <TimePanel {...{ was, coming: () => {} } as unknown as ComponentProps<typeof TimePanel>} />}</main>); }), end: () => act(async () => root.unmount()) }; };
const tick = (ms = 0) => act(async () => { await new Promise((ok) => setTimeout(ok, ms)); });

test('the panel is asked for in a quiet moment, not at the start, and not when it is called off', async () => {
  assert.equal(asked, 0, 'the page itself does not bring it');
  const off = fetchTimePanel(); off(); await tick(400); assert.equal(asked, 0);
  fetchTimePanel(); assert.equal(asked, 0, 'not at once'); await tick(400); assert.equal(asked, 1);
});

test('a press on the clock before the part is there opens the panel when it comes; closed again, it stays closed; the page goes on meanwhile', async () => {
  const kept = mount(), closed = mount();
  await kept.show('7:17 AM'); await closed.show('7:17 AM');
  assert.deepEqual([kept.box.textContent, closed.box.textContent], ['world', 'world'], 'not there yet, and nothing else is touched');
  await closed.show(null); await kept.show('7:18 AM');
  come(); await tick(20);
  assert.deepEqual([kept.box.textContent, closed.box.textContent], ['world7:18 AM', 'world']);
  const later = mount(); await later.show('8:00 AM'); assert.equal(later.box.textContent, 'world8:00 AM', 'here by now: at once');
  await kept.end(); await closed.end(); await later.end();
});

test('a pressed panel that does not come says so in one line, reloads nothing by itself, and is asked for again at the next press', async () => {
  const src = await (await import('node:fs/promises')).readFile(new URL('./time-panel-part.tsx', import.meta.url), 'utf8');
  assert.match(src, /loadAlone\(\(\) => import\('\.\/TimePanel\.tsx'\)\)/, 'its failure is its own affair (quietly.test.ts)');
  assert.match(src, /onPointerDown=\{\(e\) => e\.stopPropagation\(\)\}>\s*<button/, 'a press on the line is not one outside the panel, which would put it away');
  const fresh = './time-panel-part.tsx?again.tsx', { TimePanel: Part } = await import(fresh) as { TimePanel: typeof TimePanel };   // its own copy: nothing loaded yet
  const says: boolean[] = [], coming = (is: boolean) => { says.push(is); }, was = asked, box = new Node_(1, 'DIV', doc), root = createRoot(box as unknown as Element);
  const show = (open: boolean) => act(async () => { root.render(<main>world{open && <Part {...{ was: '9:00 AM', coming } as unknown as ComponentProps<typeof TimePanel>} />}</main>); });
  let reloads = 0; (globalThis as { location?: unknown }).location = { reload: () => { reloads++; } };
  g.__gone = true; await show(true); assert.deepEqual(says, [true], 'the clock is told it is on its way');
  await tick(1200); assert.equal(box.textContent, 'worldThe time controls did not load · Reload the page'); assert.equal(asked - was, 2, 'tried once more first');
  assert.deepEqual([says.at(-1), reloads], [false, 0]);
  await show(false); g.__gone = false; await show(true); await tick(20); assert.equal(box.textContent, 'world9:00 AM');
  await act(async () => { root.unmount(); });
});
