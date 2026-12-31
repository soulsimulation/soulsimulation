// #8060: God Mode never waits without end to know whether the creator's agent is connected, through the real store
// (`watchInbox`), the creator's box and the panel: the exchange's word lapses, a failed box is made again and watched,
// and "Checking" ends after five seconds.
import test, { mock } from 'node:test';
import assert from 'node:assert/strict';
import { act } from 'react';
import { decode, encode } from 'cborg';

/** A small DOM for real React mounting and click handlers, as god-ui/launcher-home-intent.test.tsx uses. */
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
  showModal() {} close() {} getBoundingClientRect() { return { left: 0, right: 0, top: 0, bottom: 0 }; }
  buttons(): Node_[] { return [...(this.nodeName === 'BUTTON' ? [this] : []), ...this.childNodes.flatMap(c => c.buttons())]; }
}
const g = globalThis as Record<string, unknown>, page = new EventTarget();
const doc: Record<string, unknown> = { activeElement: null, visibilityState: 'visible', hidden: false, addEventListener() {}, removeEventListener() {} };
const create = (name: string) => new Node_(1, name.toUpperCase(), doc);
Object.assign(doc, { createElement: create, createElementNS: (_ns: string, name: string) => create(name), defaultView: g,
  createTextNode: (text: string) => Object.assign(new Node_(3, '#text', doc), { nodeValue: text }) });
const kept = new Map<string, string>();
const localStorage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) };
/** The gateway's view socket, as the box's socket drives it. */
class Ws {
  static made: Ws[] = [];
  binaryType = ''; readyState = 0; sent: Map<number, unknown>[] = [];
  onopen: (() => void) | null = null; onmessage: ((e: { data: unknown }) => void) | null = null; onclose: (() => void) | null = null; onerror: (() => void) | null = null;
  constructor() { Ws.made.push(this); }
  /** The commands put, in order: the gateway takes each and answers with its id, m_1 first. */
  puts: string[] = [];
  /** The gateway takes a command and its answer never comes. */
  mute = false;
  send(b: Uint8Array | string) {
    if (typeof b !== 'string') return void this.sent.push(decode(b, { useMaps: true }) as Map<number, unknown>);
    const id = `m_${this.puts.push(b.slice(b.indexOf('\n') + 1))}`;
    if (!this.mute) queueMicrotask(() => this.tells({ sent: { id } }));
  }
  tells(frame: object) { this.onmessage?.({ data: JSON.stringify(frame) }); }
  close() { this.readyState = 3; this.onclose?.(); }
  opens() { this.readyState = 1; this.onopen?.(); this.onmessage?.({ data: encode(new Map([[1, 2]])).buffer }); }
  signsIn() { this.onmessage?.({ data: encode(new Map([[4, 'view.started']])).buffer }); }
  says(connected: boolean, listening = connected) { this.tells({ agent: { grant: GRANT, connected, listening } }); }
}
Object.assign(g, { document: doc, window: g, localStorage, HTMLIFrameElement: class {}, IS_REACT_ACT_ENVIRONMENT: true, location: new URL('http://localhost:5960/w/eden/'),
  addEventListener: page.addEventListener.bind(page), removeEventListener: page.removeEventListener.bind(page), dispatchEvent: page.dispatchEvent.bind(page), WebSocket: Ws,
  __simConfig: { v2Stream: '/s/w/x-0/views/a/b/', v2Gateway: '/v2/ws', v2Directory: '/' } });
const GRANT = `creator-${'2b'.repeat(16)}-7`;
const { createRoot } = await import('react-dom/client');
const { publishSession } = await import('../account/auth-session.ts');
const { keepGodHint } = await import('./god-early.ts');
const { v2Creator } = await import('./god-api.ts');
const { godState, sendCommand, watchInbox } = await import('./god-store.ts');
const { CHECKING_MOST_MS } = await import('./god-agent-state.ts');
const { choose, chosen, sendView } = await import('./message-about.ts');
const { setBuildNodes } = await import('../v2-engine/creator-build.ts');
const { OwnerGod } = await import('./GodModal.tsx');
const { AGENT_NOW_MS } = await import('../v2-engine/creator-socket.ts');
const { BoxSocket } = await import('../v2-engine/owner-mailbox.ts');
/** Each box made: its socket starts while the view token is asked (`BoxSocket.early`), and whether it has made its
 *  WebSocket when a refusal stops it depends on how soon `cborg` loads (CI's Node 22: before; Node 26: after), so the
 *  tests count boxes here, never sockets made. */
const early = mock.method(BoxSocket, 'early');
const boxes = () => early.mock.callCount();

const settle = () => act(async () => { for (let i = 0; i < 12; i++) await new Promise((ok) => setImmediate(ok)); });
/** `ms` pass, a quarter second at a time, what they start settled each time. */
const pass = async (ms: number) => { for (let left = ms; left > 0; left -= 250) { await act(async () => mock.timers.tick(Math.min(250, left))); await settle(); } };
const said = () => { const i = godState().inbox; return i && [i.connected, i.unknown === true, i.early !== undefined]; };

/** A returning owner's page: `exchange` and `view` answer the gateway's exchange and the directory's view token. */
async function owner(account: string, exchange: () => Response, view: () => Response | Promise<Response>) {
  const asked = { exchange: 0, view: 0 }, saved = globalThis.fetch;
  Ws.made = []; early.mock.resetCalls();
  mock.timers.enable({ apis: ['setTimeout', 'setInterval', 'Date'], now: 1_800_000_000_000 });
  globalThis.fetch = async (input) => {
    const path = new URL(String(input)).pathname;
    if (path.endsWith('/creator-token')) { asked.exchange++; return exchange(); }
    if (path.endsWith('/view-token')) { asked.view++; return view(); }
    return Response.json({}, { status: 503 });
  };
  keepGodHint(account);
  publishSession({ mode: 'clerk', ready: true, authed: true, scope: account, label: 'Owner', getToken: async () => `token-${account}`, login() {}, logout() {} } as never);
  const creator = await v2Creator()!;
  return { asked, creator, done: () => { globalThis.fetch = saved; mock.timers.reset(); } };
}
const agentIs = (connected: boolean) => () => Response.json({ token: 't', grant: GRANT, expires_in: 300, agent: { grant: GRANT, connected, listening: connected } });
const viewed = () => Response.json({ token: 'view', expires: Math.floor(Date.now() / 1000) + 300, owned: [{ grant: GRANT, follow: null }] });

for (const [how, view] of [['is refused', () => Response.json({ refused: 'busy' }, { status: 503 })], ['never comes', () => new Promise<Response>(() => {})]] as const) {
  for (const connected of [true, false]) test(`#8060: the exchange said ${connected ? 'connected' : 'not connected'} and the view token ${how}: its word stands ${AGENT_NOW_MS / 1000} s, then the panel does not know`, async () => {
    const o = await owner(`acct_${how.length}${connected}`, agentIs(connected), view), stop = watchInbox();
    try {
      await settle();
      assert.deepEqual(said(), [connected, false, true], 'the exchange\'s word, at once');
      await pass(AGENT_NOW_MS - 1000);
      assert.deepEqual(said(), [connected, false, true], 'it still stands');
      await pass(2000);
      assert.deepEqual(said(), [false, true, false], 'lapsed: not known, neither connected nor not');
      await pass(600_000);
      assert.deepEqual(said(), [false, true, false], 'and it does not come back');
    } finally { stop(); o.done(); }
  });
}

test('#8060: once the word has lapsed and the box has failed, the panel reads every two seconds, not four times a second', async () => {
  const o = await owner('acct_calm', agentIs(false), () => Response.json({}, { status: 503 })), stop = watchInbox();
  try {
    await settle(); await pass(AGENT_NOW_MS + 13_000);
    assert.deepEqual(said(), [false, true, false]); assert.equal(godState().inboxError, true);
    const inbox = o.creator.inbox.bind(o.creator); let reads = 0;
    o.creator.inbox = (text?: string) => { reads++; return inbox(text); };
    await pass(20_000);
    assert.ok(reads >= 9 && reads <= 11, `${reads} reads in 20 s`);
  } finally { stop(); o.done(); }
});

test('#8060: a box made again after a failure is the one watched: its word reaches the panel as it comes, with no poll', async () => {
  let up = false;
  const o = await owner('acct_again', agentIs(false), () => (up ? viewed() : Response.json({}, { status: 503 }))), stop = watchInbox();
  try {
    await settle();
    assert.deepEqual(said(), [false, false, true]);
    assert.equal(o.asked.view, 1); assert.equal(boxes(), 1);
    assert.ok(Ws.made.every((w) => w.readyState === 3), 'the refused box\'s socket, if it began, is closed');
    up = true;
    await pass(13_000);   // the wait, and the closed panel's next poll
    assert.equal(o.asked.view, 2); assert.equal(boxes(), 2, 'the box was made again');
    const ws = Ws.made.at(-1)!;
    assert.equal(ws.readyState, 0, 'the new box\'s own socket');
    ws.opens(); await settle(); ws.signsIn(); await settle();
    assert.deepEqual(said(), [false, false, true], 'the gateway has not said yet');
    ws.says(true); await settle();
    assert.deepEqual(said(), [true, false, false], 'the box\'s own word, at once');
  } finally { stop(); o.done(); }
});

test('#8060: a gateway that answers 503 is not asked again at each read: a failed box waits before it is made again', async () => {
  const o = await owner('acct_503', () => Response.json({ refused: 'creator-authority-unavailable' }, { status: 503 }), viewed);
  try {
    const read = async () => { const r = o.creator.inbox().then(() => 'told', () => 'failed'); await settle(); return r; };
    for (let i = 0; i < 5; i++) assert.equal(await read(), 'failed');
    assert.equal(boxes(), 1, 'five reads, one box');
    const first = o.asked.exchange;
    assert.ok(first <= 2, `five reads, ${first} exchanges`);
    await pass(1000); await read();
    assert.equal(boxes(), 2, 'made again after a second');
    await pass(1000); await read();
    assert.equal(boxes(), 2, 'the next wait is two');
    await pass(1000); await read();
    assert.equal(boxes(), 3);
    assert.ok(o.asked.exchange <= 3 * first);
  } finally { o.done(); }
});

test('#8060: Checking lasts five seconds: then the line, or in words that the world has not answered when there is no line; the world\'s word still decides', async () => {
  const o = await owner('acct_panel', agentIs(true), () => new Promise<Response>(() => {}));
  const box = create('div'), root = createRoot(box as unknown as Element);
  const panel = (over: object) => act(async () => root.render(<OwnerGod key={JSON.stringify(over)} connectUrl="https://soul.example/w/eden/creator.md" grant={GRANT} tools={null} forsake={null} paired={!!godState().inbox?.connected} ownTools {...over} />));
  const CHECKING = /Checking whether your agent is connected\./, LINE = /Give your agent this line:/, LATE = /This world has not answered yet\. Trying again\./;
  let stop = () => {};
  try {
    for (const [over, then] of [[{}, LINE], [{ loading: true }, LATE], [{ connectUrl: null }, LATE]] as const) {
      await panel(over);
      await act(async () => mock.timers.tick(CHECKING_MOST_MS - 1));
      assert.match(box.textContent, CHECKING); assert.doesNotMatch(box.textContent, LINE); assert.doesNotMatch(box.textContent, LATE);
      await act(async () => mock.timers.tick(1));
      assert.match(box.textContent, then); assert.doesNotMatch(box.textContent, CHECKING);
      assert.doesNotMatch(box.textContent, /Not connected|Loading God Mode/);
      assert.equal(LINE.test(box.textContent), then === LINE);
    }
    await panel({}); await act(async () => mock.timers.tick(CHECKING_MOST_MS));
    assert.match(box.textContent, /Not known/);
    stop = watchInbox(); await settle(); await panel({});
    assert.doesNotMatch(box.textContent, LINE, 'connected after all: the command box');
  } finally { stop(); await act(async () => root.unmount()); o.done(); }
});

/** #9886: the panel of a creator whose agent is connected, over the real store and the creator's box. */
async function commanding(account: string, listening = true) {
  const o = await owner(account, agentIs(true), viewed), stop = watchInbox();
  await settle();
  const ws = () => Ws.made.at(-1)!;
  const signIn = async () => { ws().opens(); await settle(); ws().signsIn(); ws().says(true, listening); await settle(); };
  await signIn();
  const box = create('div'), shown = () => <OwnerGod connectUrl="https://soul.example/w/eden/creator.md" grant={GRANT} tools={null} forsake={null} paired ownTools />;
  let root = createRoot(box as unknown as Element);
  await act(async () => root.render(shown()));
  const button = (words: string) => box.buttons().filter((b) => b.textContent === words);
  return { box, ws, signIn, button,
    /** The panel closed, and opened again. */
    again: async () => { await act(async () => root.unmount()); root = createRoot(box as unknown as Element); await act(async () => root.render(shown())); await settle(); },
    send: async (text: string) => { await act(async () => { await sendCommand(text); }); await settle(); },
    press: async (b: Node_) => { await act(async () => { (Object.entries(b).find(([k]) => k.startsWith('__reactProps$'))![1] as { onClick(): void }).onClick(); }); await settle(); },
    done: async () => { stop(); await act(async () => root.unmount()); o.done(); } };
}
const times = (text: string, words: string) => text.split(words).length - 1;

test('#9886: every command sent from this page is in the log, newest first, each with what happened to it, and none offers a Withdraw that cannot work', async () => {
  const g = await commanding('acct_log');
  try {
    await g.send('Build a well'); await g.send('Plant a birch'); await g.send('Raise a wall');
    assert.deepEqual(godState().inbox?.log?.map((t) => t.text), ['Raise a wall', 'Plant a birch', 'Build a well']);
    await act(async () => { g.ws().tells({ mail: { id: 'm_1', state: 'read' } }); g.ws().tells({ close: { id: 'm_1', state: 'done', outcome: 'done', reply: 'The well stands by the square.' } }); g.ws().tells({ mail: { id: 'm_2', state: 'read' } }); });
    await pass(12_000);
    const text = g.box.textContent;
    for (const words of ['Build a well', 'Plant a birch', 'Raise a wall', 'The well stands by the square.', 'Done', 'In progress', 'Pending', '2 commands in the queue']) assert.ok(text.includes(words), words);
    assert.equal(g.button('Withdraw').length, 0);
  } finally { await g.done(); }
});

test('#9886: a command nobody read lapses after 15 minutes: the panel says so, counts it no more and offers to send it again', async () => {
  const g = await commanding('acct_lapse', false);
  try {
    await g.send('Build a well');
    await pass(60_000);
    assert.match(g.box.textContent, /Pending/); assert.match(g.box.textContent, /1 command waiting for your agent/);
    assert.match(g.box.textContent, /The command waits for it until \d\d:\d\d\./);
    assert.equal(g.button('Send again').length, 0);
    await pass(15 * 60_000);
    assert.match(g.box.textContent, /Lapsed/); assert.match(g.box.textContent, /Your agent did not read this by \d\d:\d\d, so it was dropped\./);
    assert.doesNotMatch(g.box.textContent, /Pending|1 command|is queued|command waits for it until/);
    await g.press(g.button('Send again')[0]);
    assert.deepEqual(g.ws().puts, ['Build a well', 'Build a well']);
    await pass(12_000);
    assert.match(g.box.textContent, /Pending/); assert.equal(g.button('Send again').length, 0, 'sent again once');
    assert.equal(times(g.box.textContent, 'Build a well'), 2);
  } finally { await g.done(); }
});

test('#9886: a command the agent read and did not answer in 15 minutes, and one open while the connection broke: neither is offered again as if unread', async () => {
  const g = await commanding('acct_read');
  try {
    await g.send('Build a well');
    await act(async () => g.ws().tells({ mail: { id: 'm_1', state: 'read' } }));
    await pass(16 * 60_000);
    assert.match(g.box.textContent, /Not answered/); assert.match(g.box.textContent, /It may still be at work/);
    assert.equal(g.button('Send again').length, 0);
    await g.send('Plant a birch');
    await act(async () => g.ws().close());
    await pass(1500); await g.signIn(); await pass(12_000);
    assert.match(g.box.textContent, /Not known/); assert.match(g.box.textContent, /can't tell whether your agent read it/);
    assert.doesNotMatch(g.box.textContent, /in the queue/);
    await pass(16 * 60_000);
    assert.doesNotMatch(g.box.textContent, /Lapsed|did not read/); assert.equal(g.button('Send again').length, 0);
  } finally { await g.done(); }
});

for (const [how, broke] of [['the connection broke', true], ['no answer came', false]] as const) test(`#9886: "Send again" when ${how}: the row says that it may have arrived, never that it was not sent`, async () => {
  const g = await commanding(`acct_again_${broke}`, false);
  try {
    await g.send('Build a well'); await pass(15 * 60_000 + 12_000);
    const ws = g.ws(); ws.mute = true;
    await g.press(g.button('Send again')[0]);
    if (broke) await act(async () => ws.close());
    await pass(6000);
    assert.deepEqual(ws.puts, ['Build a well', 'Build a well'], 'it went out once more');
    assert.match(g.box.textContent, /it may have arrived\. Check before you send it again\./);
    assert.doesNotMatch(g.box.textContent, /Not sent|Try again/);
  } finally { await g.done(); }
});

test('#9886: the exchange\'s first word on an agent that is connected and does not listen says so', async () => {
  const o = await owner('acct_first', () => Response.json({ token: 't', grant: GRANT, expires_in: 300, agent: { grant: GRANT, connected: true, listening: false } }), () => new Promise<Response>(() => {})), stop = watchInbox();
  try {
    await settle();
    assert.equal(godState().inbox?.connected, true); assert.notEqual(godState().inbox?.presence, 'listening');
  } finally { stop(); o.done(); }
});

test('#9886: "Agent listening" only when the agent\'s client says that somebody reads its messages', async () => {
  const g = await commanding('acct_hears', false);
  try {
    assert.match(g.box.textContent, /Agent connected, not listening/); assert.doesNotMatch(g.box.textContent, /Agent listening/);
    await act(async () => g.ws().says(true, true)); await pass(12_000);
    assert.match(g.box.textContent, /Agent listening/);
    await act(async () => g.ws().says(true, false)); await pass(12_000);
    assert.match(g.box.textContent, /Agent connected, not listening/);
  } finally { await g.done(); }
});

test('the view, once left out, stays out when the panel is opened again, until it is put back', async () => {
  const w = globalThis.window as unknown as { __soulsEntity?: unknown }, was = w.__soulsEntity; w.__soulsEntity = { camera: {} };
  const g = await commanding('acct_view'), by = (a: string) => g.box.buttons().find((b) => b.getAttribute(a) === 'view')!;
  try {
    assert.match(g.box.textContent, /about: your view/);
    await g.press(by('data-about-drop')); assert.doesNotMatch(g.box.textContent, /about:/);
    await g.again(); assert.doesNotMatch(g.box.textContent, /about:/, 'opened again');
    await g.press(by('data-about-add')); assert.match(g.box.textContent, /about: your view/);
  } finally { sendView(true); w.__soulsEntity = was; await g.done(); }
});

test('what is selected in Build goes with the command: shown first, each part can be left out, once only, and the log keeps the owner\'s words', async () => {
  const S = '1a'.repeat(16), g = await commanding('acct_about');
  setBuildNodes(() => new Map([[`${S}.3`, { id: `${S}.3`, kind: 'eden:park_bench@x', parent: `${S}.2`, texts: { 4: 'green bench' } }], [`${S}.4`, { id: `${S}.4`, kind: 'eden:lamp@x', parent: `${S}.2` }]]) as never);
  const props = (n: Node_) => Object.entries(n).find(([k]) => k.startsWith('__reactProps$'))![1] as Record<string, (e: unknown) => void>;
  const all = (n: Node_, name: string): Node_[] => [...(n.nodeName === name ? [n] : []), ...n.childNodes.flatMap((c) => all(c, name))];
  const write = (words: string) => act(async () => props(all(g.box, 'TEXTAREA')[0]).onChange({ target: { value: words } }));
  const submit = async (words: string) => { await write(words); await act(async () => props(all(g.box, 'FORM')[0]).onSubmit({ preventDefault() {} })); await settle(); };
  const line = `about: {"selected":[{"id":"${S}-3"}]}`, spot = 'about: {"point":[1,0,2]}';
  try {
    assert.doesNotMatch(g.box.textContent, /about:/, 'nothing chosen and no world drawn: no line');
    await act(async () => choose({ selected: `${S}.3` })); await settle();
    assert.match(g.box.textContent, /about: green bench/);
    await submit('make THAT one red'); await submit('and now the one beside it');
    assert.deepEqual(g.ws().puts, [`make THAT one red\n${line}`, 'and now the one beside it'], 'a choice belongs to its own message');
    await act(async () => choose({ selected: `${S}.3`, point: [1, 0, 2] })); await settle();
    await g.press(g.box.buttons().find((b) => b.getAttribute('data-about-drop') === 'selected')!);
    assert.doesNotMatch(g.box.textContent, /about: green bench ×/);
    await submit('put a lamp here');
    assert.equal(g.ws().puts[2], `put a lamp here\n${spot}`, 'what was left out is not sent');
    await pass(12_000);
    assert.deepEqual(godState().inbox?.log?.map((t) => [t.text, t.about]), [['put a lamp here', 'the spot you clicked'], ['and now the one beside it', undefined], ['make THAT one red', 'green bench']]);
    assert.doesNotMatch(g.box.textContent, /"id"|\{/);
    // a text with no room beside it: said before it is sent
    await act(async () => choose({ selected: `${S}.3` })); await settle();
    const long = 'ж'.repeat(990); await write(long);
    assert.match(g.box.textContent, /Your text is too long to send green bench with it/); assert.doesNotMatch(g.box.textContent, /about: green bench ×/);
    await submit(long);
    assert.equal(g.ws().puts[3], long);
    // another thing chosen while a command is on its way stays chosen
    await act(async () => choose({ selected: `${S}.3` })); await settle();
    await write('and THAT one');
    await act(async () => { props(all(g.box, 'FORM')[0]).onSubmit({ preventDefault() {} }); choose({ selected: `${S}.4` }); }); await settle();
    assert.deepEqual([g.ws().puts[4], chosen()], [`and THAT one\n${line}`, { selected: `${S}.4` }]);
  } finally { setBuildNodes(null); choose(null); await g.done(); }
});
