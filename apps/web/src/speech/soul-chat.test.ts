// Soul chat: what comes into it and what never does, how lines are grouped and folded, and that it stays small.
//   node --import=./tools/test-harness/web-loader.mjs --test apps/web/src/speech/soul-chat.test.ts
import test from 'node:test'; import assert from 'node:assert/strict';
import { createDialogueStore, ingestDialogue, type DialogueEdgeMessage } from './dialogue-threads.ts';
import { CHAT_ROWS, CHAT_RUN, chatGroups, shortLine, SoulChatLog, type ChatRow } from './soul-chat.ts';
import { COLOURS, KeptColours } from '../souls/soul-colours.ts';
import { firstChatView } from './chat-open.ts';
import { talkOf, speechOf } from '../v2-engine/take-speech.ts';
import { privateTurnOf } from '../v2-engine/take-talk.ts';

const T0 = 1_800_000_000_000;
const said = (who: string, text: string, s: number, more: object = {}) => ({ type: 'edge', kind: 'speech', id: `${who}:${s}`, tick: s * 20, at: T0 + s * 1000, from: { soulId: `s_${who}`, name: who }, text, channel: { kind: 'earshot', radius: 12 }, heardBy: [], ...more }) as DialogueEdgeMessage;
const row = (who: string, s: number, more: Partial<ChatRow> = {}): ChatRow => ({ key: `${who}:${s}`, kind: 'said', tick: s * 20, at: T0 + s * 1000, soulId: who, name: who, text: `${who} ${s}`, replay: false, ...more });
const chatOf = (...m: DialogueEdgeMessage[]) => { const store = createDialogueStore(); ingestDialogue(store, m, [], T0); return store.chat; };

test('every line said aloud comes in once, whoever says it and wherever, in the order it was said', () => {
  const a = said('Ada', 'Morning!', 1), b = said('Bo', 'At the pier', 3), late = said('Cy', 'I was first', 2), store = createDialogueStore();
  ingestDialogue(store, [a, b]); ingestDialogue(store, [a, b, late]);
  assert.deepEqual(store.chat.rows.map((r) => r.name), ['Ada', 'Cy', 'Bo']);
});

test('a private or sealed conversation never comes in: no turn, no words, no sign of it, also not to its own members', () => {
  const who = (node: string) => ({ soulId: `s_${node}`, name: node }), sealed = privateTurnOf({ speaker: 'Ada', at: 1, length: 1, ref: 'r', words: null, private: { conversation: 'c1', members: ['Ada', 'Bo'] } }, 20, T0, who)!;
  const mine = [{ type: 'edge', kind: 'conversation.start', conversation: 'c1', private: true, from: who('Ada'), tick: 1, at: T0 }, { type: 'edge', kind: 'conversation.turn', conversation: 'c1', tick: 2, at: T0, turn: { seq: '1', from: who('Ada'), text: 'the secret', at: T0, tick: 2 } }] as DialogueEdgeMessage[];
  const store = createDialogueStore();
  ingestDialogue(store, [...sealed, ...mine] as DialogueEdgeMessage[], [{ id: 1, tick: 1, at: T0, from: 's_Ada', to: 's_Bo', fromName: 'Ada', toName: 'Bo', act: 'say', text: 'the secret', place: null }] as never, T0);
  assert.ok(store.threads.size > 0, 'the conversation is known to the page');
  assert.deepEqual(store.chat.rows, []);
  assert.deepEqual(chatOf(said('Ada', 'behind this door', 1, { channel: { kind: 'enclosure', placeId: 'room' } })).rows, [], 'behind walls only those inside hear');
});

test('only channels known as public come in: one the page does not know, or a message marked private, stays out', () => {
  const near = { kind: 'earshot', radius: 12 }, of = (more: object) => chatOf(said('Ada', 'hm', 1, more)).rows.length;
  for (const channel of [{ kind: 'whisper' }, { kind: 'private' }, { kind: 'conversation', private: true }, { kind: 'conversation' }, { ...near, private: true }, { kind: 'audience' }, { kind: 'audience', base: { kind: 'enclosure', placeId: 'hall' } }, {}, null, undefined]) assert.equal(of({ channel }), 0, JSON.stringify(channel));
  assert.equal(of({ private: true }), 0); assert.equal(of({ sealed: true }), 0);
  assert.equal(of({}), 1); assert.equal(of({ channel: { kind: 'audience', base: near } }), 1);
});

test('what the live engine sends as public speech is what comes in', () => {
  const m = speechOf(talkOf({ speaker: 'n', at: 50_000, length: 1, ref: 'r', words: '<b>Hi</b>' }, 1, 's_Ada', 'Ada', 50_000, T0), 0);
  assert.deepEqual(chatOf(m as unknown as DialogueEdgeMessage).rows.map((r) => [r.name, r.text]), [['Ada', '<b>Hi</b>']], 'text stays text');
});

test('lines of one Soul in a row are one group; another Soul, a long silence or another place begins a new one', () => {
  const g = chatGroups([row('A', 1), row('A', 2), row('B', 3), row('A', 4), row('A', 400), row('A', 401, { place: 'Pier' }), row('A', 402, { place: 'Barn' })]);
  assert.deepEqual(g.map((x) => [x.name, x.lines.length, x.place]), [['A', 2, null], ['B', 1, null], ['A', 1, null], ['A', 2, 'Pier'], ['A', 1, 'Barn']]);
});

test('a flood by one Soul is folded, and unfolds', () => {
  const flood = Array.from({ length: 16 }, (_, i) => row('A', i, { place: i % 2 ? 'Pier' : 'Barn' })).map((r, i) => (i < 8 ? { ...r, place: null } : r)), g = chatGroups([row('B', -1), ...flood, row('B', 99)]);
  assert.deepEqual(g.map((x) => [x.name, x.lines.length, x.more]), [['B', 1, 0], ['A', CHAT_RUN, 16 - CHAT_RUN], ['B', 1, 0]]);
  assert.deepEqual([g[1]!.lines[0]!.text, g[1]!.lines.at(-1)!.text], ['A 0', 'A 15']);
  assert.equal(chatGroups(flood, new Set([flood[0]!.key]))[0]!.lines.length, 16);
});

test('however long it runs the chat keeps a fixed number of lines, and one Soul cannot push the others out', () => {
  const log = new SoulChatLog();
  for (let i = 0; i < 20; i++) log.add(row('Quiet', i));
  for (let i = 20; i < 5_000; i++) log.add(row(i % 50 ? 'Flood' : 'Other', i));
  assert.equal(log.rows.length, CHAT_ROWS);
  assert.equal(log.rows.filter((r) => r.soulId === 'Quiet').length, 20);
  assert.deepEqual(log.rows.map((r) => r.at), log.rows.map((r) => r.at).sort((a, b) => a - b));
});

test('who comes later came to the world, once; who was there, or is back after the page slept, is no news', () => {
  const log = new SoulChatLog(), at = (names: string[], s: number) => log.present(names.map((n) => [n, n] as const), s * 20, T0 + s * 1000), news = () => log.rows.map((r) => r.name);
  at([], 0); at(['Ada'], 1); at(['Ada', 'Bo'], 5); assert.deepEqual(news(), []);
  at(['Ada', 'Bo', 'Cy'], 30); at(['Ada', 'Bo', 'Cy'], 31); at(['Ada', 'Bo'], 32); at(['Ada', 'Bo', 'Cy'], 40); assert.deepEqual(news(), [], 'not before it stays');
  at(['Ada', 'Bo', 'Cy'], 44); assert.deepEqual(news(), ['Cy']);
  at(['Ada'], 60); at(['Ada', 'Bo', 'Cy'], 70); at(['Ada', 'Bo', 'Cy'], 80); assert.deepEqual(news(), ['Cy'], 'one the page lost and has again did not come twice');
  log.settle(T0 + 100_000); at(['Ada', 'Di'], 101); at(['Ada', 'Di'], 130); assert.deepEqual(news(), ['Cy']);
});

test('a very long line is cut at a word; a word without end too', () => {
  assert.equal(shortLine('short'), null);
  const cut = shortLine('word '.repeat(200))!; assert.ok(cut.length <= 421 && cut.endsWith('word…'));
  assert.equal(shortLine('x'.repeat(4000))!.length, 421);
});

test('closed by default, remembered per browser, and open on air only when the address says so', () => {
  const kept = (v: string | null) => ({ getItem: () => v });
  const closed = { open: false, calm: false, air: false, talk: false }, only = (key: string) => ({ getItem: (k: string) => (k === key ? '1' : null) });
  assert.deepEqual(firstChatView('', kept(null)), closed);
  assert.deepEqual(firstChatView('', only('souls:chat')), { ...closed, open: true });
  assert.deepEqual(firstChatView('?onair=1', only('souls:chat')), { ...closed, calm: true, air: true }, 'a stream is the picture and its subtitles, whoever used the browser');
  assert.deepEqual(firstChatView('?onair=1', only('souls:chat-on-air')), { ...closed, open: true, calm: true, air: true }, 'key C is remembered for the stream');
  assert.deepEqual(firstChatView('?onair=1&chat=1', null), { open: true, calm: true, air: true, talk: false });
  assert.deepEqual(firstChatView('?onair=1&chat=0', only('souls:chat-on-air')), { ...closed, calm: true, air: true }, 'the address decides, not what the browser remembers'); assert.deepEqual(firstChatView('?onair=1&chat=1', kept('0')), { open: true, calm: true, air: true, talk: false });
  assert.deepEqual(firstChatView('?onair=1&chat=talk', null), { open: true, calm: true, air: true, talk: true });
});

test('a name keeps its colour for the life of the page, however many come later; who comes new steps aside', () => {
  const colours = new KeptColours(), talk: string[] = [], first = new Map<string, string>(); let seed = 7;
  for (let i = 0; i < 400; i++) {
    seed = (seed * 48271) % 2147483647; talk.push(`s_${seed % Math.min(20, 3 + Math.floor(i / 10))}`);
    const ids = [...new Set([...talk].reverse())], of = colours.of(ids);
    for (const id of ids) { assert.ok(COLOURS.includes(of.get(id)!)); if (!first.has(id)) first.set(id, of.get(id)!); assert.equal(of.get(id), first.get(id), `${id} at line ${i}`); }
  }
  assert.equal(first.size, 20);
  const few = new KeptColours(); let seen: string[] = [];
  for (let i = 0; i < COLOURS.length; i++) { seen = [`s_${i}`, ...seen]; assert.equal(new Set(few.of(seen).values()).size, seen.length, 'while there is a colour left nobody shares one'); }
  assert.equal(few.of(['s_new', ...seen]).get('s_new'), few.of(seen).get('s_0'), 'with all given: that of the name farthest away in the chat');
});

test('a Soul the camera is held on and who leaves the world gives it back after a few seconds; one only missing for a moment does not', async () => {
  const sent: string[] = [], listeners = new Map<string, ((e: Event) => void)[]>(), saved = (globalThis as { window?: unknown }).window;
  (globalThis as { window?: unknown }).window = { addEventListener: (k: string, f: (e: Event) => void) => listeners.set(k, [...listeners.get(k) ?? [], f]), removeEventListener() {},
    dispatchEvent: (e: CustomEvent<{ soulId?: string }>) => { if (e.detail?.soulId) sent.push(`follow ${e.detail.soulId}`); for (const f of listeners.get(e.type) ?? []) f(e); return true; } };
  try {
    const { GONE_MS, heldCamera, mindHeld, toSoul } = await import('./chat-camera.ts');
    const there = new Set(['s_ada', 's_bo']); let now = 0, tick = 0, camera: { cameraMode: string; selection: { soulId: string | null } } = { cameraMode: 'broadcast', selection: { soulId: null } };
    const handle = { setCameraMode: (m: string) => { sent.push(m); camera = { cameraMode: m, selection: { soulId: null } }; } } as never, on = (soulId: string, cameraMode = 'follow') => { camera = { cameraMode, selection: { soulId } }; };
    const pass = (s: number, line: 'goes on' | 'stands' | 'lost' = 'goes on') => { for (let i = 0; i < s; i++) { now += 1000; if (line === 'goes on') tick += 20; mindHeld({ there: (id) => there.has(id), tick: line === 'lost' ? null : tick, now, camera, handle }); } };
    const look = () => { there.add('s_ada'); toSoul('s_ada', 'Ada', { handle, poseOf: () => [0, 0, 0], entityOf: () => null }); pass(1); assert.equal(heldCamera()?.id, 's_ada', 'the camera is on its way'); on('s_ada'); pass(3); sent.length = 0; }, leaves = () => { there.delete('s_ada'); on('s_ada', 'manual'); };
    look(); pass(600); assert.deepEqual(heldCamera(), { kind: 'soul', id: 's_ada' }, 'however long');
    leaves(); pass(3); there.add('s_ada'); pass(1); on('s_ada'); pass(60); assert.equal(heldCamera()?.id, 's_ada', 'gone for a moment'); assert.deepEqual(sent, ['follow s_ada'], 'and followed again');
    leaves(); pass(1); pass(120, 'lost'); pass(120, 'stands'); assert.equal(heldCamera()?.id, 's_ada', 'the page has no world: nobody left it');
    look(); leaves(); pass(GONE_MS / 1000 + 1); assert.equal(heldCamera(), null); assert.deepEqual(sent, ['broadcast'], 'back to automatic'); pass(60); assert.equal(sent.length, 1);
    // whoever has gone on by another way keeps the camera
    on('s_bo'); look(); on('s_bo'); pass(1); assert.equal(heldCamera(), null, 'another Soul chosen: held no longer'); leaves(); on('s_bo'); pass(60); there.add('s_ada'); pass(5); assert.deepEqual(sent, []);
    look(); on('s_ada', 'manual'); pass(60); assert.equal(heldCamera()?.id, 's_ada', 'moved by hand: the way back stands'); there.delete('s_ada'); pass(2); there.add('s_ada'); pass(2); assert.deepEqual(sent, [], 'not pulled back');
    there.delete('s_ada'); pass(60); assert.equal(heldCamera(), null); assert.deepEqual(sent, [], 'only the hold ends');
  } finally { (globalThis as { window?: unknown }).window = saved; }
});
