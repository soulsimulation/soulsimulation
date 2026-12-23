// #10039: a press in God Mode on a connection that swallows everything ends after 15 s, and the next one goes over a new
// connection. The page's own creator (`V2Creator`) on a stand-in WebSocket and a clock the test moves.
import { strict as assert } from 'node:assert';
import { mock, test } from 'node:test';
import { decode, encode } from 'cborg';

/** A connection as the browser holds it: what is sent into a dead one is lost without a word, and its `close` ends only
 *  when the browser gives it up (`gone`). */
class Ws {
  static made: Ws[] = [];
  binaryType = ''; closing = false; sent: (Map<number, unknown> | string)[] = [];
  onopen: (() => void) | null = null; onmessage: ((e: { data: unknown }) => void) | null = null; onclose: (() => void) | null = null; onerror: (() => void) | null = null;
  constructor() { Ws.made.push(this); }
  send(b: Uint8Array | string) { this.sent.push(typeof b === 'string' ? b : decode(b, { useMaps: true }) as Map<number, unknown>); }
  close() { this.closing = true; }
  gone() { this.onclose?.(); }
  tells(m: Map<number, unknown>) { this.onmessage?.({ data: encode(m).slice().buffer }); }
  signsIn() { this.onopen?.(); this.tells(new Map([[1, 2]])); this.tells(new Map([[4, 'stream.started']])); }
  /** The edits sent on it, by sequence. */
  get edits() { return this.sent.filter((m): m is Map<number, unknown> => typeof m !== 'string' && m.has(5)).map((m) => m.get(5) as number); }
  /** The world's receipt for the newest edit. */
  receipt() { this.tells(new Map<number, unknown>([[1, [new Uint8Array(16), [new Uint8Array(16), 0], 0, 3]], [2, new Map<number, unknown>([[2, this.edits.at(-1)!], [3, 1], [5, []]])]])); }
}
const SCOPE = '2b'.repeat(16), GRANT = `creator-${SCOPE}-7`, NODE = `${SCOPE}.40`;
Object.assign(globalThis, { window: globalThis, WebSocket: Ws, location: new URL('http://localhost:5960/w/eden/'), __simConfig: { v2Stream: '/s/w/x-0/views/a/b/', v2Gateway: '/v2/ws', v2Directory: '/' } });
const { publishSession } = await import('../auth-session.ts');
const { v2World } = await import('./owner-mailbox.ts');
const { ANSWER_WITHIN_MS, CLOSED, PRAYER_WITHIN_MS, UNREACHED, V2Creator, prayerRefusal, refusalText } = await import('./creator-socket.ts');

const settle = async () => { for (let i = 0; i < 12; i++) await new Promise((ok) => setImmediate(ok)); };
const pass = async (ms: number) => { mock.timers.tick(ms); await settle(); };
/** What became of a press: undefined while it waits, else its words. */
const press = (p: Promise<unknown>) => { const said: { now?: string } = {}; p.then((r) => { said.now = typeof r === 'string' ? r : 'done'; }, (e: Error) => { said.now = e.message; }); return said; };

/** The creator's page, on a clock that stands still until the test moves it. */
async function page(exchange: () => Promise<Response> = async () => Response.json({ token: 't', grant: GRANT })) {
  const saved = globalThis.fetch;
  Ws.made = [];
  mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_800_000_000_000 });
  globalThis.fetch = exchange as typeof fetch;
  publishSession({ mode: 'clerk', ready: true, authed: true, scope: 'acct', label: 'Owner', getToken: async () => 'token', login() {}, logout() {} } as never);
  return { creator: new V2Creator(v2World()!), done: () => { globalThis.fetch = saved; mock.timers.reset(); } };
}
const remove = { ops: [{ op: 'remove' as const, node: NODE }] };

test('a press nobody answers ends after 15 s as one whose connection closed; the next opens a new connection, and nothing is sent again', async () => {
  const { creator, done } = await page();
  try {
    const first = press(creator.edit(remove, 'Removed.')); await settle();
    Ws.made[0]!.signsIn(); await settle();
    await pass(ANSWER_WITHIN_MS - 1);
    assert.equal(first.now, undefined, 'still waiting');
    await pass(1);
    assert.equal(first.now, refusalText(CLOSED));
    assert.equal(Ws.made[0]!.closing, true, 'dropped, though the browser has not noticed yet');
    const next = press(creator.undo('undo')); await settle();
    assert.equal(Ws.made.length, 2, 'a new connection');
    Ws.made[1]!.signsIn(); await settle();
    assert.equal(Ws.made[1]!.edits.length, 1, 'the new press alone');
    Ws.made[0]!.gone(); // the browser gives the dead one up at last
    Ws.made[1]!.receipt(); await settle();
    assert.equal(next.now, 'Undid the newest edit.');
    const third = press(creator.edit(remove, 'Removed.')); await settle();
    Ws.made[1]!.receipt(); await settle();
    assert.equal(third.now, 'Removed.');
    assert.deepEqual([Ws.made.length, Ws.made[0]!.edits.length, Ws.made[1]!.edits.length], [2, 1, 2], 'the new one stands, each press sent once');
    await pass(10 * ANSWER_WITHIN_MS);
    assert.equal(Ws.made[1]!.closing, false, 'an answered press ends no connection later');
  } finally { done(); }
});

for (const [what, held] of [['the connection never opens', false], ['the sign-in for it comes back too late', true]] as const) {
  test(`${what}: the press says after 15 s that nothing was sent, and the next tries anew`, async () => {
    const asked: ((r: Response) => void)[] = [], token = () => Response.json({ token: 't', grant: GRANT });
    const { creator, done } = await page(() => new Promise((ok) => { asked.push(ok); if (!held) ok(token()); }));
    try {
      const first = press(creator.edit(remove, 'Removed.')); await settle();
      await pass(ANSWER_WITHIN_MS - 1); assert.equal(first.now, undefined);
      await pass(1); assert.equal(first.now, UNREACHED);
      assert.ok(Ws.made.every((w) => w.closing && w.sent.length === 0));
      asked[0]!(token()); await settle();
      assert.equal(Ws.made.length, held ? 0 : 1, 'one that comes back now opens nothing');
      const next = press(creator.edit(remove, 'Removed.')); await settle();
      asked[1]!(token()); await settle();
      Ws.made.at(-1)!.signsIn(); await settle(); Ws.made.at(-1)!.receipt(); await settle();
      assert.equal(next.now, 'Removed.');
    } finally { done(); }
  });
}

test('a prayer\'s request nobody answers drops the dead connection too, but never one a press still waits on', async () => {
  const { creator, done } = await page();
  try {
    const list = press(creator.prayers()); await settle();
    Ws.made[0]!.signsIn(); await settle(); await pass(1000);
    const edit = press(creator.edit(remove, 'Removed.')); await settle();
    await pass(PRAYER_WITHIN_MS - 1000);
    assert.equal(list.now, prayerRefusal('prayer.unanswered'));
    assert.equal(Ws.made[0]!.closing, false);
    Ws.made[0]!.receipt(); await settle();
    assert.equal(edit.now, 'Removed.');
    press(creator.prayers()); await settle(); await pass(PRAYER_WITHIN_MS);
    assert.equal(Ws.made[0]!.closing, true);
    press(creator.prayers()); await settle();
    assert.equal(Ws.made.length, 2, 'trying again uses a new connection');
  } finally { done(); }
});

test('the question for the kept edits, unanswered, leaves the connection as it is: an older world may not know it', async () => {
  const { creator, done } = await page();
  try {
    const kept = press(creator.kept(0)); await settle();
    Ws.made[0]!.signsIn(); await settle();
    await pass(3 * ANSWER_WITHIN_MS);
    assert.equal(kept.now, 'done');
    assert.equal(Ws.made[0]!.closing, false);
  } finally { done(); }
});
