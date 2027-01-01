// #4178: the old owner box on the v2 gateway mailbox. The box (reading frames as the v2 page's OwnerBox does) is fed
// the gateway's text frames (as gatewayd's mailbox.rs sends them) and the old card's inbox fields are read from what this adapter makes of them
// (AgentMessageBox.tsx's receiptState: sent → "Sent", delivered → "Picked up", acknowledged with a result → "Done",
// with outcome failed → "Could not do it").
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
// the page modules it loads read `location` when loaded
Object.assign(globalThis, { location: { origin: 'http://localhost:5960', pathname: '/w/eden/', search: '', hash: '', href: 'http://localhost:5960/w/eden/' } });
const { MailBox: OwnerBox, V2OwnerMailbox, BoxSocket, inboxOf, mailboxPlace, viewToken, NothingOwned, AGENT_GONE_MS } = await import('./owner-mailbox.ts');
const { hearEdits } = await import('./early-edit.ts');
const { encode, decode } = await import('cborg');

const GRANT = `soul-${'2b'.repeat(16)}-2`;

/** A socket that answers each put as the gateway does, and lets the test send the agent's frames. */
function fakeSocket(answer: (frame: string) => object | null) {
  const s = { onText: null as ((t: string) => void) | null, sent: [] as string[], started: false,
    sendText(t: string) { s.sent.push(t); const a = answer(t); if (a) queueMicrotask(() => s.onText?.(JSON.stringify(a))); return true; },
    start() { s.started = true; }, stop() {} };
  return s;
}

test('a message written in the box is put for the Soul\'s grant and its answer shows in the receipt', async () => {
  const sock = fakeSocket(() => ({ sent: { id: 'm1' } }));
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT));
  assert.equal((await mb.read()).latest, null);
  assert.ok(sock.started);
  const sent = await mb.send('walk to the library');
  assert.deepEqual(sock.sent, [`put ${GRANT}\nwalk to the library`]);
  assert.equal(sent.latest?.state, 'sent');
  assert.equal(typeof sent.latest?.sentAt, 'number');

  sock.onText!(JSON.stringify({ mail: { id: 'm1', state: 'picked' } }));
  let inbox = await mb.read();
  assert.equal(inbox.latest?.state, 'sent', 'first-day 27 Nov: given to its client is not read by the agent');
  assert.equal(inbox.doing, undefined, 'not Thinking…');
  sock.onText!(JSON.stringify({ mail: { id: 'm1', state: 'read' } }));
  inbox = await mb.read();
  assert.equal(inbox.latest?.state, 'delivered');
  assert.deepEqual(inbox.doing, { phase: 'thinking' });

  sock.onText!(JSON.stringify({ doing: { seq: 1, verb: 'walk', phase: 'running', outcome: null } }));
  inbox = await mb.read();
  assert.deepEqual(inbox.doing, { phase: 'running', text: 'walk' });

  sock.onText!(JSON.stringify({ note: { id: 'm1', reply: 'on my way' } }));
  assert.equal((await mb.read()).latest?.progress, 'on my way');

  sock.onText!(JSON.stringify({ close: { id: 'm1', state: 'done', outcome: 'arrived', reply: 'I am at the library.' } }));
  inbox = await mb.read();
  assert.equal(inbox.latest?.state, 'acknowledged');
  assert.equal(inbox.latest?.reply, 'I am at the library.');
  assert.equal(inbox.latest?.outcome, 'done');
  assert.equal(inbox.latest?.result, 'arrived');
  assert.equal(inbox.queued, 0);
});

test('a refused put throws and is not shown as sent', async () => {
  const sock = fakeSocket(() => ({ sent: { refused: 'not-yours' } }));
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT));
  await assert.rejects(mb.send('hello'), /not-yours/);
  assert.equal((await mb.read()).latest, null);
});

test('a put the mailbox never answers fails visibly, and a late answer does not show it as sent', async () => {
  const sock = fakeSocket(() => null);
  const box = new OwnerBox();
  const mb = new V2OwnerMailbox(async (self) => self.attach(box, sock, GRANT));
  await assert.rejects(mb.send('hello', 20), /it may have arrived\. Check before you send it again\./);
  assert.equal((await mb.read()).latest, null);
  sock.onText!(JSON.stringify({ sent: { id: 'late' } }));
  assert.equal((await mb.read()).latest, null);
  assert.equal(box.messages[0].state, 'refused');
});

test('the gateway\'s word that an edit of this page\'s creator was carried out goes to the stream\'s reader, and is no message', () => {
  const box = new OwnerBox(), heard: number[] = [];
  let changes = 0; box.onChange = () => { changes++; };
  hearEdits((to) => heard.push(to));
  assert.equal(box.text(JSON.stringify({ edited: { to: 101 } })), true); assert.equal(box.text(JSON.stringify({ edited: { to: 'x' } })), true);
  hearEdits(null);
  box.text(JSON.stringify({ edited: { to: 102 } }));
  assert.deepEqual([heard, changes], [[101], 0]);
});

/** A box with `words` put for the Soul, taken by the mailbox as `id` and read by the agent. */
const readBy = (box: InstanceType<typeof OwnerBox>, words: string, id: string) => {
  box.put(GRANT, words);
  box.text(JSON.stringify({ sent: { id } })); box.text(JSON.stringify({ mail: { id, state: 'read' } }));
  return box.messages.at(-1)!;
};
const closed = (box: InstanceType<typeof OwnerBox>, id: string, state: string, reply?: unknown) => box.text(JSON.stringify({ close: { id, state, outcome: null, reply } }));

test('C15: a close keeps its reply, done or failed; without one, or with a blank or non-string one, it has none; a long one is cut to 1000 characters', () => {
  const box = new OwnerBox();
  const [a, b, c, d, e, f] = ['a', 'b', 'c', 'd', 'e', 'f'].map((id) => readBy(box, `message ${id}`, id));
  assert.equal(a.state, 'thinking');
  closed(box, 'a', 'done', '  Fine, at the harbour.  '); closed(box, 'b', 'failed', 'I cannot fly.'); closed(box, 'c', 'done');
  closed(box, 'd', 'done', '   '); closed(box, 'e', 'done', 42); closed(box, 'f', 'done', '😀'.repeat(1005));
  assert.deepEqual([a, b, c, d, e].map((m) => [m.state, m.reply ?? null]), [['done', 'Fine, at the harbour.'], ['failed', 'I cannot fly.'], ['done', null], ['done', null], ['done', null]]);
  assert.equal([...f.reply!].length, 1000);
});

test('#3781: an interim note is kept under its open message, which stays open until its close', () => {
  const box = new OwnerBox(), note = (id: string, reply: string) => box.text(JSON.stringify({ note: { id, reply } }));
  const m = readBy(box, 'tidy the shed', 'm1'), other = readBy(box, 'and wave', 'm2');
  assert.ok(note('m1', '  on my way to the shed  '));
  assert.deepEqual([m.state, m.notes, other.notes ?? null], ['thinking', ['on my way to the shed'], null]);
  box.text(JSON.stringify({ doing: { seq: 4, verb: 'tidy', phase: 'accepted' } }));
  note('m1', 'halfway'); note('m1', '   '); note('m9', 'nobody');
  assert.deepEqual(m.notes, ['on my way to the shed', 'halfway']);
  closed(box, 'm1', 'done');
  note('m1', 'after the close');
  assert.deepEqual([m.state, m.notes], ['done', ['on my way to the shed', 'halfway']]);
  for (let k = 0; k < 7; k++) note('m2', `n${k}`);
  assert.deepEqual(other.notes, ['n2', 'n3', 'n4', 'n5', 'n6'], 'the last five');
});

test('a failed close reads as "Could not do it"', () => {
  const box = new OwnerBox();
  box.put(GRANT, 'sit');
  box.text(JSON.stringify({ sent: { id: 'm2' } }));
  box.text(JSON.stringify({ close: { id: 'm2', state: 'failed', outcome: 'no-seat' } }));
  const inbox = inboxOf(box.messages, new Map(), true);
  assert.equal(inbox.latest?.state, 'acknowledged');
  assert.equal(inbox.latest?.outcome, 'failed');
});

test('the card is told whether the Soul\'s agent is connected (the gateway\'s {"agent"} frame), and nothing before', async () => {
  const sock = fakeSocket(() => null);
  const box = new OwnerBox();
  let t = 1000;
  const mb = new V2OwnerMailbox(async (self) => self.attach(box, sock, GRANT), () => t);
  const before = await mb.read();
  assert.equal(before.link, undefined, 'not told yet: no claim, the card says Checking…');
  assert.equal(before.connected, false);
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true, listening: true } }));
  assert.deepEqual((await mb.read()).link, { state: 'connected', reason: 'listening', since: null, holder: null });
  assert.equal((await mb.read()).connected, true);
  sock.onText!(JSON.stringify({ agent: { grant: `soul-${'9'.repeat(32)}-0`, connected: false } }));
  assert.equal((await mb.read()).connected, true, 'another grant\'s word is not this Soul\'s');
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false } }));
  t += AGENT_GONE_MS;
  assert.equal(((await mb.read()).link as { state?: string } | undefined)?.state, 'disconnected');
});

test('29 Nov: a client that drops and signs in again within AGENT_GONE_MS stays Connected; one that stays gone is Disconnected then', async () => {
  const sock = fakeSocket(() => null);
  let t = 1000;
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT), () => t);
  const state = async () => { const l = (await mb.read()).link as { state?: string; reason?: string } | undefined; return l ? `${l.state}/${l.reason}` : 'none'; };
  // never said connected: gone is said at once (a Soul whose agent is not there when the page opens)
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false } }));
  assert.equal(await state(), 'disconnected/stopped-listening');
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true, listening: true } }));
  assert.equal(await state(), 'connected/listening');
  // a world restarting, as on soul.game on 28 Nov: signed in, its sync refused, dropped, again 3 to 5 s later, 13 times
  const seen = new Set<string>();
  for (let k = 0; k < 13; k++) {
    sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false, listening: false } }));
    seen.add(await state());
    t += 4500;
    seen.add(await state());
    sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true, listening: false } }));
    t += 300;
  }
  assert.deepEqual([...seen], ['connected/listening', 'connected/asleep'], 'never Disconnected; its reader as its newest sign-in last said');
  assert.equal(await state(), 'connected/asleep', 'back: what its new sign-in says');
  // gone for good: Disconnected once AGENT_GONE_MS has passed, not before
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false } }));
  t += AGENT_GONE_MS - 1;
  assert.equal(await state(), 'connected/asleep');
  t += 1;
  assert.equal(await state(), 'disconnected/stopped-listening');
  t += 60_000;
  assert.equal(await state(), 'disconnected/stopped-listening', 'and stays so');
});

test('first day (28 Nov): the card hears the agent connect when the gateway says so, not at its next poll', async () => {
  const sock = fakeSocket(() => null);
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT));
  // the card's first read comes as the box starts, before its socket has signed in: nothing said yet (Checking…)
  assert.equal((await mb.read()).link, undefined);
  const told: string[] = [];
  const stop = mb.watch(() => void mb.read().then((i) => told.push((i.link as { state?: string } | undefined)?.state ?? 'none')));
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true, listening: true } }));
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(told, ['connected'], 'the gateway\'s word reaches the card at once');
  stop();
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false } }));
  await new Promise((r) => setTimeout(r, 0));
  assert.deepEqual(told, ['connected'], 'nothing once it stopped watching');
});

test('#1330: the box socket down for OUTAGE_MS → unavailable, nothing of the agent; reconnect → normal; a send in between keeps its words', async () => {
  const { OUTAGE_MS, UNAVAILABLE_SEND } = await import('./owner-mailbox.ts');
  let t = 1_000_000, up = true;
  const sock = Object.assign(fakeSocket((f) => (f.startsWith('put ') ? { sent: { id: 'm9' } } : null)), { onOpen: null as ((o: boolean) => void) | null });
  const sendText = sock.sendText;
  sock.sendText = (x: string) => (up ? sendText(x) : false);
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT), () => t);
  await mb.read();
  sock.onOpen!(true);
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true } }));
  assert.equal((await mb.read()).unavailable, undefined, 'open: normal');
  assert.equal(((await mb.read()).link as { state?: string }).state, 'connected');
  // the gateway goes: the socket closes (1013, or just dropped) and keeps failing to reconnect
  up = false; sock.onOpen!(false);
  t += 1000; sock.onOpen!(false);
  assert.equal((await mb.read()).unavailable, undefined, 'one reconnect\'s gap says nothing');
  t += OUTAGE_MS;
  const down = await mb.read();
  assert.equal(down.unavailable, true, 'down for OUTAGE_MS: unavailable');
  assert.equal(down.link, undefined, 'no word on the agent from before the outage');
  assert.equal(down.connected, false);
  await assert.rejects(mb.send('meet me by the well'), (e: Error) => e.message === UNAVAILABLE_SEND, 'a send says the world is unavailable');
  assert.ok(!sock.sent.some((f) => f.includes('meet me')), 'nothing went out');
  // the world comes back: the socket signs in again
  up = true; sock.onOpen!(true);
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true } }));
  const back = await mb.read();
  assert.equal(back.unavailable, undefined, 'reconnect: normal');
  assert.equal((back.link as { state?: string }).state, 'connected');
  const sent = await mb.send('meet me by the well');
  assert.equal(sent.latest?.text, 'meet me by the well');
  assert.equal(sent.latest?.state, 'sent');
});

/** #9885: a box on a socket the test drops and brings back, as a phone does that puts the page away. */
async function dropping(answer: (frame: string) => object | null = (f) => (f.startsWith('put ') ? { sent: { id: 'm1' } } : null)) {
  const sock = Object.assign(fakeSocket(answer), { onOpen: null as ((o: boolean) => void) | null });
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT));
  await mb.ready;
  const say = (f: object) => sock.onText!(JSON.stringify(f));
  const back = () => { sock.onOpen!(true); say({ agent: { grant: GRANT, connected: true, listening: true } }); };
  back();
  return { mb, say, back, drop: () => sock.onOpen!(false) };
}

test('#9885: a message open while the connection broke is marked: what the agent did with it meanwhile was told to nobody', async () => {
  const { mb, say, back, drop } = await dropping();
  await mb.send('walk to the library');
  assert.equal((await mb.read()).latest?.missed, undefined, 'no break: nothing missed');
  drop(); back();
  let inbox = await mb.read();
  assert.equal(inbox.latest?.missed, true);
  assert.equal(inbox.latest?.state, 'sent');
  assert.equal(inbox.queued, 0, 'not counted as waiting: that is not known');
  // the agent says it reads it now: the break hid nothing of it
  say({ mail: { id: 'm1', state: 'read' } });
  inbox = await mb.read();
  assert.equal(inbox.latest?.missed, undefined);
  assert.deepEqual(inbox.doing, { phase: 'thinking' });
  assert.equal(inbox.queued, 1);
});

test('#9885: a break after the agent read it: its act and its thinking are from before, and a note or the answer clears it', async () => {
  const { mb, say, back, drop } = await dropping();
  await mb.send('walk to the library');
  say({ mail: { id: 'm1', state: 'read' } });
  say({ doing: { seq: 1, verb: 'walk', phase: 'accepted' } });
  assert.deepEqual((await mb.read()).doing, { phase: 'running', text: 'walk' });
  drop(); back();
  let inbox = await mb.read();
  assert.equal(inbox.latest?.missed, true); assert.equal(inbox.latest?.state, 'delivered');
  assert.equal(inbox.doing, undefined, 'neither walking nor thinking is claimed');
  say({ note: { id: 'm1', reply: 'on my way' } });   // the gateway passes a note only while the message is open
  inbox = await mb.read();
  assert.equal(inbox.latest?.missed, undefined); assert.equal(inbox.latest?.progress, 'on my way');
  drop(); back();
  say({ close: { id: 'm1', state: 'done', outcome: 'arrived', reply: 'I am here.' } });
  inbox = await mb.read();
  assert.equal(inbox.latest?.missed, undefined); assert.equal(inbox.latest?.reply, 'I am here.');
  drop(); back();
  assert.equal((await mb.read()).latest?.missed, undefined, 'an answered message lost nothing');
});

test('#9885: a note after a break shows that the agent read a message this page still had as unread', async () => {
  const { mb, say, back, drop } = await dropping();
  await mb.send('walk to the library');
  drop(); back();
  say({ note: { id: 'm1', reply: 'on my way' } });
  const inbox = await mb.read();
  assert.equal(inbox.latest?.state, 'delivered'); assert.equal(inbox.latest?.progress, 'on my way'); assert.equal(inbox.latest?.missed, undefined);
});

test('#9885: a break while a message is being sent: it may have arrived, so the send never says only to try again', async () => {
  const { mb, drop } = await dropping(() => null);
  const sent = mb.send('walk to the library');
  await mb.ready; drop();
  await assert.rejects(sent, (e: Error) => /may have arrived/.test(e.message) && !/Try again/.test(e.message));
});

// a newer node has a sessionStorage of its own, which would hand one test's messages to the next
test.beforeEach(() => void tab());

/** #9885: what a gateway that keeps the messages' last state tells a page that signs in (gatewayd kept_mail.rs). */
const READ = { mail: { id: 'm1', state: 'read', ago: 240 } }, NOTE = { note: { id: 'm1', reply: 'on my way' } };
const CLOSE = { close: { id: 'm1', state: 'done', outcome: 'arrived', reply: 'I am at the library.' } }, KEPT = { kept: ['m1'] };

test('#9885: what the agent did while the page was away shows when it is back: the read with its time, the note, the answer', async () => {
  const { mb, say, back, drop } = await dropping();
  await mb.send('walk to the library');
  drop(); back(); say(KEPT);
  let inbox = await mb.read();
  assert.equal(inbox.latest?.missed, undefined, 'the gateway knows all of it: not read, and the card may say so');
  assert.equal(inbox.latest?.state, 'sent'); assert.equal(inbox.queued, 1);
  drop(); back(); say(READ); say(NOTE); say(KEPT);
  inbox = await mb.read();
  assert.equal(inbox.latest?.state, 'delivered'); assert.equal(inbox.latest?.progress, 'on my way'); assert.equal(inbox.latest?.missed, undefined);
  const readAgo = Date.now() - inbox.latest!.readAt!;
  assert.ok(readAgo >= 240_000 && readAgo < 245_000, `read when it was read, not when the page came back (${readAgo} ms ago)`);
  drop(); back(); say(READ); say(CLOSE); say(KEPT);
  inbox = await mb.read();
  assert.equal(inbox.latest?.state, 'acknowledged'); assert.equal(inbox.latest?.reply, 'I am at the library.'); assert.equal(inbox.latest?.missed, undefined);
});

/** A tab's session storage: a page made anew over it is that tab reloaded. */
function tab() {
  const kept = new Map<string, string>();
  Object.assign(globalThis, { sessionStorage: { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => void kept.set(k, v), removeItem: (k: string) => void kept.delete(k) } });
  return kept;
}

test('#9885: after a reload the message is still on the card, with the read, the note and the answer it missed', async () => {
  tab();
  try {
    const first = await dropping();
    await first.mb.send('walk to the library');
    const again = await dropping();
    let inbox = await again.mb.read();
    assert.equal(inbox.latest?.text, 'walk to the library'); assert.equal(typeof inbox.latest?.sentAt, 'number');
    assert.equal(inbox.latest?.missed, true, 'an older gateway, or one that started since, says nothing: the card can\'t tell');
    again.say(READ); again.say(NOTE); again.say(KEPT);
    inbox = await again.mb.read();
    assert.equal(inbox.latest?.state, 'delivered'); assert.equal(inbox.latest?.progress, 'on my way'); assert.equal(inbox.latest?.missed, undefined);
    const third = await dropping();
    third.say(READ); third.say(CLOSE); third.say(KEPT);
    assert.equal((await third.mb.read()).latest?.reply, 'I am at the library.');
    // an answered message whose answer nobody tells any more is not shown as one the page can't tell about
    const fourth = await dropping();
    assert.equal((await fourth.mb.read()).latest, null);
    fourth.say(CLOSE);
    assert.equal((await fourth.mb.read()).latest?.reply, 'I am at the library.');
  } finally { tab(); }
});

test('#9885: a reload does not forget that the agent had read it, and a read told again leaves an answered one alone', async () => {
  tab();
  const first = await dropping();
  await first.mb.send('walk to the library'); first.say({ mail: { id: 'm1', state: 'read' } });
  const readAt = (await first.mb.read()).latest?.readAt;
  const again = await dropping();
  let inbox = await again.mb.read();
  assert.equal(inbox.latest?.state, 'delivered'); assert.equal(inbox.latest?.readAt, readAt); assert.equal(inbox.latest?.missed, true, 'whether it answered since is not known');
  again.say(CLOSE);
  const third = await dropping();
  third.say(READ);
  assert.equal((await third.mb.read()).latest, null, 'answered, and the answer not told yet');
  third.say(CLOSE);
  inbox = await third.mb.read();
  assert.equal(inbox.latest?.state, 'acknowledged'); assert.equal(inbox.latest?.reply, 'I am at the library.');
});

test('#9885: what a tab keeps of the messages goes with its time, and is no other Soul\'s', async () => {
  const kept = tab();
  try {
    const first = await dropping();
    await first.mb.send('walk to the library');
    const [key] = [...kept.keys()];
    assert.ok(key.includes(GRANT)); assert.equal(kept.size, 1);
    const other = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), fakeSocket(() => null), `soul-${'9'.repeat(32)}-0`));
    assert.equal((await other.read()).latest, null);
    const value = JSON.parse(kept.get(key)!);
    kept.set(key, JSON.stringify({ ...value, who: 'somebody else' }));
    assert.equal((await (await dropping()).mb.read()).latest, null, 'another account in this tab');
    assert.equal(kept.size, 0, 'and its words leave the tab');
    value.sent[0].at -= 8 * 86_400_000;
    kept.set(key, JSON.stringify(value));
    assert.equal((await (await dropping()).mb.read()).latest, null, 'too long ago');
    kept.set(key, '{"broken');
    assert.equal((await (await dropping()).mb.read()).latest, null);
  } finally { tab(); }
});

test('#1330: a first connection that fails counts as down (a page opened during an outage)', async () => {
  let t = 5_000;
  const sock = Object.assign(fakeSocket(() => null), { onOpen: null as ((o: boolean) => void) | null });
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT), () => t);
  await mb.read();
  assert.equal((await mb.read()).unavailable, undefined, 'still making its first connection');
  sock.onOpen!(false);
  t += (await import('./owner-mailbox.ts')).OUTAGE_MS;
  assert.equal((await mb.read()).unavailable, true);
});

test('a mailbox that cannot be reached makes the read throw (the card shows nothing, no claim)', async () => {
  const mb = new V2OwnerMailbox(async () => { throw new Error('no view'); });
  await assert.rejects(mb.read(), /no view/);
});

test('the mailbox place: only on a v2 world; same-origin config paths, loopback overrides and test sign-in', () => {
  const cfg = { v2Gateway: '/w/eden/v2/ws', v2Directory: '/' };
  assert.equal(mailboxPlace('http://localhost:5173/?as=gene', cfg, null), null, 'an old-engine world');
  assert.deepEqual(mailboxPlace('http://localhost:5173/?as=gene', cfg, '/s/eden/'),
    { directory: 'http://localhost:5173', gateway: 'ws://localhost:5173/w/eden/v2/ws', session: { testName: 'gene' } });
  assert.deepEqual(mailboxPlace('http://127.0.0.1:5173/?as=a&gateway=ws://127.0.0.1:9001/v2/ws&directory=http://127.0.0.1:9002', {}, '/s/eden/'),
    { directory: 'http://127.0.0.1:9002', gateway: 'ws://127.0.0.1:9001/v2/ws', session: { testName: 'a' } });
  assert.deepEqual(mailboxPlace('https://example.test/?as=a&gateway=ws://127.0.0.1:9001/v2/ws&directory=/', cfg, '/s/eden/'),
    { directory: 'https://example.test', gateway: 'wss://example.test/w/eden/v2/ws', session: { page: true } }, 'off loopback: the config\'s paths and the page\'s own sign-in, never ?as= or the overrides');
  assert.deepEqual(mailboxPlace('http://localhost:5173/', cfg, '/s/eden/')?.session, { page: true }, 'no ?as=: the page\'s sign-in');
  assert.equal(mailboxPlace('http://localhost:5173/?as=a', { v2Gateway: 'https://elsewhere.test/ws', v2Directory: '/' }, '/s/eden/'), null, 'config names same-origin paths only');
});

test('B3-2: the page\'s sign-in is exchanged for the view token: a provider session as the bearer, a local dev name as the test sign-in', async () => {
  const place = { directory: 'http://127.0.0.1:9002', gateway: 'ws://127.0.0.1:9001/v2/ws', session: { page: true as const } };
  const asked: { url: string; init: RequestInit }[] = [];
  const post = (async (url: string, init: RequestInit) => { asked.push({ url, init }); return new Response(JSON.stringify({ token: 'v', expires: 9, owned: [{ grant: GRANT }] })); }) as typeof fetch;
  assert.deepEqual(await viewToken(place, post, async () => 'provider.jwt'), { token: 'v', expires: 9, owned: [{ grant: GRANT }] });
  assert.equal(asked[0].url, 'http://127.0.0.1:9002/v1/account/view-token');
  assert.deepEqual(asked[0].init.headers, { authorization: 'Bearer provider.jwt' }); assert.equal(asked[0].init.body, undefined);
  await viewToken(place, post, async () => 'dev:Ada');
  assert.equal(asked[1].init.body, JSON.stringify({ name: 'Ada' }), 'a local dev session: the directory\'s test sign-in by that name');
  await assert.rejects(viewToken(place, post, async () => null), /not signed in/);
  assert.equal(asked.length, 2, 'signed out: nothing asked');
});

test('#9081: the exchange names the page\'s world, so the token holds that world\'s grants alone; each world its own exchange', async () => {
  const place = { directory: 'http://127.0.0.1:9002', gateway: 'ws://127.0.0.1:9001/v2/ws', session: { page: true as const } };
  const asked: { url: string; init: RequestInit }[] = [];
  const post = (async (url: string, init: RequestInit) => { asked.push({ url, init }); return new Response(JSON.stringify({ token: `v${asked.length}`, expires: Math.floor(Date.now() / 1000) + 120, owned: [{ grant: GRANT }] })); }) as typeof fetch;
  const jwt = async () => 'provider.jwt.9081';
  assert.equal((await viewToken(place, post, jwt, 'eden')).token, 'v1');
  assert.deepEqual(asked[0].init.headers, { authorization: 'Bearer provider.jwt.9081', 'content-type': 'application/json' });
  assert.equal(asked[0].init.body, JSON.stringify({ world: 'eden' }), 'a provider session: the world alone');
  assert.equal((await viewToken(place, post, jwt, 'eden')).token, 'v1', 'the same world: shared');
  assert.equal((await viewToken(place, post, jwt, 'garden')).token, 'v2', 'another world: its own token, never eden\'s');
  assert.equal(asked[1].init.body, JSON.stringify({ world: 'garden' }));
  await viewToken(place, post, async () => 'dev:Ada9081', 'eden');
  assert.equal(asked[2].init.body, JSON.stringify({ name: 'Ada9081', world: 'eden' }), 'a test sign-in: its name and the world');
});

test('#7516: readers asking within moments share one exchange per sign-in; a failure or a token near its end is asked again', async () => {
  const place = { directory: 'http://127.0.0.1:9002', gateway: 'ws://127.0.0.1:9001/v2/ws', session: { page: true as const } };
  let asked = 0, expires = Math.floor(Date.now() / 1000) + 120, fail = false;
  const post = (async () => { asked++; await new Promise((ok) => setTimeout(ok, 5)); return fail ? new Response('{"refused":"busy"}', { status: 503 }) : new Response(JSON.stringify({ token: `v${asked}`, expires, owned: [{ grant: GRANT }] })); }) as unknown as typeof fetch;
  const ada = async () => 'provider.jwt.ada';
  const five = await Promise.all([1, 2, 3, 4, 5].map(() => viewToken(place, post, ada)));
  assert.equal(asked, 1, 'five readers at once: one request');
  assert.ok(five.every((g) => g.token === 'v1'));
  assert.equal((await viewToken(place, post, ada)).token, 'v1', 'just answered: reused');
  assert.equal((await viewToken(place, post, async () => 'provider.jwt.bo')).token, 'v2', 'another sign-in: its own exchange');
  assert.equal(asked, 2);
  const other = { ...place, directory: 'http://127.0.0.1:9003' };
  await viewToken(other, post, ada);
  assert.equal(asked, 3, 'another directory: its own exchange');
  // a token with under a minute left is not handed on: the next reader gets a fresh one
  expires = Math.floor(Date.now() / 1000) + 30;
  const dev = async () => 'dev:Cy';
  await viewToken(place, post, dev);
  assert.equal((await viewToken(place, post, dev)).token, 'v5');
  assert.equal(asked, 5);
  fail = true;
  const both = await Promise.allSettled([viewToken(place, post, async () => 'provider.jwt.di'), viewToken(place, post, async () => 'provider.jwt.di')]);
  assert.ok(both.every((r) => r.status === 'rejected') && asked === 6, 'a failure in flight is shared');
  fail = false;
  assert.equal((await viewToken(place, post, async () => 'provider.jwt.di')).token, 'v7', 'and never kept');
});

test('signed in, owning nothing: the directory\'s empty answer (and an older directory\'s 404 nothing-owned) is NothingOwned, not a failure', async () => {
  const place = { directory: 'http://127.0.0.1:9002', gateway: 'ws://127.0.0.1:9001/v2/ws', session: { page: true as const } };
  const empty = (async () => new Response(JSON.stringify({ owned: [] }))) as unknown as typeof fetch;
  await assert.rejects(viewToken(place, empty, async () => 'provider.jwt'), (e) => e instanceof NothingOwned);
  const older = (async () => new Response(JSON.stringify({ refused: 'nothing-owned' }), { status: 404 })) as unknown as typeof fetch;
  await assert.rejects(viewToken(place, older, async () => 'dev:Ada'), (e) => e instanceof NothingOwned);
  const other = (async () => new Response(JSON.stringify({ refused: 'no-view-key' }), { status: 404 })) as unknown as typeof fetch;
  await assert.rejects(viewToken(place, other, async () => 'dev:Ada'), (e) => !(e instanceof NothingOwned) && /no-view-key/.test(String(e)));
});

test('first-day 27 Nov: a client connected with nobody reading is asleep, never listening; Thinking… only once the agent read it', async () => {
  const sock = fakeSocket((f) => (f.startsWith('put ') ? { sent: { id: 'm7' } } : null));
  let t = 1000;
  const mb = new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT), () => t);
  await mb.read();
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true, listening: false } }));
  assert.deepEqual((await mb.read()).link, { state: 'connected', reason: 'asleep', since: null, holder: null });
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true } }));
  assert.equal(((await mb.read()).link as { reason?: string }).reason, 'asleep', 'no word on a reader: not claimed');
  await mb.send('walk Juniper over to the pond');
  sock.onText!(JSON.stringify({ mail: { id: 'm7', state: 'picked' } }));
  const given = await mb.read();
  assert.equal(given.latest?.state, 'sent'); assert.equal(given.doing, undefined);
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true, listening: true } }));
  assert.equal(((await mb.read()).link as { reason?: string }).reason, 'listening');
  sock.onText!(JSON.stringify({ mail: { id: 'm7', state: 'read' } }));
  assert.deepEqual((await mb.read()).doing, { phase: 'thinking' });
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false, listening: true } }));
  t += AGENT_GONE_MS;
  assert.equal(((await mb.read()).link as { state?: string }).state, 'disconnected');
  sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: true } }));
  assert.equal(((await mb.read()).link as { reason?: string }).reason, 'asleep', 'a new sign-in has no reader until it says so');
});

test('first-day 27 Nov: read before the put\'s answer still makes it Thinking…', () => {
  const box = new OwnerBox();
  box.put(GRANT, 'wave');
  box.text(JSON.stringify({ mail: { id: 'm8', state: 'read' } }));
  box.text(JSON.stringify({ sent: { id: 'm8' } }));
  assert.equal(box.messages[0].state, 'thinking');
});

test('first-day 27 Nov: a read message carries when it was read, also when read before the put\'s answer', () => {
  const box = new OwnerBox();
  box.put(GRANT, 'wave');
  const before = Date.now();
  box.text(JSON.stringify({ mail: { id: 'm9', state: 'read' } }));
  box.text(JSON.stringify({ sent: { id: 'm9' } }));
  assert.ok((box.messages[0].readAt ?? 0) >= before);
  box.put(GRANT, 'sit');
  box.text(JSON.stringify({ sent: { id: 'm10' } }));
  assert.equal(box.messages[1].readAt, undefined);
  box.text(JSON.stringify({ mail: { id: 'm10', state: 'read' } }));
  assert.ok((box.messages[1].readAt ?? 0) >= before);
  const inbox = inboxOf(box.messages, new Map(), true, true);
  assert.equal(inbox.latest?.readAt, box.messages[1].readAt);
});

/** A stand-in for the browser's WebSocket: the test opens it and answers for the gateway. */
class FakeWs {
  static made: FakeWs[] = [];
  binaryType = ''; readyState = 0; sent: unknown[] = [];
  onopen: (() => void) | null = null; onmessage: ((e: { data: unknown }) => void) | null = null; onclose: (() => void) | null = null; onerror: (() => void) | null = null;
  url: string;
  constructor(url: string) { this.url = url; FakeWs.made.push(this); }
  send(b: Uint8Array | string) { this.sent.push(typeof b === 'string' ? b : decode(b, { useMaps: true })); }
  close() { this.readyState = 3; this.onclose?.(); }
  opened() { this.readyState = 1; this.onopen?.(); }
  said(m: Map<number, unknown>) { this.onmessage?.({ data: encode(m).buffer }); }
}
const settle = () => new Promise((ok) => setTimeout(ok, 0));

test('#8060: an early box socket connects and says hello before its view token comes, and signs in the moment it does', async () => {
  const was = globalThis.WebSocket;
  Object.assign(globalThis, { WebSocket: FakeWs }); FakeWs.made = [];
  try {
    let give!: (g: { token: string; expires: number }) => void;
    const asked = new Promise<{ token: string; expires: number }>((ok) => { give = ok; });
    const s = BoxSocket.early('ws://gw/v2/ws', asked, () => asked);
    await settle();
    assert.equal(FakeWs.made.length, 1, 'connecting while the directory answers');
    const ws = FakeWs.made[0];
    ws.opened();
    assert.equal((ws.sent[0] as Map<number, unknown>).get(1), 2, 'the hello, at once');
    ws.said(new Map([[1, 2]]));
    await settle();
    assert.equal(ws.sent.length, 1, 'no sign-in without the token');
    s.start(); await settle();
    assert.equal(FakeWs.made.length, 1, 'start (attach) opens no second socket');
    give({ token: 'view-1', expires: Date.now() / 1000 + 120 });
    await settle();
    assert.equal((ws.sent[1] as Map<number, unknown>).get(1), 'view-1', 'signed in with the token as it came');
    const opened: boolean[] = []; s.onOpen = (o) => opened.push(o);
    ws.said(new Map([[4, 'view.started']]));
    assert.deepEqual(opened, [true]);
    s.stop();
  } finally { Object.assign(globalThis, { WebSocket: was }); }
});

test('#8060: the gateway\'s word that comes before the box is attached reaches it when it is', async () => {
  const was = globalThis.WebSocket;
  Object.assign(globalThis, { WebSocket: FakeWs }); FakeWs.made = [];
  try {
    let give!: (g: { token: string; expires: number }) => void;
    const asked = new Promise<{ token: string; expires: number }>((ok) => { give = ok; });
    const s = BoxSocket.early('ws://gw/v2/ws', asked, () => asked);
    await settle();
    const ws = FakeWs.made[0];
    ws.opened(); ws.said(new Map([[1, 2]]));
    give({ token: 'view-1', expires: Date.now() / 1000 + 120 });
    await settle();
    ws.said(new Map([[4, 'view.started']]));
    // the gateway says it once, on sign-in: here before the page's creator exchange has let the box attach
    const word = JSON.stringify({ agent: { grant: GRANT, connected: false, listening: false } });
    ws.onmessage?.({ data: word });
    const box = new V2OwnerMailbox(async (self) => { self.attach(new OwnerBox(), s, GRANT); });
    const inbox = await box.read();
    assert.equal((inbox.link as { state?: string } | undefined)?.state, 'disconnected', 'the box knows the agent is not connected: the panel stops checking');
    s.stop();
  } finally { Object.assign(globalThis, { WebSocket: was }); }
});

test('#8060: an owner of many Souls: the creator\'s agent\'s word, said after more than 64 others\', is kept, the latest for each grant', async () => {
  const was = globalThis.WebSocket;
  Object.assign(globalThis, { WebSocket: FakeWs }); FakeWs.made = [];
  try {
    const g = { token: 'view-1', expires: Date.now() / 1000 + 120 };
    const s = BoxSocket.early('ws://gw/v2/ws', Promise.resolve(g), async () => g);
    await settle();
    const ws = FakeWs.made[0];
    const say = (grant: string, connected: boolean) => ws.onmessage?.({ data: JSON.stringify({ agent: { grant, connected, listening: false } }) });
    for (let i = 0; i < 200; i++) ws.onmessage?.({ data: JSON.stringify({ mail: { id: `m_${i}`, state: 'read' } }) });
    for (let i = 0; i < 200; i++) say(`soul-${'ab'.repeat(16)}-${i}`, true);
    say(GRANT, true); say(GRANT, false);
    const got: string[] = [];
    s.onText = (t) => got.push(t);
    const agents = got.map((t) => (JSON.parse(t) as { agent?: { grant: string; connected: boolean } }).agent).filter((a) => a !== undefined);
    assert.equal(agents.length, 201, 'one word for each grant');
    assert.deepEqual(agents.filter((a) => a.grant === GRANT).map((a) => a.connected), [false], 'the latest');
    assert.equal(got.length - agents.length, 64, 'other frames are still bounded');
    s.stop();
  } finally { Object.assign(globalThis, { WebSocket: was }); }
});

test('#8060: an early box socket whose view token is refused closes, and does not come back', async () => {
  const was = globalThis.WebSocket;
  Object.assign(globalThis, { WebSocket: FakeWs }); FakeWs.made = [];
  try {
    const s = BoxSocket.early('ws://gw/v2/ws', Promise.reject(new NothingOwned()), () => Promise.reject(new NothingOwned()));
    await settle();
    assert.equal(FakeWs.made.length <= 1, true);
    assert.equal(FakeWs.made.every((w) => w.readyState === 3), true, 'closed');
    s.start(); await settle();
    assert.equal(FakeWs.made.length <= 1, true, 'stopped: start opens nothing');
  } finally { Object.assign(globalThis, { WebSocket: was }); }
});

test('V13b A1: the view token reaches no address, log or storage: it goes to the gateway in the sign-in frame alone', async () => {
  const token = `view.${'t'.repeat(64)}`, seen: unknown[] = [], inits: RequestInit[] = [];
  const post = (async (url: string, init: RequestInit) => { seen.push(url); inits.push(init); return new Response(JSON.stringify({ token, expires: Date.now() / 1000 + 120, owned: [{ grant: GRANT }] })); }) as typeof fetch;
  const was = { WebSocket: globalThis.WebSocket, console: { ...console }, local: Object.getOwnPropertyDescriptor(globalThis, 'localStorage'), tab: Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage') };
  const store = { getItem: () => null, removeItem: () => {}, setItem: (...a: unknown[]) => void seen.push(a) };
  for (const k of ['log', 'info', 'warn', 'error', 'debug'] as const) console[k] = (...a: unknown[]) => void seen.push(a);
  for (const k of ['localStorage', 'sessionStorage']) Object.defineProperty(globalThis, k, { value: store, configurable: true, writable: true });
  Object.assign(globalThis, { WebSocket: FakeWs }); FakeWs.made = [];
  try {
    const g = await viewToken({ directory: 'http://127.0.0.1:7100', gateway: 'ws://gw/v2/ws', session: { testName: 'Ada' } }, post, async () => null, null);
    assert.deepEqual([inits[0].cache, inits[0].credentials, inits[0].referrerPolicy], ['no-store', 'omit', 'no-referrer']);
    const s = new BoxSocket('ws://gw/v2/ws', g, async () => g);
    const box = new V2OwnerMailbox(async (self) => { self.attach(new OwnerBox(), s, GRANT); });
    await box.ready; await settle();
    const ws = FakeWs.made[0];
    ws.opened(); ws.said(new Map([[1, 2]])); await settle(); ws.said(new Map([[4, 'view.started']]));
    void box.send('wave'); await settle();
    ws.onmessage?.({ data: JSON.stringify({ sent: { id: 'm1' } }) }); await settle();
    s.stop();
    assert.deepEqual(ws.sent.slice(1), [new Map([[1, token]]), `put ${GRANT}\nwave`]);
    assert.ok(!JSON.stringify([seen, ws.url]).includes(token));
  } finally {
    Object.assign(globalThis, { WebSocket: was.WebSocket }); Object.assign(console, was.console);
    for (const [k, d] of [['localStorage', was.local], ['sessionStorage', was.tab]] as const) if (d) Object.defineProperty(globalThis, k, d); else delete (globalThis as Record<string, unknown>)[k];
  }
});

test('V13b A3: a token near expiry is renewed on the open socket, with no new socket; a lapsed one is renewed before reconnecting', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout', 'Date'], now: 1_900_000_000_000 });
  const was = globalThis.WebSocket;
  Object.assign(globalThis, { WebSocket: FakeWs }); FakeWs.made = [];
  // the module `cborg` is imported when the socket connects: some turns of the real loop, whose timers are stopped here
  const turns = async () => { for (let i = 0; i < 20; i++) await new Promise((ok) => setImmediate(ok)); };
  const signIns = (ws: FakeWs) => ws.sent.slice(1).map((m) => (m as Map<number, unknown>).get(1));
  const signIn = async (ws: FakeWs) => { ws.opened(); ws.said(new Map([[1, 2]])); await turns(); ws.said(new Map([[4, 'view.started']])); };
  let n = 0;
  const renew = async () => ({ token: `renewed-${++n}`, expires: Date.now() / 1000 + 120 });
  try {
    const s = new BoxSocket('ws://gw', { token: 'first', expires: Date.now() / 1000 + 31 }, renew);
    const opened: boolean[] = []; s.onOpen = (o) => opened.push(o);
    s.start(); await turns();
    await signIn(FakeWs.made[0]);
    t.mock.timers.tick(1000); await turns(); // 30 s before it expires
    assert.deepEqual(signIns(FakeWs.made[0]), ['first', 'renewed-1'], 'the fresh token is sent on the same socket');
    assert.deepEqual([FakeWs.made.length, opened], [1, [true]], 'no second socket, and open throughout');
    s.stop();
    // the token has lapsed when the socket is opened: a fresh one is asked for first
    const again = new BoxSocket('ws://gw', { token: 'lapsed', expires: Date.now() / 1000 - 1 }, renew);
    again.start(); await turns();
    await signIn(FakeWs.made[1]);
    assert.deepEqual(signIns(FakeWs.made[1]), ['renewed-2']);
    again.stop();
  } finally { Object.assign(globalThis, { WebSocket: was }); }
});

/** A Soul's box whose gateway answers as `said` names, and the frames sent to it. */
function soulBox(said: (f: string) => object | null): { mb: InstanceType<typeof V2OwnerMailbox>; sock: ReturnType<typeof fakeSocket> } {
  const sock = fakeSocket(said);
  return { mb: new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT)), sock };
}

test('#2753: the owner takes a message back; one answered already says so, and no answer says to try again', async () => {
  let take: object | null = { take: { id: 'm20', refused: 'over' } };
  const { mb } = soulBox((f) => (f.startsWith('put ') ? { sent: { id: 'm20' } } : f === `take ${GRANT}\nm20` ? take : null));
  const sent = await mb.send('come to the library');
  await assert.rejects(sent.takeBack!(), /It was answered, or it ended/);
  take = null;
  await assert.rejects(mb.takeBack('m20', 5), /Try again/);
  assert.equal((await mb.read()).latest?.state, 'sent', 'it waits still');
  take = { close: { id: 'm20', state: 'failed', outcome: 'taken-back' } };
  await sent.takeBack!();
  const after = await mb.read();
  assert.equal(after.latest?.outcome, 'withdrawn'); assert.match(after.latest?.result ?? '', /not given it again/);
  assert.equal(after.takeBack, undefined); assert.equal(after.queued, 0);
});

test('#2753: a full mailbox says what to do', async () => {
  const { mb } = soulBox(() => ({ sent: { refused: 'mail-full' } }));
  await assert.rejects(mb.send('one more'), /Too many messages are waiting for your Soul already\. Take one back/);
});

test('#2753: a message left at night is there after a reload in the morning, and waits still', async () => {
  const store = new Map<string, string>(), was = Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage'), clock = Date.now;
  Object.defineProperty(globalThis, 'sessionStorage', { configurable: true, value: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) } });
  try {
    await soulBox(() => ({ sent: { id: 'm21' } })).mb.send('come to the library');
    const evening = clock();
    Date.now = () => evening + 9 * 3_600_000;
    const { mb, sock } = soulBox(() => null);
    await mb.ready;
    sock.onText!(JSON.stringify({ agent: { grant: GRANT, connected: false } }));
    assert.equal((await mb.read()).latest?.missed, true, 'not known until the gateway says so');
    sock.onText!(JSON.stringify({ kept: ['m21'] }));
    const inbox = await mb.read();
    assert.deepEqual([inbox.latest?.text, inbox.latest?.state, inbox.latest?.missed, inbox.queued], ['come to the library', 'sent', undefined, 1]);
  } finally {
    Date.now = clock;
    if (was) Object.defineProperty(globalThis, 'sessionStorage', was); else delete (globalThis as { sessionStorage?: unknown }).sessionStorage;
  }
});

test('#2753: the gateway says when a message given to an older client ends; a reload keeps that, and a client that knows waiting ends it', async () => {
  const store = new Map<string, string>(), was = Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage');
  Object.defineProperty(globalThis, 'sessionStorage', { configurable: true, value: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => void store.set(k, v), removeItem: (k: string) => void store.delete(k) } });
  try {
    const open = () => { const sock = fakeSocket(() => ({ sent: { id: 'm1' } })); return { sock, mb: new V2OwnerMailbox(async (self) => self.attach(new OwnerBox(), sock, GRANT)) }; };
    const picked = (more: object) => JSON.stringify({ mail: { id: 'm1', state: 'picked', ...more } });
    let { sock, mb } = open();
    await mb.read();
    sock.onText!(picked({ ends: 900 })); // given before the put's answer came
    const sent = await mb.send('wave');
    const ends = sent.latest!.endsAt!;
    assert.ok(Math.abs(ends - Date.now() - 900_000) < 5000, String(ends));
    assert.equal(typeof sent.takeBack, 'function');
    sock.onText!(picked({}));
    assert.equal((await mb.read()).latest!.endsAt, ends, 'given again: its end stays');

    ({ sock, mb } = open());
    assert.equal((await mb.read()).latest!.endsAt, ends, 'after a reload');
    sock.onText!(picked({ ends: -60 }));
    const over = await mb.read();
    assert.ok(over.latest!.endsAt! < Date.now());
    assert.equal(over.queued, 0);
    assert.equal(over.takeBack, undefined, 'it is over: nothing to take back');
    sock.onText!(picked({ waits: true }));
    const waits = await mb.read();
    assert.equal(waits.latest!.endsAt, undefined);
    assert.equal(typeof waits.takeBack, 'function');
  } finally { if (was) Object.defineProperty(globalThis, 'sessionStorage', was); else delete (globalThis as { sessionStorage?: unknown }).sessionStorage; }
});
