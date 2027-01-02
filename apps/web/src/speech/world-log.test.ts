import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { Happening } from '../camera/happenings.ts';
import { stillThere } from './chat-camera.ts';
import { SoulChatLog, type ChatRow } from './soul-chat.ts';
import { ROOM, WorldLog, actForm, atForm, didWords, fill, jointWords, nameParts, restWords, thingName, type LogView } from './world-log.ts';

const S = 1e6, NOW = 1_700_000_000_000, NAMES: Record<string, string> = { a: 'Ann', b: 'Bo', c: 'Cy', d: 'Di' };
/** One world: what goes on is written into `on`, `done` and `over`; `at` looks at second `s`. */
function world() {
  const log = new SoulChatLog(), own = new WorldLog(log), w = { on: [] as Happening[], done: [] as { t: 'done'; at: number; body: string; act: string; to: string | null }[], over: [] as { happening: Happening; at: number; how: string }[], whispers: new Set<string>(), asleep: new Map<string, boolean>(), result: null as { winner: string | null; over: boolean } | null };
  const at = (s: number) => own.look({
    t: s * S, tick: s * 20, now: NOW + s * 1000, soul: (id) => (NAMES[id] ? { id, name: NAMES[id]! } : null), name: (id) => NAMES[id] ?? null, thing: (id) => (id === 'ground' ? null : { name: id, kind: id.toLowerCase().replace(' ', '_'), p: [1, 0, 2] }), result: () => w.result,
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
  h.who = ['a', 'b']; t.at(2); h.who = ['a', 'b', 'c']; t.at(8); t.at(20); assert.deepEqual(t.lines(), ['Ann, Bo and Cy are dancing together']);
  h.who = ['a', 'b', 'c', 'd']; t.at(90); assert.deepEqual(t.lines().slice(1), ['Di joined the dance']);
  t.w.on = []; t.at(120); assert.deepEqual(t.lines().slice(2), ['The dance is over']);
});

test('an offer nobody took, and one that only began to be made, is no news', () => {
  const t = world(); t.w.on = [{ ...joint(['a', 'b'], 1), begun: null }]; t.at(2); t.at(9); assert.deepEqual(t.lines(), []);
});

test('a deed is told once, however often it is done; who does the same there comes into its line; what has no words is being busy there', () => {
  const t = world(); t.at(0); for (let s = 1; s < 40; s += 4) t.act(s, 'a', 'add_fuel', 'Campfire');
  t.act(6, 'b', 'add_fuel', 'Campfire'); t.act(7, 'c', 'turn_the_crank', 'Odd engine'); for (let s = 1; s <= 40; s++) t.at(s);
  assert.deepEqual(t.lines(), ['Ann and Bo put a log on the fire · Campfire', 'Cy is busy · Odd engine']);
});

test('a game is one line at its beginning, once two play, and one at its end with what came of it; its moves are none', () => {
  const t = world(); t.at(0); t.act(1, 'a', 'play_white', 'Chess table'); for (let s = 1; s < 12; s++) t.at(s); assert.deepEqual(t.lines(), []);
  t.act(12, 'b', 'play_black', 'Chess table'); for (let s = 14; s < 200; s += 20) { t.act(s, 'a', 'move_white', 'Chess table'); t.act(s + 9, 'b', 'move_black', 'Chess table'); }
  for (let s = 12; s < 205; s++) t.at(s); assert.deepEqual(t.lines(), ['Ann and Bo are playing chess · Chess table']);
  t.w.result = { winner: 'black', over: true }; for (let s = 205; s < 400; s++) t.at(s); assert.deepEqual(t.lines().slice(1), ['Bo wins at chess against Ann · Chess table']);
});

test('a game both leave has no winner; an instrument is one line while it is played, and its end none', () => {
  const t = world(); t.at(0); t.act(1, 'a', 'play_white', 'Chess table'); t.act(1, 'b', 'play_black', 'Chess table'); t.act(2, 'c', 'play_happy', 'Drum kit'); for (let s = 1; s < 90; s++) { if (s % 30 === 0) { t.act(s, 'a', 'move_white', 'Chess table'); t.act(s, 'b', 'move_black', 'Chess table'); t.act(s, 'c', 'play_sad', 'Drum kit'); } t.at(s); }
  t.act(90, 'a', 'leave_white', 'Chess table'); t.act(90, 'b', 'leave_black', 'Chess table'); t.act(90, 'c', 'stop', 'Drum kit'); for (let s = 90; s < 300; s++) t.at(s);
  assert.deepEqual(t.lines(), ['Ann and Bo are playing chess · Chess table', 'Cy is playing the drums · Drum kit', 'Ann and Bo stop playing chess · Chess table']);
});

test('nods, waves and looks are no news; one sits down once it stays, and not where it is known to be busy', () => {
  const t = world(); t.at(0); t.act(1, 'a', 'wave_at', 'b'); t.act(1, 'a', 'nod'); t.act(1, 'c', 'light', 'Campfire');
  t.w.on = [seat('b', 'Bench', 2), seat('c', 'Campfire', 2)]; t.at(2); t.at(5); t.at(12); t.at(13); assert.deepEqual(t.lines().sort(), ['Bo sits down · Bench', 'Cy lights the fire · Campfire']);
  // (to write somewhere is no news, and hides nothing: who sits there is told)
  const d = world(); d.at(0); d.act(1, 'a', 'write', 'School desk'); d.w.on = [seat('a', 'School desk', 1)]; d.at(2); d.at(12); assert.deepEqual(d.lines(), ['Ann sits down · School desk']);
});

test('nothing of those who talk in private, nothing of a body that is nobody, no words made of an id', () => {
  const t = world(); t.at(0); t.w.whispers.add('a'); t.act(1, 'a', 'add_fuel', 'Campfire'); t.act(1, 'x9', 'add_fuel', 'Campfire'); t.act(1, 'b', 'K9#2f', 'Campfire');
  t.w.on = [joint(['a', 'b'], 1)]; t.at(2); assert.deepEqual(t.lines(), ['Bo is busy · Campfire']);
});

test('a full minute leaves out what is done before what is said, gestures first', () => {
  const t = world(); t.at(0); const say = (n: number) => { for (let i = 0; i < n; i++) t.log.add({ key: `s${t.log.rows.length}`, kind: 'said', tick: 1, at: NOW + 1000, soulId: 'd', name: 'Di', text: 'x', replay: false }); };
  say(ROOM[0]); t.w.on = [seat('a', 'Bench', -20)]; t.act(1, 'a', 'add_fuel', 'Campfire'); t.at(2); assert.deepEqual(t.lines(), ['Ann puts a log on the fire · Campfire']);
  say(ROOM[1]); t.act(3, 'b', 'take_log', 'Firewood'); t.w.on = [joint(['b', 'c'], 3)]; t.at(4); assert.deepEqual(t.lines().slice(1), ['Bo and Cy are dancing together']);
});

test('one falls asleep and wakes, told when it holds; who sleeps as the page opens is no news', () => {
  const t = world(); t.w.asleep.set('a', false).set('b', true); for (const s of [0, 20]) t.at(s);
  t.w.asleep.set('a', true); t.at(21); t.at(23); assert.deepEqual(t.lines(), []); t.at(26); assert.deepEqual(t.lines(), ['Ann falls asleep']);
});

test('a picture that went back or was away tells nothing of what lies between', () => {
  const t = world(); t.at(100); t.act(150, 'a', 'add_fuel', 'Campfire'); t.at(200); assert.deepEqual(t.lines(), []);
});

test('words: of acts, of what is done together, of things', () => {
  assert.equal(fill(actForm('feed', 'planter')!, false), 'feeds the plants'); assert.equal(fill(actForm('sit', 'campfire')!, true), 'sit down by the fire'); assert.equal(actForm('open', 'door'), ''); assert.equal(actForm('turn_the_crank', 'odd'), null); assert.equal(actForm('constructor', 'odd'), null);
  assert.equal(atForm('drum_kit')!.do, 'playing the drums');
  assert.equal(jointWords('partner_dance_activity', null)!.do, 'are dancing together'); assert.equal(jointWords('nod_to_each_other', null), null);
  assert.deepEqual(jointWords('river_clean_up', 'A river clean up for many'), { do: 'started a river clean up', noun: 'river clean up' }); assert.equal(jointWords('lantern_walk', null)!.do, 'started “lantern walk”'); assert.equal(jointWords('mow_together', null)!.do, 'mow together');
  assert.equal(thingName({ kind: 'eden:chess_table@12ab', name: '' }), 'Chess table'); assert.equal(thingName({ kind: 'eden:ground' }), null);
  assert.equal(thingName({ kind: 'eden:bench', placeName: 'north-bench-3f2a9c11' }), 'Bench'); assert.equal(thingName({ kind: 'eden:bench', placeName: "Ann's own bench (old)" }), "Ann's own bench");
  assert.equal(nameParts([1, 2, 3, 4, 5, 6]).length, 4); assert.equal(restWords(6), ' and 2 others'); assert.equal(restWords(5), '');
});

test('a click on something done finds those who are still with it', () => {
  const at: Record<string, readonly [number, number, number]> = { a: [0, 0, 3], b: [60, 0, 0] }, poseOf = (id: string) => at[id] ?? null;
  assert.deepEqual(stillThere(['a', 'b', 'c'], [0, 0, 0], poseOf), ['a']); assert.deepEqual(stillThere(['a', 'b', 'c'], null, poseOf), ['a', 'b']);
});
