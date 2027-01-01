import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { Happening } from '../camera/happenings.ts';
import { stillThere } from './chat-camera.ts';
import { SoulChatLog, type ChatRow } from './soul-chat.ts';
import { ROOM, WorldLog, actWords, didWords, jointWords, nameParts, restWords, thingName, type LogView } from './world-log.ts';

const S = 1e6, NOW = 1_700_000_000_000, NAMES: Record<string, string> = { a: 'Ann', b: 'Bo', c: 'Cy', d: 'Di' };
/** One world: what goes on is written into `on`, `done` and `over`; `at` looks at second `s`. */
function world() {
  const log = new SoulChatLog(), own = new WorldLog(log), w = { on: [] as Happening[], done: [] as { t: 'done'; at: number; body: string; act: string; to: string | null }[], over: [] as { happening: Happening; at: number; how: string }[], whispers: new Set<string>(), asleep: new Map<string, boolean>() };
  const at = (s: number) => own.look({
    t: s * S, tick: s * 20, now: NOW + s * 1000, soul: (id) => (NAMES[id] ? { id, name: NAMES[id]! } : null), name: (id) => NAMES[id] ?? null, thing: (id) => (id === 'ground' ? null : { name: id, p: [1, 0, 2] }),
    private: (b) => w.whispers.has(b), card: () => 'A dance for two to eight on one beat', asleep: w.asleep,
    facts: { now: () => w.on, done: (since, t) => w.done.filter((d) => d.at > since && d.at <= t), over: (since, t) => w.over.filter((d) => d.at > since && d.at <= t) },
  } satisfies LogView);
  const act = (s: number, body: string, act: string, to: string | null = null) => w.done.push({ t: 'done', at: s * S, body, act, to });
  const text = (r: ChatRow) => [r.over ? '' : nameParts(r.who!).map((n) => n.before + n.who.name).join('') + restWords(r.who!.length), didWords(r), r.to?.name, r.thing && `· ${r.thing.name}`].filter(Boolean).join(' ');
  return { ...w, w, log, at, act, lines: () => log.rows.filter((r) => r.who).map(text) };
}
const joint = (who: string[], begun: number | null, name = 'dance_together_activity'): Happening => ({ id: `activity-${name}`, what: 'activity', name, who, target: 'ground', since: begun === null ? null : begun * S, begun: begun === null ? null : begun * S, ends: { sure: 'open', at: null, by: null }, ended: null });
const seat = (who: string, target: string, begun: number): Happening => ({ ...joint([who], begun, 'sit'), id: `seat-${who}`, what: 'seat', target });

test('what several do together is one line with all names; who joins at once comes into it, who joins later has a line, and a long one is over', () => {
  const t = world(), h = joint(['a'], 1); t.w.on = [h];
  t.at(1); assert.deepEqual(t.lines(), [], 'nobody does it together yet');
  h.who = ['a', 'b']; t.at(2); h.who = ['a', 'b', 'c']; t.at(8); t.at(20); assert.deepEqual(t.lines(), ['Ann, Bo and Cy dance together']);
  h.who = ['a', 'b', 'c', 'd']; t.at(90); assert.deepEqual(t.lines().slice(1), ['Di joined the dance']);
  t.w.on = []; t.at(120); assert.deepEqual(t.lines().slice(2), ['The dance is over']);
});

test('an offer nobody took, and one that only began to be made, is no news', () => {
  const t = world(); t.w.on = [{ ...joint(['a', 'b'], 1), begun: null }]; t.at(2); t.at(9); assert.deepEqual(t.lines(), []);
});

test('a deed is told once, however often it is done; who does the same there comes into its line; a side or an end is left out', () => {
  const t = world(); t.at(0);
  for (let s = 1; s < 40; s += 4) t.act(s, 'a', 'return_side_a', 'Tennis court');
  t.act(6, 'b', 'return_side_b', 'Tennis court'); t.act(7, 'a', 'add_fuel', 'Campfire');
  for (let s = 1; s <= 40; s++) t.at(s);
  assert.deepEqual(t.lines(), ['Ann and Bo return · Tennis court', 'Ann adds fuel · Campfire']);
});

test('a gesture names whom it is for; one sits down once it stays, and not where it is known to be busy', () => {
  const t = world(); t.at(0); t.act(1, 'a', 'wave_at', 'b'); t.act(1, 'c', 'move_white', 'Chess table');
  t.w.on = [seat('b', 'Bench', 2), seat('c', 'Chess table', 2)]; t.at(2); t.at(5); assert.equal(t.lines().length, 2);
  t.at(12); t.at(13); assert.deepEqual(t.lines(), ['Ann waves at Bo', 'Bo sits down · Bench', 'Cy moves white · Chess table'].sort((x, y) => t.lines().indexOf(x) - t.lines().indexOf(y)));
});

test('nothing of those who talk in private, nothing of a body that is nobody, no words made of an id', () => {
  const t = world(); t.at(0); t.w.whispers.add('a'); t.act(1, 'a', 'add_fuel', 'Campfire'); t.act(1, 'x9', 'add_fuel', 'Campfire'); t.act(1, 'b', 'K9#2f', 'Campfire');
  t.w.on = [joint(['a', 'b'], 1)]; t.at(2); assert.deepEqual(t.lines(), []);
});

test('a full minute leaves out what is done before what is said, gestures first', () => {
  const t = world(); t.at(0); const say = (n: number) => { for (let i = 0; i < n; i++) t.log.add({ key: `s${t.log.rows.length}`, kind: 'said', tick: 1, at: NOW + 1000, soulId: 'd', name: 'Di', text: 'x', replay: false }); };
  say(ROOM[0]); t.act(1, 'a', 'bow'); t.act(1, 'a', 'add_fuel', 'Campfire'); t.at(2); assert.deepEqual(t.lines().slice(-1), ['Ann adds fuel · Campfire']); assert.ok(!t.lines().includes('Ann bows'));
  say(ROOM[2]); t.act(3, 'b', 'take_log', 'Firewood'); t.w.on = [joint(['b', 'c'], 3)]; t.at(4); assert.deepEqual(t.lines().slice(-1), ['Bo and Cy dance together']); assert.ok(!t.lines().some((l) => l.includes('Firewood')));
});

test('one falls asleep and wakes, told when it holds; who sleeps as the page opens is no news', () => {
  const t = world(); t.w.asleep.set('a', false).set('b', true); for (const s of [0, 20]) t.at(s);
  t.w.asleep.set('a', true); t.at(21); t.at(23); assert.deepEqual(t.lines(), []); t.at(26); assert.deepEqual(t.lines(), ['Ann falls asleep']);
});

test('a picture that went back or was away tells nothing of what lies between', () => {
  const t = world(); t.at(100); t.act(150, 'a', 'add_fuel', 'Campfire'); t.at(200); assert.deepEqual(t.lines(), []);
});

test('words: of acts, of what is done together, of things', () => {
  assert.deepEqual(['push_off_end_2', 'play_happy', 'carry', 'serve_side_a', 'wash', 'K9#'].map((a) => actWords(a, false)), ['pushes off', 'plays happy', 'carries', 'serves', 'washes', null]);
  assert.equal(actWords('add_fuel', true), 'add fuel');
  assert.deepEqual(jointWords('partner_dance_activity', 'A partner dance for two to twelve'), { do: 'started a partner dance', noun: 'partner dance' });
  assert.equal(jointWords('oral_story_circle', 'An oral story circle: a teller').do, 'started an oral story circle');
  assert.equal(jointWords('high_five', null).do, 'are high-fiving'); assert.equal(jointWords('nod_to_each_other', null).do, 'nod to each other');
  assert.equal(jointWords('curtain_call', 'Bow together').do, 'started: curtain call');
  assert.equal(thingName({ kind: 'eden:chess_table@12ab', name: '' }), 'Chess table'); assert.equal(thingName({ kind: 'eden:ground' }), null);
  assert.equal(thingName({ kind: 'eden:bench', placeName: 'north-bench-3f2a9c11' }), 'Bench'); assert.equal(thingName({ kind: 'eden:bench', placeName: "Ann's own bench (old)" }), "Ann's own bench");
  assert.equal(nameParts([1, 2, 3, 4, 5, 6]).length, 4); assert.equal(restWords(6), ' and 2 others'); assert.equal(restWords(5), '');
});

test('a click on something done finds those who are still with it', () => {
  const at: Record<string, readonly [number, number, number]> = { a: [0, 0, 3], b: [60, 0, 0] }, poseOf = (id: string) => at[id] ?? null;
  assert.deepEqual(stillThere(['a', 'b', 'c'], [0, 0, 0], poseOf), ['a']); assert.deepEqual(stillThere(['a', 'b', 'c'], null, poseOf), ['a', 'b']);
});
