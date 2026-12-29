// #7772, #11909: God Mode opens by itself once for a new world's owner whose agent is not connected. It is a modal, so
// a request that is a line on the page would lie dead under it. Here the real panel and the real waiting list are on one
// page, in each order in which the world's status and the list's first answer can come. What the page knows is kept for
// the visit, so each row is a visit of its own: a process of its own.
import test from 'node:test';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { act } from 'react';
type Visit = { /** ms to the owner's status, to the list's answers */ status: number; list: number; /** when a request starts and stops waiting */ from?: number; to?: number; /** the list fails until then */ failsTo?: number; /** the person was here before: the one time is used; and opens God Mode at */ opens?: number; look: number[] };
type Seen = { open: boolean; line: boolean; used: boolean };
const VISITS: Record<string, Visit> = {
  statusFirst: { status: 60, list: 900, from: 0, to: 3500, look: [700, 2000, 7000] },
  listFirst: { status: 900, list: 60, from: 0, to: 3500, look: [700, 2000, 7000] },
  nobody: { status: 60, list: 60, look: [1000] },
  noList: { status: 60, list: 60, failsTo: 9000, from: 9000, look: [3000, 7500, 12500] },
  ownHand: { status: 60, list: 60, from: 2500, opens: 1200, look: [1800, 6000] },
};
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
  const v = VISITS[row], t0 = Date.now(), at = () => Date.now() - t0;
  g.fetch = async (url: string) => {
    const u = String(url), slow = u.includes('/v1/god/status') ? v.status : u.includes('/v1/pair/waiting') ? v.list : 30;
    await new Promise((r) => setTimeout(r, slow));
    if (u.includes('/v1/god/status')) return Response.json({ worldId: 'eden', name: 'Eden', hasOwner: true, you: 'owner', pending: [], entities: 0, seq: 0, base: '', agents: 0 });
    if (u.includes('/v1/pair/waiting')) return at() < (v.failsTo ?? 0) ? new Response('{}', { status: 503 })
      : Response.json({ waiting: at() >= (v.from ?? Infinity) && at() < (v.to ?? Infinity) ? [{ code: 'BCDF-GHJK', device: 'laptop', label: 'Claude Code', soul: null, age: 0, former: null, name: null, yours: false }] : [] });
    return Response.json({}, { status: 404 });
  };
  const { createRoot } = await import('react-dom/client');
  const { publishSession } = await import('../auth-session.ts');
  publishSession({ mode: 'dev', ready: true, authed: true, label: 'p', getToken: async () => 'dev:pat', login() {}, logout() {} } as never);
  const { V2PairApprovals } = await import('./V2PairDialog.tsx'), { GodPanel } = await import('../GodPanel.tsx'), { godState, openGod } = await import('./god-store.ts');
  const box = create('div'), root = createRoot(box as unknown as HTMLElement), seen: Seen[] = [];
  if (v.opens) (g.localStorage as Storage).setItem('sim.godIntro:eden', '1');
  const start = at();
  await act(async () => root.render(<><GodPanel flagMode={false} onFlagMode={() => {}} /><V2PairApprovals place={{ directory: 'https://d.example' }} /></>));
  let opened = false;
  for (const ms of v.look) {
    while (at() - start < ms) { if (v.opens && !opened && at() - start >= v.opens) { opened = true; await act(async () => openGod('agent')); } await act(async () => { await new Promise((r) => setTimeout(r, 20)); }); }
    seen.push({ open: godState().open, line: box.textContent.includes('BCDF-GHJK'), used: (g.localStorage as Storage).getItem('sim.godIntro:eden') === '1' });
  }
  console.log(`SEEN ${JSON.stringify(seen)}`);
  process.exit(0);
}
const visit = async (name: string): Promise<Seen[]> => {
  const child = spawn(process.execPath, [...process.execArgv.filter((a) => !a.startsWith('--test')), import.meta.filename], { env: { ...process.env, GOD_ROW: name, NODE_TEST_CONTEXT: '' }, timeout: 60_000 });
  let out = '', err = ''; child.stdout.on('data', (d) => { out += d; }); child.stderr.on('data', (d) => { err += d; });
  await new Promise((r) => child.on('close', r));
  const line = /SEEN (.*)/.exec(out); assert.ok(line, `${out.slice(-600)}\n${err.slice(-1500)}`);
  return JSON.parse(line[1]);
};
const visits = Object.fromEntries(row ? [] : Object.keys(VISITS).map((k) => { const p = visit(k); p.catch(() => {}); return [k, p]; }));   // all at once
const s = (open: boolean, line: boolean, used: boolean): Seen => ({ open, line, used });
test('the owner is known first, then a request: God Mode stays away, also once it is answered, and keeps its one time', async () => {
  assert.deepEqual(await visits.statusFirst, [s(false, false, false), s(false, true, false), s(false, false, false)]);
});
test('a request is known first, then the owner: the same', async () => {
  assert.deepEqual(await visits.listFirst, [s(false, true, false), s(false, true, false), s(false, false, false)]);
});
test('nobody asks: God Mode opens by itself, as it did', async () => { assert.deepEqual(await visits.nobody, [s(true, false, true)]); });
test('the list does not answer: it opens after 6 s, and makes way for the line that comes then, with its one time kept', async () => {
  assert.deepEqual(await visits.noList, [s(false, false, false), s(true, false, true), s(false, true, false)]);
});
test('opened by the person: it stays when a line comes', async () => {
  assert.deepEqual((await visits.ownHand).map((x) => [x.open, x.line]), [[true, false], [true, true]]);
});
