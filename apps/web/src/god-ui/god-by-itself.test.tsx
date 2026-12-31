// #7772, #11909: God Mode opens by itself once for a new world's owner whose agent is not connected. It is a modal, so
// a request that is a line on the page would lie dead under it. Here the real panel and the real waiting list are on one
// page, in each order in which the world's status and the list's first answer can come. What the page knows is kept for
// the visit, so each row is a visit of its own: a process of its own.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { registerHooks } from 'node:module';
import { act } from 'react';
type Seen = { opened: number; open: boolean; line: boolean; used: boolean };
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
  addEventListener() {} removeEventListener() {} focus() {} select() {} open = false; showModal() { this.open = true; } close() { this.open = false; } matches() { return false; } getBoundingClientRect() { return { left: 0, top: 0, right: 0, bottom: 0 }; } getRootNode() { return this.ownerDocument; } querySelector() { return null; } querySelectorAll() { return []; }
  all(name: string): Node_[] { return [...(this.nodeName === name ? [this] : []), ...this.childNodes.flatMap(c => c.all(name))]; }
}
const g = globalThis as Record<string, unknown>, page = new EventTarget();
const doc: Record<string, unknown> = { activeElement: null, addEventListener() {}, removeEventListener() {}, querySelector: () => null, createRange: () => ({ selectNodeContents() {} }) };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g, createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
Object.assign(g, { document: doc, window: g, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, getSelection: () => null, location: new URL('https://sim.example/w/eden/'),
  addEventListener: page.addEventListener.bind(page), removeEventListener: page.removeEventListener.bind(page), dispatchEvent: page.dispatchEvent.bind(page) });
const kept = () => { const m = new Map<string, string>(); return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => { m.set(k, String(v)); }, removeItem: (k: string) => { m.delete(k); } }; };
Object.assign(doc, { hidden: false, visibilityState: 'visible', body: create('body'), documentElement: create('html') });
Object.defineProperty(g, 'sessionStorage', { value: kept(), configurable: true }); Object.defineProperty(g, 'localStorage', { value: kept(), configurable: true });
Object.assign(g, { HTMLDialogElement: class {}, MutationObserver: class { observe() {} disconnect() {} } });
const row = process.env.GOD_ROW;
if (row) {
  // the order is held by gates, not by times: an answer comes when its gate opens
  let owner = row !== 'listFirst', list = row !== 'statusFirst' && row !== 'noList', asks = row === 'listFirst' || row === 'statusFirst', told = 0, listed = 0;
  const gate = async (open: () => boolean) => { while (!open()) await new Promise((r) => setTimeout(r, 10)); };
  g.fetch = async (url: string) => {
    const u = String(url); await new Promise((r) => setTimeout(r, 10));
    if (u.includes('/v1/god/status')) { await gate(() => owner); told++; return Response.json({ worldId: 'eden', name: 'Eden', hasOwner: true, you: 'owner', pending: [], entities: 0, seq: 0, base: '', agents: 0 }); }
    if (u.includes('/v1/pair/waiting')) { await gate(() => list); listed++; return Response.json({ waiting: asks ? [{ code: 'BCDF-GHJK', device: 'laptop', label: 'Claude Code', soul: null, age: 0, former: null, name: null, yours: false }] : [] }); }
    return Response.json({}, { status: 404 });
  };
  const { createRoot } = await import('react-dom/client');
  const { publishSession } = await import('../account/auth-session.ts');
  publishSession({ mode: 'dev', ready: true, authed: true, label: 'p', getToken: async () => 'dev:pat', login() {}, logout() {} } as never);
  const { V2PairApprovals } = await import('./V2PairDialog.tsx'), { GodPanel } = await import('../hud/GodPanel.tsx'), { godState, openGod } = await import('./god-store.ts');
  const box = create('div'), root = createRoot(box as unknown as HTMLElement), mark = 'sim.godIntro:eden', store = g.localStorage as Storage;
  let opened = 0, was = false, missed = 0;
  const line = () => box.textContent.includes('BCDF-GHJK');
  const step = () => act(async () => { await new Promise((r) => setTimeout(r, 10)); const now = godState().open; if (now && !was) opened++; was = now; });
  const until = async (what: string, is: () => boolean) => { for (const t = Date.now(); !is(); await step()) if (Date.now() - t > 40_000) throw new Error(`never: ${what}`); };
  const pass = async (ms: number) => { const t = Date.now(); await until(`${ms} ms`, () => Date.now() - t >= ms); };
  const say = async () => { await step(); console.log(`SEEN ${JSON.stringify({ opened, open: godState().open, line: line(), used: store.getItem(mark) === '1' })}`); };
  if (row === 'ownHand') store.setItem(mark, '1');   // here before
  if (row === 'noLines') registerHooks({ resolve(at, ctx, next) { if (/\/PairLines\.tsx$/.test(at) && ctx.parentURL?.includes('/V2PairDialog.tsx')) { missed++; throw Error('not there'); } return next(at, ctx); } });
  await act(async () => root.render(<><GodPanel flagMode={false} onFlagMode={() => {}} /><V2PairApprovals place={{ directory: 'https://d.example' }} /></>));
  if (row === 'statusFirst' || row === 'listFirst') {
    if (row === 'statusFirst') { await until('the owner', () => told > 0); await pass(500); await say(); list = true; } else { await until('the line', line); await say(); owner = true; }
    await until('both', () => told > 0 && line()); await pass(500); await say();
    asks = false; await until('answered', () => !line()); await pass(500); await say();
  } else if (row === 'noLines') {
    await until('God Mode', () => godState().open); asks = true; await until('the part asked for', () => missed > 0); await pass(500); await say();
  } else if (row.startsWith('touched:') || row === 'heldKey') {
    await until('God Mode', () => godState().open);
    await act(async () => { page.dispatchEvent(row === 'heldKey' ? Object.assign(new Event('keydown'), { repeat: true }) : new Event(row.slice(8))); }); await say();
    asks = true; await until('the line', line); await pass(500); await say();
  } else if (row === 'nobody') { await until('God Mode', () => godState().open); await say(); }
  else if (row === 'noList') {
    await until('the owner', () => told > 0); await pass(500); await say();
    await until('God Mode', () => godState().open); await say();
    asks = list = true; await until('the line', line); await pass(500); await say();
  } else {
    await until('both', () => told > 0 && listed > 0); await pass(500); await act(async () => openGod('agent')); await say();
    asks = true; await until('the line', line); await pass(500); await say();
  }
  process.exit(0);
}
const visit = async (name: string): Promise<Seen[]> => {
  const child = spawn(process.execPath, [...process.execArgv.filter((a) => !a.startsWith('--test')), import.meta.filename], { env: { ...process.env, GOD_ROW: name, NODE_TEST_CONTEXT: '' }, timeout: 120_000 });
  let out = '', err = ''; child.stdout.on('data', (d) => { out += d; }); child.stderr.on('data', (d) => { err += d; });
  const code = await new Promise((r) => child.on('close', r));
  assert.equal(code, 0, `${out.slice(-600)}\n${err.slice(-1500)}`);
  return [...out.matchAll(/^SEEN (.*)$/gm)].map((m) => JSON.parse(m[1]));
};
const s = (opened: number, open: boolean, line: boolean, used: boolean): Seen => ({ opened, open, line, used });
const AWAY = s(0, false, false, false), LINE = s(0, false, true, false);
test('the owner is known first, then a request: God Mode stays away, also once it is answered, and keeps its one time', async () => {
  assert.deepEqual(await visit('statusFirst'), [AWAY, LINE, AWAY]);
});
test('a request is known first, then the owner: the same', async () => { assert.deepEqual(await visit('listFirst'), [LINE, LINE, AWAY]); });
test('nobody asks: God Mode opens by itself, as it did', async () => { assert.deepEqual(await visit('nobody'), [s(1, true, false, true)]); });
test('the list does not answer: it opens after 6 s, and makes way for the line that comes then, with its one time kept', async () => {
  assert.deepEqual(await visit('noList'), [AWAY, s(1, true, false, true), s(1, false, true, false)]);
});
test('opened by the person: it stays when a line comes', async () => {
  assert.deepEqual(await visit('ownHand'), [s(1, true, false, true), s(1, true, true, true)]);
});
for (const by of ['pointerdown', 'click', 'keydown', 'wheel', 'copy'])
  test(`opened by itself, then touched (${by}): it is the person's and stays when a line comes`, async () => {
    assert.deepEqual(await visit(`touched:${by}`), [s(1, true, false, true), s(1, true, true, true)]);
  });
test('a key held since before it opened is no touch: it makes way', async () => { assert.deepEqual(await visit('heldKey'), [s(1, true, false, true), s(1, false, true, false)]); });
test('the line\'s own part does not come: God Mode stays, there is nothing to make way for', async () => { assert.deepEqual(await visit('noLines'), [s(1, true, false, true)]); });
