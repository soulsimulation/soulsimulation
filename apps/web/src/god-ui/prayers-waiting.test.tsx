// #9895: the prayers waiting for a world's creator: how many wait in all, reading on, one put aside, and a list that
// could not be read says so. The directory's side is v2/crates/directoryd/tests/letters.rs.
import test, { type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';
import type { V2Prayer, V2Prayers } from '../v2-engine/creator-socket.ts';
import type { PrayerSource } from './Prayers.tsx';

/** A small DOM for real React mounting, effects and handlers, as optional-part.test.tsx uses. */
class Element_ {
  childNodes: Element_[] = []; parentNode: Element_ | null = null;
  attributes: Record<string, string> = {}; style: Record<string, string> = {}; nodeValue: string | null = null; value = '';
  readonly nodeType: number; readonly nodeName: string; readonly ownerDocument: unknown;
  constructor(nodeType: number, nodeName: string, ownerDocument: unknown) { this.nodeType = nodeType; this.nodeName = nodeName; this.ownerDocument = ownerDocument; }
  get tagName() { return this.nodeName; } get namespaceURI() { return 'http://www.w3.org/1999/xhtml'; }
  get firstChild() { return this.childNodes[0] ?? null; }
  get textContent(): string { return this.nodeValue ?? this.childNodes.map((c) => c.textContent).join(''); }
  set textContent(value: string) { this.childNodes = []; if (value) this.appendChild(Object.assign(new Element_(3, '#text', this.ownerDocument), { nodeValue: value })); }
  appendChild(child: Element_) { child.parentNode?.removeChild(child); this.childNodes.push(child); child.parentNode = this; return child; }
  insertBefore(child: Element_, before: Element_ | null) { child.parentNode?.removeChild(child); const i = before ? this.childNodes.indexOf(before) : -1; if (i < 0) this.childNodes.push(child); else this.childNodes.splice(i, 0, child); child.parentNode = this; return child; }
  removeChild(child: Element_) { this.childNodes = this.childNodes.filter((c) => c !== child); child.parentNode = null; return child; }
  setAttribute(key: string, value: string) { this.attributes[key] = String(value); }
  removeAttribute(key: string) { delete this.attributes[key]; }
  getAttribute(key: string) { return this.attributes[key] ?? null; } hasAttribute(key: string) { return key in this.attributes; }
  addEventListener() {} removeEventListener() {} focus() {} select() {}
  getRootNode() { return this.ownerDocument; }
  find(attr: string): Element_[] { return [...(attr in this.attributes ? [this] : []), ...this.childNodes.flatMap((c) => c.find(attr))]; }
}
const g = globalThis as Record<string, unknown>;
const doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {} };
const create = (name: string) => new Element_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name),
  createTextNode: (text: string) => Object.assign(new Element_(3, '#text', doc), { nodeValue: text }), defaultView: g });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, location: new URL('https://soul.example/w/hamlet/'),
  addEventListener() {}, removeEventListener() {} });
const { PrayersWaiting, howMany } = await import('./Prayers.tsx');
const { createRoot } = await import('react-dom/client');

const prayer = (n: number): V2Prayer => ({ id: `p_${n}`, soul: `soul-${n}`, text: `letter ${n}`, at: 1_800_000_000 + n, state: 'waiting', answer: null, answered_at: null });
const range = (from: number, to: number) => Array.from({ length: from - to + 1 }, (_, i) => prayer(from - i));

async function mounted(t: TestContext, waiting: PrayerSource['waiting'], setAside?: PrayerSource['setAside']) {
  t.mock.timers.enable({ apis: ['setInterval'] });
  const did: unknown[][] = [], container = create('div');
  const source: PrayerSource = { waiting, answer: async (...a) => { did.push(['answer', ...a]); }, setAside: setAside ?? (async (...a) => { did.push(['aside', ...a]); }), nameOf: (grant) => `Soul ${grant.slice(5)}` };
  const root = createRoot(container as unknown as Element);
  await act(async () => { root.render(<PrayersWaiting source={source} />); });
  t.after(() => act(async () => { root.unmount(); }));
  const one = (attr: string) => { const n = container.find(attr)[0]; assert.ok(n, `${attr} is there`); return n; };
  return {
    did, find: (attr: string) => container.find(attr), text: () => container.textContent,
    listed: () => container.find('data-prayer').map((n) => n.attributes['data-prayer']),
    press: (attr: string) => act(async () => { (Object.entries(one(attr)).find(([k]) => k.startsWith('__reactProps'))![1] as { onClick(): void }).onClick(); }),
    later: () => act(async () => { t.mock.timers.tick(10_000); }),
  };
}

test('#9895: the newest prayers with how many wait in all; the older ones are read on, and back', async (t) => {
  const asked: (string | null)[] = [];
  const page = await mounted(t, async (after): Promise<V2Prayers> => {
    asked.push(after);
    return after ? { prayers: [prayer(1)], waiting: 101, more: null } : { prayers: range(101, 2), waiting: 101, more: 'w.0.2' };
  });
  assert.match(page.text(), /^101 prayers waiting/);
  assert.equal(page.listed()[0], 'p_101');
  assert.equal(page.find('data-prayers-newest').length, 0);
  await page.press('data-prayers-more');
  assert.deepEqual(page.listed(), ['p_1']);
  assert.equal(page.find('data-prayers-more').length, 0, 'the end');
  await page.later();
  assert.deepEqual(asked, [null, 'w.0.2', 'w.0.2'], 'the page shown is the one read again');
  await page.press('data-prayers-newest');
  assert.equal(page.listed()[0], 'p_101');
});

test('#9895: a prayer is put aside without an answer, and taken back', async (t) => {
  let away = false;
  const page = await mounted(t, async () => ({ prayers: away ? [] : [prayer(1)], waiting: away ? 0 : 1, more: null }));
  away = true;
  await page.press('data-put-aside');
  assert.deepEqual(page.did, [['aside', 'p_1', true]]);
  assert.deepEqual(page.listed(), []);
  assert.match(page.text(), /Put aside without an answer\. Soul 1 gets no message\./);
  away = false;
  await page.press('data-put-back');
  assert.deepEqual(page.did.at(-1), ['aside', 'p_1', false]);
  assert.deepEqual(page.listed(), ['p_1']);
  assert.equal(page.find('data-put-back').length, 0);
});

test('#9895: "Put aside", with its Undo, stands where the prayer stood, not under a hundred others', async (t) => {
  let away = false;
  const page = await mounted(t, async () => ({ prayers: range(100, 1).filter((p) => !away || p.id !== 'p_100'), waiting: 100, more: null }));
  away = true;
  await page.press('data-put-aside'); // the first shown
  const rows = page.find('data-prayer')[0].parentNode!.childNodes;
  assert.equal(rows.length, 100);
  assert.match(rows[0].textContent, /^Put aside without an answer\. Soul 100 gets no message\. Undo$/);
});

test('#9895: prayers that could not be read are said to be unread, and a list already shown stays', async (t) => {
  let fails = true;
  const page = await mounted(t, async () => { if (fails) throw new Error('The world did not answer in time. Try again.'); return { prayers: [prayer(1)], waiting: 1, more: null }; });
  assert.equal(page.find('data-prayers-unread').length, 1);
  assert.match(page.text(), /could not be read, so some may be waiting\. The world did not answer in time\. The page keeps trying\./);
  fails = false;
  await page.later();
  assert.equal(page.find('data-prayers-unread').length, 0);
  assert.deepEqual(page.listed(), ['p_1']);
  fails = true;
  await page.later();
  assert.deepEqual(page.listed(), ['p_1']);
  assert.match(page.text(), /may be out of date/);
});

test('#9895: a press that failed says so, and no longer than the list needs to be read well twice', async (t) => {
  let reads = true;
  const page = await mounted(t, async () => { if (!reads) throw new Error('No.'); return { prayers: [prayer(1)], waiting: 1, more: null }; }, async () => { throw new Error('The world did not answer in time.'); });
  await page.press('data-put-aside');
  assert.match(page.find('data-prayer')[0].textContent, /The world did not answer in time\./, 'said at the prayer that was pressed');
  reads = false;
  await page.later(); await page.later();
  assert.match(page.text(), /The world did not answer in time\./, 'a read that failed clears nothing');
  reads = true;
  await page.later();
  assert.match(page.text(), /The world did not answer in time\./, 'there for ten seconds at the least');
  await page.later();
  assert.doesNotMatch(page.text(), /did not answer/);
  assert.deepEqual(page.listed(), ['p_1']);
});

test('#9895: a world that never answers is said to be unread, though a question is given up only as the next falls due', async (t) => {
  const open: ((e: Error) => void)[] = [];
  let hangs = false;
  const page = await mounted(t, () => (hangs ? new Promise((_, no) => { open.push(no); }) : Promise.resolve({ prayers: [prayer(1)], waiting: 1, more: null })));
  hangs = true;
  await page.later(); // asked, and no answer comes
  await page.later(); // the next falls due just before the first is given up
  assert.equal(open.length, 1, 'one question at a time');
  await act(async () => { open[0](new Error('The world did not answer in time. Try again.')); });
  assert.equal(page.find('data-prayers-unread').length, 1);
  assert.deepEqual(page.listed(), ['p_1']);
  hangs = false;
  await page.later();
  assert.equal(page.find('data-prayers-unread').length, 0);
});

test('#9895: with none waiting nothing shows', async (t) => {
  const page = await mounted(t, async () => ({ prayers: [], waiting: 0, more: null }));
  assert.equal(page.text(), '');
});

test('#9895: a directory from before it: its list and answers as they were, no more promised', async (t) => {
  const page = await mounted(t, async () => ({ prayers: range(100, 1), waiting: null, more: null }));
  assert.match(page.text(), /^100 or more prayers waiting/);
  assert.equal(page.find('data-answer').length, 100);
  assert.equal(page.find('data-put-aside').length + page.find('data-prayers-more').length, 0);
  assert.deepEqual([howMany(1, null), howMany(3, null), howMany(100, 240), howMany(1, 1)], ['1 prayer', '3 prayers', '240 prayers', '1 prayer']);
});
