// #12244: a Soul's line (`now "<line>"`) stands on its card for a visitor who isn't signed in, read from the directory:
// the real SoulFocus and SoulCard on a page of a world the new engine runs, with a stand-in directory.
import test, { mock } from 'node:test';
import assert from 'node:assert/strict';
import { act, createElement as h } from 'react';

/** A small DOM for real React mounting, as soul-retire.test.tsx uses. */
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
  addEventListener() {} removeEventListener() {} focus() {} select() {} getRootNode() { return this.ownerDocument; }
  /** The card's line as a reader sees it, or null. */
  line(): string | null { return this.attributes['data-now'] === '1' ? this.textContent : this.childNodes.map(c => c.line()).find(x => x !== null) ?? null; }
}
const g = globalThis as Record<string, unknown>, page = new EventTarget();
const doc: Record<string, unknown> = { activeElement: null, visibilityState: 'visible', hidden: false, addEventListener() {}, removeEventListener() {} };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g,
  createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, location: new URL('http://localhost:5960/w/eden/'),
  addEventListener: page.addEventListener.bind(page), removeEventListener: page.removeEventListener.bind(page), dispatchEvent: page.dispatchEvent.bind(page),
  WebSocket: class { readyState = 0; send() {} close() {} },
  __simConfig: { v2Stream: '/s/w/x-0/views/a/b/', v2Gateway: '/v2/ws', v2Directory: '/' } });
const { publishSession } = await import('../account/auth-session.ts');
const { createRoot } = await import('react-dom/client');
const { SoulFocus } = await import('../souls/SoulFocus.tsx');
const { soulIdOf } = await import('./bridge.ts');
const { grantOf, ANSWER_MS, LINE_MS } = await import('./soul-line.ts');
const grant = `soul-${'ab'.repeat(16)}-1`, id = soulIdOf(grant);

/** A visitor's page that follows the Soul; `answer` is the directory's to each read of its line (null: it takes the read
 *  and never answers), and `hung`: neither does anybody else. */
async function visitorsPage(answer: () => Response | null, past?: () => string | null, hung = false) {
  const saved = globalThis.fetch, asked: { body: unknown; auth: string | null; credentials: unknown }[] = [];
  let open = 0;
  const never = (init?: RequestInit) => new Promise<Response>((_, no) => { open++; init?.signal?.addEventListener('abort', () => { open--; no(init.signal!.reason); }, { once: true }); });
  const others: string[] = [];
  globalThis.fetch = async (input, init) => {
    const path = new URL(String(input), 'http://localhost:5960').pathname;
    if (path !== '/v1/account/now') { others.push(path); return hung ? never(init) : Response.json({}, { status: 404 }); }
    asked.push({ body: JSON.parse(String(init!.body)), auth: new Headers(init!.headers).get('authorization'), credentials: init!.credentials });
    return answer() ?? never(init);
  };
  const session = { mode: 'clerk' as const, ready: true, authed: false, scope: null, label: null, getToken: async () => null, login() {}, logout() {} };
  publishSession(session);
  const soul = { id, entityId: 'h_1', name: 'Fern', description: '', doing: '', energy: 'fine', body: { state: 'awake', doing: null, since: 0 } };
  const sim = { me: null, edge: [], conn: { welcome: { worldId: 'eden', epoch: 'v2' }, replica: { souls: new Map([[id, soul]]), entities: {}, tick: 0 } } };
  const box = create('div'), root = createRoot(box as unknown as Element);
  const settle = () => act(async () => { for (let i = 0; i < 20; i++) await new Promise(r => setImmediate(r)); });
  const shared = { sim, api: async () => ({ status: 503, data: {} }), auth: { ...session, debug: { accountIdentity: null, privyUserId: null, wallet: null, linked: [] } } } as never as Parameters<typeof SoulFocus>[0];
  await act(async () => { root.render(h(SoulFocus, { ...shared, selected: id, select: () => {}, manage: () => {}, ...(past ? { past } : {}) })); });
  await settle();
  const tick = async (ms: number) => { await act(async () => { mock.timers.tick(ms); }); await settle(); };
  return { asked, others, open: () => open, tick, line: () => box.line(), text: () => box.textContent, later: () => tick(LINE_MS),
    close: async () => { await act(async () => { root.unmount(); }); globalThis.fetch = saved; } };
}
const at = Math.floor(Date.now() / 1000) - 180, says = (text: string | null) => Response.json({ now: text === null ? {} : { [grant]: { text, at } } });

// First: a card that has had an answer about visitors and worlds does not ask for them again.
test('nobody answers: each read of the card ends after five seconds, and the line is asked for again', async () => {
  mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  const limit = mock.method(AbortSignal, 'timeout', (ms: number) => { const c = new AbortController(); setTimeout(() => c.abort(new DOMException('too late', 'TimeoutError')), ms); return c.signal; });
  let up = false;
  const p = await visitorsPage(() => up ? says('Mending the nets') : null, undefined, true);
  try {
    assert.deepEqual([p.asked.length, [...p.others].sort(), p.open()], [1, ['/__sim/worlds.json', '/w/eden/v1/world/visitors'], 3]);
    await p.tick(ANSWER_MS - 1); assert.equal(p.open(), 3);
    await p.tick(1); assert.equal(p.open(), 0, 'none is left open');
    up = true; await p.tick(LINE_MS);
    assert.equal(p.asked.length, 2); assert.match(p.line() ?? '', /^Mending the nets/);
  } finally { await p.close(); limit.mock.restore(); mock.timers.reset(); }
});

test('a visitor reads the line on the card, with its age; changed it changes, cleared it goes', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  let line: string | null = 'Mending the nets by the lake';
  const p = await visitorsPage(() => says(line));
  try {
    assert.equal(p.line(), 'Mending the nets by the lake · 3 min ago', p.text());
    assert.deepEqual(p.asked, [{ body: { souls: [grant] }, auth: null, credentials: 'omit' }], 'one public read, for this Soul only');
    line = 'Off to the market'; await p.later();
    assert.equal(p.line(), 'Off to the market · 3 min ago');
    line = null; await p.later();
    assert.equal(p.line(), null);
  } finally { await p.close(); mock.timers.reset(); }
});

test('a directory that does not answer: the card is as it was, and is asked again', async () => {
  mock.timers.enable({ apis: ['setTimeout'] });
  let up = false;
  const p = await visitorsPage(() => up ? says('Mending the nets') : Response.json({ refused: 'store' }, { status: 500 }));
  try {
    assert.equal(p.line(), null); assert.match(p.text(), /Fern/);
    up = true; await p.later(); assert.match(p.line() ?? '', /^Mending the nets/);
    up = false; await p.later(); assert.match(p.line() ?? '', /^Mending the nets/, 'the last line stays, with its age');
  } finally { await p.close(); mock.timers.reset(); }
});

test('a look back neither shows nor asks for today\'s line', async () => {
  const p = await visitorsPage(() => says('Mending the nets'), () => null);
  try { assert.equal(p.line(), null); assert.equal(p.asked.length, 0); } finally { await p.close(); }
});

test('the directory\'s name of a Soul from the page\'s id', () => {
  assert.equal(grantOf(id), grant);
  for (const other of ['s_a1-0', 'h_1', '', `s_${'ab'.repeat(16)}-1/x`]) assert.equal(grantOf(other), null);
});
