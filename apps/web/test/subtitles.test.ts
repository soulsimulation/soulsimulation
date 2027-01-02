// #10938: conversation as subtitles. Which conversation is shown, how long a line stands, who may read it, and the choice.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createDialogueStore, ingestDialogue, type DialogueThread } from '../src/speech/dialogue-threads.ts';
import { headPlaces, paintSpeakingDot, placeHeads, showSpeech, speakingClock, speakingNow, speakNow } from '../src/speech/dialogue-speaking.ts';
import { SpectatorSpeechLayer } from '../src/speech/WorldSpectatorSpeech.ts';
import { alike, COLOURS, coloursFor, SoulColours } from '../src/souls/soul-colours.ts';
import { arrowOf, arrowStands, ARROW_MS, besideWords, chooseConversation, CHOICE_KEY, cutLine, GONE_MS, liftOver, noRoomOver, partMs, PART_MIN_MS, PART_WIDTH, readChoice, rowsOf, speechLook, SubtitleStage, textWidth, timeLines, upAt, voiceMs, type Place, type Shown, type Spoken, type Timed } from '../src/speech/subtitles.ts';
import { addInExchange, BEHIND_MS, readMs, READ_MIN_MS, REST_MS, ROOM_MS, type Exchange } from '../src/speech/scene-lines.ts';

const TICK = 50, sec = (s: number) => Math.round(s * 1000 / TICK);
const line = (soulId: string, at: number, text: string): Spoken => ({ key: `${soulId}@${at}`, tick: sec(at), soulId, name: soulId, text });
const at = (x: number, over: Partial<Place> = {}): Place => ({ p: [x, 0, 0], seen: true, out: false, near: true, off: 0.2, side: 1, ...over });

/* the choice */
test('automatic: subtitles while Broadcast or Follow holds the camera, bubbles in the free camera', () => {
  assert.deepEqual(['broadcast', 'follow', 'manual'].map((cameraMode) => speechLook('automatic', { cameraMode })), ['subtitles', 'subtitles', 'bubbles']);
  assert.equal(speechLook('automatic', { cameraMode: 'manual', flyingTo: 's1' }), 'subtitles', 'a flight to a Soul is Follow on its way');
  assert.equal(speechLook('automatic', null), 'bubbles');
  for (const c of ['subtitles', 'bubbles', 'off'] as const) for (const cameraMode of ['broadcast', 'manual']) assert.equal(speechLook(c, { cameraMode }), c);
});
test('the choice is kept in the browser; an unknown one and a blocked store are Automatic', () => {
  const kept = new Map<string, string>(), store = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); } };
  assert.equal(readChoice(store), 'automatic');
  chooseConversation('off', store); assert.equal(readChoice(store), 'off');
  kept.set(CHOICE_KEY, 'shouting'); assert.equal(readChoice(store), 'automatic');
  const blocked = { getItem: () => { throw new Error('blocked'); }, setItem: () => { throw new Error('blocked'); } };
  assert.equal(readChoice(blocked), 'automatic'); assert.doesNotThrow(() => chooseConversation('automatic', blocked));
});

test('over an open Build bar the lines stand while there is room; over a tall one on a phone the words go over the heads', () => {
  assert.equal(noRoomOver(0, 390, 844), false, 'no bar'); assert.equal(noRoomOver(200, 390, 844), false, 'a low bar on a phone'); assert.equal(noRoomOver(330, 390, 844), true, 'a tall one');
  assert.equal(noRoomOver(180, 390, 844, true), true, 'a low one on a phone that follows a Soul: its name plate is there'); assert.equal(noRoomOver(0, 390, 844, true), false, 'no bar'); assert.equal(noRoomOver(200, 1280, 720, true), false, 'a wide screen');
  assert.equal(noRoomOver(330, 1280, 720), false, 'a wide screen has room'); assert.equal(noRoomOver(200, 844, 390), true, 'a phone on its side has none');
});

/* one line */
const LONG = "Oona, Bram: shall we take the camp-car to Bombay Beach together? I'll take the wheel, if that suits you. Please board, and I'll wait until you're both in before we set off. " +
  'Three stops in mind: the old sets, then the inn, then the pipe ribs on the salt flats, and home before the light goes.';
const phone = (part: string) => rowsOf('Oona: ' + part, 40, textWidth) <= 2;
test('a long line is cut into parts that lose no word and fit their rows; a part ends after a sentence where one ends near', () => {
  for (const fits of [undefined, phone]) {
    const parts = cutLine(LONG, fits);
    assert.equal(parts.join(' '), LONG); assert.ok(parts.length > 3 && parts.every((p) => textWidth(p) <= PART_WIDTH && (!fits || fits(p))), JSON.stringify(parts));
    assert.ok(parts.filter((p) => /[.?!]$/.test(p)).length >= 2, JSON.stringify(parts)); assert.ok(parts.every((p) => p.length > 15), 'no crumbs ' + JSON.stringify(parts));
  }
  assert.deepEqual(cutLine('  Hello   there. '), ['Hello there.']); assert.deepEqual(cutLine('   '), []);
  const word = 'a'.repeat(200); assert.equal(cutLine(word).join(''), word); assert.ok(cutLine(word, phone).every(phone)); assert.equal(cutLine(word, () => false).join(''), word, 'ends where nothing fits');
  const korean = '오늘은 다 같이 마을 광장에서 저녁을 먹고 나서 호수까지 걸어갑시다. 비가 오면 온실에서 만나요, 우산은 문 옆에 있습니다. 모두 천천히 오세요.';
  assert.ok(cutLine(korean).every((p) => textWidth(p) <= PART_WIDTH)); assert.equal(cutLine(korean).join('').replace(/ /g, ''), korean.replace(/ /g, ''));
  const chinese = '我们今天晚上一起去湖边散步吧，然后在温室里吃晚饭。如果下雨的话就在门口见面，雨伞放在门旁边。大家慢慢来，不用着急，时间还很多。';
  assert.equal(cutLine(chinese).join(''), chinese); assert.ok(cutLine(chinese).length > 1 && cutLine(chinese).every((p) => !/^\p{P}/u.test(p)), 'no part begins with a stop');
});
test('rows are counted as they are drawn: words stay whole, a word wider than a row is broken', () => {
  assert.deepEqual([rowsOf('one two', 7, textWidth), rowsOf('one two', 6, textWidth), rowsOf('one two three', 7, textWidth), rowsOf('a'.repeat(20), 7, textWidth)], [1, 2, 2, 3]);
});
test('a line stands 3 to 8 s by its length, and never less than it takes to say (15 letters a second)', () => {
  assert.ok(partMs('x'.repeat(70)) > partMs('x'.repeat(40)));
  for (const text of ['Hi.', 'All aboard, off we go!', LONG, 'x'.repeat(400), LONG.repeat(3)]) for (const fits of [undefined, phone]) {
    const [t] = timeLines([line('a', 10, text)], TICK, (l) => cutLine(l.text, fits));
    assert.ok(t.until - t.from >= voiceMs(text), `${text.length} letters: ${t.until - t.from} of ${voiceMs(text)}`);
    t.parts.forEach((p, i) => { const ms = (t.parts[i + 1]?.from ?? t.until) - p.from; assert.ok(ms >= 3000 && ms <= 8000 && ms >= voiceMs(p.text), `${ms}`); });
  }
});

/* the lines of one conversation */
test('at most two speakers, the newest below; the first line does not move when the second comes', () => {
  const lines = [line('a', 10, 'Shall we go to the lake before it gets dark tonight?'), line('b', 11, 'Yes, let me fetch my coat and the lantern first.'), line('c', 12, 'Wait for me, I am coming along with you both!')];
  const timed = timeLines(lines, TICK), rows = (t: number) => upAt(timed, t * 1000).map((u) => [u.soulId, u.row]);
  assert.deepEqual(rows(10.5), [['a', 0]]); assert.deepEqual(rows(11.5), [['a', 0], ['b', 1]]);
  assert.deepEqual(rows(12.5), [['a', 0], ['b', 1]], 'the third waits until the first has been said');
  const c = timed[2], a = timed[0]; assert.equal(c.from, a.until); assert.ok(a.until - a.from >= Math.max(voiceMs(a.line.text), PART_MIN_MS));
  assert.deepEqual(rows(c.from / 1000 + 0.1), [['b', 0], ['c', 1]]);
});
test('whatever they say and when: never three lines, never one speaker twice, never cut off before it is said', () => {
  let seed = 7; const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
  for (let round = 0; round < 60; round++) {
    let t = 10; const lines = Array.from({ length: 25 }, () => line('abcde'[Math.floor(rnd() * 5)], t += rnd() * 5, 'word '.repeat(1 + Math.floor(rnd() * 50)).trim()));
    const timed = timeLines(lines, TICK);
    for (const x of timed) assert.ok(x.until - x.from >= Math.max(voiceMs(x.line.text), PART_MIN_MS) - 1e-6, `cut off: ${x.until - x.from} of ${voiceMs(x.line.text)}`);
    let before = new Map<string, number>();
    for (let ms = 9_000; ms < 200_000; ms += 250) {
      const up = upAt(timed, ms); assert.ok(up.length <= 2); assert.equal(new Set(up.map((u) => u.soulId)).size, up.length);
      if (up.length === 2) { assert.deepEqual(up.map((u) => u.row), [0, 1]); assert.ok(up[0].from <= up[1].from, 'the newest below'); }
      for (const u of up) if (before.get(u.key) === 0) assert.equal(u.row, 0, 'a line never goes down');
      before = new Map(up.map((u) => [u.key, u.row]));
    }
  }
});

test('the last part of a long line stands as long as it takes to say, though a third person speaks meanwhile', () => {
  const kit = "I have three stops in mind: the old sets, then the inn, then the pipe ribs on the salt flats. We stop wherever one of you calls out, and if it gets too hot we wait at the inn until the sun is lower.";
  const [t, bram, oona] = timeLines([line('kit', 14, kit), line('bram', 26, 'Suits me well.'), line('oona', 27.5, 'Slow down a little, I want to see the mountains from here.')], TICK, (l) => cutLine(l.text, phone));
  const last = t.parts.at(-1)!; assert.ok(last.text.length > 60 && t.until - last.from >= voiceMs(last.text), `${last.text.length} letters: ${t.until - last.from} ms`); assert.equal(oona.from, Math.min(t.until, bram.until), 'she comes when one of the two leaves');
});

/* which conversation */
const HEARS: Record<string, string[]> = { kit: ['oona', 'bram'], oona: ['kit', 'bram'], bram: ['kit', 'oona'], ada: ['basil'], basil: ['ada'], juno: ['otis'], otis: ['juno'] };
const say = (who: string, at: number, text: string, more: object = {}) => ({ type: 'edge' as const, kind: 'speech', id: `${who}${at}`, tick: sec(at), at: at * 1000, from: { soulId: who, name: who }, text, channel: { kind: 'earshot', radius: 5 }, heardBy: HEARS[who], ...more });
const store = (...m: object[]) => { const s = createDialogueStore(); ingestDialogue(s, m as never, [], 1e9); return [...s.threads.values()]; };
const sealed = (text: string | null, more: object = {}) => [{ type: 'edge', kind: 'conversation.start', conversation: 'c1', private: true, from: { soulId: 'kit', name: 'kit' }, invited: [{ soulId: 'oona', name: 'oona' }], tick: sec(9), at: 9000 },
  text === null ? { type: 'edge', kind: 'conversation.talking', conversation: 'c1', from: { soulId: 'kit', name: 'kit' }, tick: sec(10), at: 10_000, ...more }
    : { type: 'edge', kind: 'conversation.turn', conversation: 'c1', turn: { seq: 1, from: { soulId: 'kit', name: 'kit' }, text }, tick: sec(10), at: 10_000, ...more }];
const CAR = { kit: at(0), oona: at(1), bram: at(2) }, PAIRS = { ada: at(12, { off: 0.7 }), basil: at(13, { off: 0.7 }), juno: at(-12, { off: 0.9 }), otis: at(-13, { off: 0.9 }) };
const places = (o: Record<string, Place>) => new Map(Object.entries(o));
/** What a screen shows at `t` seconds; `on`: a screen that has looked already. */
const show = (threads: readonly DialogueThread[], where: Map<string, Place>, t: number, on = new SubtitleStage(), more: object = {}, past = false): Shown | null =>
  on.at({ threads, places: where, now: t * 1000, clock: t * 1000, tickMs: TICK, past, ...more });
const who = (s: Shown | null) => s?.up.map((u) => u.soulId) ?? null;
const THREE = store(say('ada', 10, 'The bread is out of the oven.'), say('kit', 10.2, 'All aboard, off we go!'), say('juno', 10.6, 'Did you water the beans?'), say('bram', 11, 'Ready when you are.'), say('basil', 11.3, 'I will fetch the butter.'));

test('three talk in a car, two pairs near: only the car, then only whom the camera turns to', () => {
  const here = places({ ...CAR, ...PAIRS });
  const on = new SubtitleStage(); assert.deepEqual(who(show(THREE, here, 12, on)), ['kit', 'bram']);
  const turned = places({ kit: at(0, { off: 0.9 }), oona: at(1, { off: 0.9 }), bram: at(2, { off: 0.9 }), ada: at(12, { off: 0.1 }), basil: at(13, { off: 0.1 }) });
  assert.deepEqual(who(show(THREE, turned, 12, on)), ['ada', 'basil']);
});
test('a car that stops beside another group and drives on is its own conversation again, though the panel holds one thread', () => {
  const mixed = store(say('kit', 10, 'Morning, Ada!', { heardBy: ['oona', 'bram', 'ada'] }), say('ada', 12, 'Morning! Bread?', { heardBy: ['kit', 'basil'] }), say('basil', 40, 'They are gone.'), say('kit', 41, 'What a nice morning.'), say('oona', 42, 'Left at the sign.'));
  assert.equal(mixed.length, 1, 'one thread');
  assert.deepEqual(who(show(mixed, places({ ...CAR, ...PAIRS }), 43)), ['kit', 'oona']);
});
test('the followed Soul’s conversation comes first, even outside the picture; then that of Broadcast’s subject', () => {
  const here = places({ ...CAR, ...PAIRS, juno: at(-12, { seen: false, out: true, side: -1 }), otis: at(-13, { seen: false, out: true }) });
  assert.deepEqual(who(show(THREE, here, 12, undefined, { followed: 'juno' })), ['juno']);
  assert.deepEqual(who(show(THREE, here, 12, undefined, { subject: 'ada' })), ['ada', 'basil']);
});
test('for 40 s after the followed Soul, or Broadcast’s subject, has spoken its neighbours wait; what it hears is shown', () => {
  const here = places({ ...CAR, ...PAIRS }), t = store(say('kit', 10, 'Off we go!'), say('ada', 20, 'The bread is ready.'), say('oona', 30, 'Left at the sign.'), say('ada', 40, 'Who wants some?'), say('ada', 51, 'It is still warm.'));
  for (const more of [{ followed: 'kit' }, { subject: 'kit' }]) {
    const on = new SubtitleStage(), at = (s: number) => who(show(t, here, s, on, more)) ?? [];
    assert.deepEqual([at(11), at(21), at(31), at(41), at(51.5)], [['kit'], [], ['oona'], [], ['ada']], JSON.stringify(more));
  }
  assert.deepEqual(who(show(t, here, 21)), ['ada'], 'the camera is on nobody'); assert.deepEqual(who(show(t, here, 21, undefined, { followed: 'oona' })), ['ada'], 'oona has not spoken yet');
  // world time: however long the page is paused, and at once after a jump
  const on = new SubtitleStage(), look = (s: number, clock: number) => who(on.at({ threads: t, places: here, now: s * 1000, clock, tickMs: TICK, past: true, followed: 'kit' })) ?? [];
  assert.deepEqual([look(21, 0), look(21, 600_000), look(51.5, 600_250), look(21, 600_500), look(9, 600_750), look(51.5, 601_000)], [[], [], ['ada'], [], [], ['ada']]);
});
test('a Soul the camera is on whose talk cannot be shown silences nobody', () => {
  const ada = say('ada', 11, 'The bread is ready.'), here = places({ ...CAR, ...PAIRS }), away = places({ ...CAR, ...PAIRS, kit: at(0, { seen: false, out: true }) });
  for (const more of [{ followed: 'kit' }, { subject: 'kit' }]) {
    const look = (m: object[], where: Map<string, Place>, s = 11.5) => show(store(...m, ada), where, s, undefined, more)?.up.map((u) => u.whole) ?? [];
    assert.deepEqual(look(sealed('Meet me at nine.'), here), ['Meet me at nine.'], 'in the picture: its own words');
    assert.deepEqual(look(sealed('Meet me at nine.'), away), ['The bread is ready.'], 'outside it: the others, nothing of the private talk');
    assert.deepEqual([look(sealed(null), here, 10.5), look(sealed(null), here)], [['…'], ['The bread is ready.']], 'a private … until another says words');
    const on = new SubtitleStage(), t = store(...sealed('Meet me at nine.'), ada); on.forget(store(...sealed('Meet me at nine.')));
    assert.deepEqual(show(t, here, 11.5, on, more)?.up.map((u) => u.whole), ['The bread is ready.'], 'closed for this person');
  }
  const t = [say('kit', 10, 'Off we go!')];
  assert.deepEqual(who(show(store(...t, ada), away, 11.5, undefined, { subject: 'kit' })), ['ada'], 'Broadcast’s subject out of the picture');
});
test('nobody who is neither in the picture nor followed; a speaker outside it only beside one who is in it, with an arrow', () => {
  const away = { seen: false, out: true, side: -1 as const };
  assert.equal(show(THREE, places({ kit: at(0, away), bram: at(2, away) }), 12), null);
  assert.equal(show(THREE, new Map(), 12), null, 'nor anybody whose place is not known');
  const half = places({ kit: at(0, away), oona: at(1), bram: at(2) }), s = show(THREE, half, 12);
  assert.deepEqual(who(s), ['kit', 'bram']);
  assert.deepEqual(s!.up.map((u) => arrowOf(half.get(u.soulId))), ['left', null]);
  assert.equal(arrowOf(at(0, { seen: false })), null, 'behind a wall but inside the edges: no arrow'); assert.equal(arrowOf(undefined), null);
});
test('a moment out of sight does not end a line, a longer one does, and it does not come back', () => {
  const t = store(say('kit', 10, 'Off we go, all three of us, to the lake!')), on = new SubtitleStage(), here = places(CAR), gone = places(PAIRS);
  assert.deepEqual(who(show(t, here, 10.5, on)), ['kit']); assert.deepEqual(who(show(t, gone, 10.75, on)), ['kit']); assert.deepEqual(who(show(t, here, 11, on)), ['kit']);
  assert.equal(show(t, gone, 11 + GONE_MS / 1000 + 0.1, on), null, 'the moment counts from when it was last in the picture');
  assert.equal(show(t, here, 12, on), null);
});
test('words beat an empty pause: a private turn ends and its speaker says something aloud; the pair beside speaks while the car is still', () => {
  const t = [...sealed(null), say('kit', 14, 'Everybody, dinner is ready at the inn!', { heardBy: ['bram'] })];
  for (const followed of ['kit', null]) {
    const on = new SubtitleStage(), st = store(...t); let words = 0;
    for (let s = 10; s < 20; s += 0.25) if (show(st, places(CAR), s, on, { followed })?.up.some((u) => u.whole.startsWith('Everybody'))) words++;
    assert.ok(words >= 12, `followed ${followed}: ${words / 4} s of words`);
  }
  const on = new SubtitleStage(), two = store(say('kit', 10, 'Off we go!'), say('ada', 14, 'The bread is ready.')), here = places({ ...CAR, ...PAIRS });
  assert.deepEqual(who(show(two, here, 10.5, on)), ['kit']); assert.deepEqual(who(show(two, here, 13.5, on)), [], 'a pause'); assert.deepEqual(who(show(two, here, 14.5, on)), ['ada']);
});
test('words said to a followed Soul who has been silent, from outside the picture', () => {
  const t = store(say('ada', 100, 'Kit, would you hold this for me?', { heardBy: ['kit'] })), away = { seen: false, out: true };
  const s = show(t, places({ kit: at(0), ada: at(4, away) }), 101, undefined, { followed: 'kit' });
  assert.deepEqual([who(s), arrowOf(at(4, away))], [['ada'], 'right']);
  assert.equal(show(t, places({ kit: at(0), ada: at(4, away) }), 101), null, 'nobody followed, nobody of it in the picture');
  assert.equal(show(t, places({ bram: at(60), ada: at(4, away) }), 101, undefined, { followed: 'bram' }), null, 'said to somebody else');
});

/* from refresh to refresh */
const WORDS = 'the old sets and then the inn by the shore where the light goes late and the bread is warm so come along with us now'.split(' ');
const rng = (seed: number) => () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
/** `n` Souls talk by turns, a line about every `gap` s, from 10 s to `to`. */
const chatter = (n: number, gap: number, to: number, seed = 3) => { const rnd = rng(seed), ids = Array.from({ length: n }, (_, i) => `s${i}`), out = []; let last = -1;
  for (let t = 10; t < to; t += gap * (0.5 + rnd())) { let i; do i = Math.floor(rnd() * n); while (i === last); last = i; out.push(say(ids[i], +t.toFixed(2), Array.from({ length: 4 + Math.floor(rnd() * 26) }, () => WORDS[Math.floor(rnd() * WORDS.length)]).join(' ') + '.', { heardBy: ids })); }
  return out; };
/** Looks four times a second while the lines come in. → what went wrong on the screen. */
function watch(messages: ReturnType<typeof chatter>, where: (t: number) => Map<string, Place>, to: number, more: object = {}) {
  const st = createDialogueStore(), on = new SubtitleStage(), first = new Map<string, number>(), gone = new Set<string>(), bad = { early: 0, back: 0, retimed: 0, tooMany: 0 }, cutFor: string[] = []; let i = 0, prev: Shown['up'] = [];
  for (let t = 10; t < to; t += 0.25) {
    const j = i; while (i < messages.length && messages[i].tick * TICK <= t * 1000) i++; if (i > j) ingestDialogue(st, messages.slice(j, i) as never, [], 1e9);
    const up = show([...st.threads.values()], where(t), t, on, more)?.up ?? [];
    if (up.length > 2 || new Set(up.map((u) => u.soulId)).size < up.length) bad.tooMany++;
    for (const u of up) { if (gone.has(u.key)) bad.back++; if ((first.get(u.key) ?? u.from) !== u.from) bad.retimed++; first.set(u.key, u.from); }
    for (const p of prev) if (!up.some((u) => u.key === p.key)) { gone.add(p.key); if (t * 1000 - p.from < Math.max(PART_MIN_MS, voiceMs(p.whole)) - 1) { bad.early++; cutFor.push(`${p.soulId} for ${up.map((u) => u.soulId)}`); } }
    prev = up;
  }
  return { shown: first.size, cutFor, ...bad };
}
const FINE = { early: 0, back: 0, retimed: 0, tooMany: 0 };
test('over many minutes a line that has begun keeps its times and none returns, though the page forgets old lines', () => {
  for (const [n, gap] of [[10, 2], [3, 2.5], [4, 3]]) {
    const { shown, cutFor, ...bad } = watch(chatter(n, gap, 700), () => places(Object.fromEntries(Array.from({ length: n }, (_, i) => [`s${i}`, at(i % 4)]))), 700);
    assert.ok(shown > 80, `${shown} lines`); assert.deepEqual(bad, FINE, `${n} Souls, a line every ${gap} s: ${cutFor}`);
  }
});
test('a Soul that sways where earshot ends, or walks off in the middle of a line: no line is cut', () => {
  for (const sway of [0.05, 0.2, 1]) { const { shown, cutFor, ...bad } = watch(chatter(3, 3, 120), (t) => places({ s0: at(0), s1: at(1), s2: at(6.5 + sway * Math.sin(t * 2.7), { off: 0.25 }) }), 120); assert.ok(shown > 15); assert.deepEqual(bad, FINE, `${sway} m: ${cutFor}`); }
  const t = store(say('kit', 10, 'Wait there, I only want to look at the shore for a moment.'), say('bram', 11, 'We wait for you here, take your time.')), on = new SubtitleStage(), far = (x: number) => places({ ...CAR, kit: at(x) });
  assert.deepEqual(who(show(t, far(0), 11.25, on)), ['kit', 'bram']); assert.deepEqual(who(show(t, far(20), 13, on)), ['kit', 'bram']);
});
test('beside a followed Soul who speaks now and then: hardly a neighbour’s line is begun, and none is cut off for its next word', () => {
  const own = chatter(2, 12, 900, 5), near = chatter(2, 6, 900, 9).map((m) => ({ ...m, id: 'x' + m.id, from: { soulId: 'x' + m.from.soulId, name: 'x' }, heardBy: ['xs0', 'xs1'] }));
  const where = places({ s0: at(0), s1: at(1), xs0: at(12), xs1: at(13) }), { cutFor } = watch([...own, ...near].sort((p, q) => p.tick - q.tick) as never, () => where, 900, { followed: 's0' });
  assert.ok(cutFor.filter((c) => c.startsWith('x')).length <= 2, `${cutFor}`);
});
test('two groups that meet and part: a line is cut only for the followed Soul’s own conversation', () => {
  const a = chatter(3, 3, 200, 5), b = chatter(3, 3, 200, 9).map((m) => ({ ...m, id: 'x' + m.id, from: { soulId: 'x' + m.from.soulId, name: 'x' + m.from.name }, heardBy: ['xs0', 'xs1', 'xs2'] }));
  const x = (t: number) => 14 * Math.abs(Math.sin(t / 15)), where = (t: number) => places(Object.fromEntries([0, 1, 2].flatMap((i) => [[`s${i}`, at(i)], [`xs${i}`, at(3 + x(t) + i, { off: 0.5 })]])));
  const { shown, cutFor, ...bad } = watch([...a, ...b].sort((p, q) => p.tick - q.tick) as never, where, 200, { followed: 's0' }); assert.ok(shown > 25);
  assert.deepEqual({ ...bad, early: 0 }, FINE); assert.ok(cutFor.every((c) => /^xs\d for s\d/.test(c)), `${cutFor}`);
});
test('each line is cut into its parts once, however often the page looks', () => {
  const st = store(...Array.from({ length: 12 }, (_, g) => chatter(2, 4, 330, g + 1).map((m) => ({ ...m, id: g + m.id, from: { soulId: g + m.from.soulId, name: 'n' }, heardBy: [`${g}s0`, `${g}s1`] }))).flat().sort((p, q) => p.tick - q.tick));
  const held = st.reduce((n, t) => n + t.lines.length, 0); assert.ok(held > 800, `${held} lines held`);
  const where = places(Object.fromEntries(Array.from({ length: 12 }, (_, g) => [[`${g}s0`, at(g * 20)], [`${g}s1`, at(g * 20 + 1)]]).flat() as [string, Place][])), on = new SubtitleStage(), cuts = new Map<string, number>(); let n = 0;
  const cut = (l: Spoken) => { n++; cuts.set(l.key, (cuts.get(l.key) ?? 0) + 1); return cutLine(l.text); };
  show(st, where, 300, on, { cut }); assert.ok(n < 200, `the first look cuts ${n} of ${held}: only what can still stand`); n = 0;
  for (let t = 300.25; t < 325; t += 0.25) show(st, where, t, on, { cut });
  assert.ok(n < 120, `${n} in 100 looks`); assert.ok([...cuts.values()].every((c) => c === 1));
});
test('looking back at another moment works it out anew; the clock’s own unevenness does not', () => {
  const t = store(say('kit', 10, 'Off we go, up to the highway!'), say('ada', 30, 'The bread is ready.')), here = places({ ...CAR, ...PAIRS }), on = new SubtitleStage(), past = (s: number) => who(show(t, here, s, on, {}, true));
  assert.deepEqual([past(11), past(31), past(11)], [['kit'], ['ada'], ['kit']]);
  assert.deepEqual([11.5, 11.25, 11.75].map(past), [['kit'], ['kit'], ['kit']]);
});
test('nothing drawn for a while (Off and on again, a view that loads): the line that still stands is back, though its speaker’s place comes a moment later', () => {
  for (const past of [true, false]) {
    const t = store(say('kit', 10, 'Off we go, up to the highway!')), on = new SubtitleStage(), look = (clock: number, where = places(CAR), now = 11_000) => who(on.at({ threads: t, places: where, now, clock, tickMs: TICK, past }));
    assert.deepEqual(look(0), ['kit']); on.hide(); on.hide();
    assert.deepEqual([look(60_000, new Map()), look(60_250, new Map()), look(60_500)], [null, null, ['kit']]);
    on.hide(); assert.deepEqual([look(70_000, new Map()), look(71_000, new Map()), look(71_250)], [null, null, null], 'not for ever');
    on.hide(); assert.equal(look(80_000, places(CAR), 30_000), null, 'its time is over');
  }
});
test('a screen turned round: a line that stands is cut anew for it, and keeps its times', () => {
  const t = store(say('kit', 10, LONG)), on = new SubtitleStage(), a = show(t, places(CAR), 11, on)!.up[0], narrow = (l: Spoken) => cutLine(l.text, (p) => textWidth(p) <= 30), b = show(t, places(CAR), 11.25, on, { cut: narrow })!.up[0];
  assert.deepEqual([b.from, b.until], [a.from, a.until]); assert.ok(textWidth(a.text) > 30 && textWidth(b.text) <= 30);
});

/* who may read a line */
test('a private turn: its words only where a bubble has them now, never when looking back, never from a replay', () => {
  const here = places(CAR);
  assert.deepEqual(show(store(...sealed(null)), here, 11)!.up.map((u) => [u.text, u.private]), [['…', true]], 'to others: that somebody speaks, as the bubble');
  assert.deepEqual(show(store(...sealed('Meet me at nine.')), here, 11)!.up.map((u) => [u.text, u.private]), [['Meet me at nine.', true]], 'to a member, whom the world sent the words');
  assert.equal(show(store(...sealed('Meet me at nine.')), here, 11, undefined, {}, true), null, 'no bubble shows it in the past');
  assert.equal(show(store(...sealed('Meet me at nine.', { replay: true })), here, 11), null);
});
test('a private talk shows nothing of anybody outside the picture: no name, no dots, no arrow; and no line that has gone comes back', () => {
  for (const [text, followed] of [[null, null], [null, 'oona'], [null, 'kit'], ['Meet me at nine.', 'oona']] as const) {
    const t = store(...sealed(text)), far = places({ oona: at(0), kit: at(300, { seen: false, out: true, near: false }) }), beside = places({ oona: at(0), kit: at(3, { seen: false, out: true }) });
    for (const where of [far, beside]) { const s = show(t, where, 11, undefined, { followed }); assert.deepEqual([s?.up ?? [], s?.speakers ?? []], [[], []], `${text}, followed ${followed}`); }
    const on = new SubtitleStage(); assert.deepEqual(who(show(t, places(CAR), 10.5, on, { followed })), ['kit']);
    assert.deepEqual(show(t, beside, 11, on, { followed })?.up ?? [], [], 'at once'); assert.deepEqual(show(t, places(CAR), 11.5, on, { followed })?.up ?? [], []);
  }
});
test('the arrow of a line that stands does not flicker: it changes once the speaker has been elsewhere for a while', () => {
  let a = arrowStands(undefined, 'right', 0); for (const t of [500, 1000, 1500, 2000]) { a = arrowStands(a, t % 1000 ? null : 'right', t); assert.equal(a.shown, 'right'); }
  a = arrowStands(a, null, 2500); assert.equal(a.shown, 'right'); assert.equal(arrowStands(a, null, 2500 + ARROW_MS).shown, null);
});
test('an arrow only for a speaker as near as a bubble is drawn', () => {
  const away = { seen: false, out: true, side: -1 as const }; assert.equal(arrowOf(at(10, away)), 'left'); assert.equal(arrowOf(at(60, { ...away, near: false })), null);
});
test('another person at the page: no private line from before, public ones go on', () => {
  const t = [...sealed('Meet me at nine.'), say('bram', 10.5, 'Off we go!')], on = new SubtitleStage(), alone = places({ kit: at(0) });
  assert.deepEqual(who(show(store(...sealed('Meet me at nine.')), alone, 10.5, on)), ['kit']); on.forget(store(...sealed('Meet me at nine.'))); assert.deepEqual(show(store(...t), alone, 10.75, on)?.up ?? [], []);
  assert.deepEqual(who(show(store(...t), places({ kit: at(0), bram: at(9) }), 11, on)), ['bram']);
});
test('a private line that this screen has not shown yet is closed too when another person comes, or another world; a later one is not', () => {
  const old = sealed('Meet me at nine.'), on = new SubtitleStage(); on.forget(store(...old));
  assert.deepEqual(show(store(...old), places(CAR), 10.5, on)?.up ?? [], []);
  const next = [{ type: 'edge', kind: 'conversation.turn', conversation: 'c1', turn: { seq: 2, from: { soulId: 'oona', name: 'oona' }, text: 'I will be there.' }, tick: sec(12), at: 12_000 }];
  assert.deepEqual(show(store(...old, ...next), places(CAR), 12.5, on)?.up.map((u) => u.whole), ['I will be there.']);
});
test('words over the heads stand above the Build tray: one over the other, and those beside or above it stay where they are', () => {
  const bar = { left: 212, right: 632, top: 159, bottom: 382 }, box = (left: number, bottom: number) => ({ left, right: left + 240, top: bottom - 36, bottom });
  const words = [box(333, 169), box(263, 161), box(640, 200)], by = liftOver(bar, words);
  assert.deepEqual(by, [13, 44, 0]); assert.deepEqual(liftOver(undefined, words), [0, 31, 0], 'no bar: only clear of each other');
  assert.deepEqual(liftOver(bar, [box(333, 300)]), [144], 'a head behind the tray: its words are read above it');
  assert.deepEqual(liftOver(bar, [box(333, 169), box(300, 150)]), [13, 33], 'words that stood free above the tray make room: the lowest stays lowest');
  assert.deepEqual(liftOver(bar, words, 90), [13, 0, 0], 'nor over the buttons at the top: without room they stay');
  const said = (...since: number[]) => words.map((w, i) => ({ ...w, since: since[i] }));
  assert.deepEqual(liftOver(bar, said(1, 2, 3), 90), [0, 5, 0], 'room for one: the newest goes up');
  assert.deepEqual(liftOver(bar, said(2, 1, 3), 90), [13, 0, 0]); assert.deepEqual(liftOver(bar, said(1, 2, 3)), [13, 44, 0], 'room for both: as they stood');
});
const said = (left: number, bottom: number, since = 0, was = 0) => ({ left, right: left + 130, top: bottom - 29, bottom, since, was });
const tray = { left: 212, right: 632, top: 159, bottom: 382 };
test('words of Souls who stand close together: the lowest stays on its head, the others go up until they are free', () => {
  assert.deepEqual(liftOver(undefined, [said(100, 300), said(160, 290)]), [0, 22]);
  assert.deepEqual(liftOver(undefined, [said(100, 300), said(160, 290), said(120, 310), said(190, 305)]), [54, 76, 0, 27]);
  assert.deepEqual(liftOver(undefined, [said(100, 300)]), [0]); assert.deepEqual(liftOver(undefined, [said(100, 300), said(300, 290)]), [0, 0], 'beside each other');
  assert.deepEqual(liftOver(undefined, [said(100, 300), said(225, 290)]), [0, 0], 'a few pixels are no overlap');
  assert.deepEqual(liftOver(undefined, [said(100, 300, 1), said(110, 301, 2), said(120, 302, 3), said(130, 303, 4)], 0, 66), [0, 0, 31, 0], 'a pile no higher than told: the older stay where they are');
  assert.deepEqual(liftOver(Object.create(tray), [said(300, 370)]), [214], 'a box as the browser gives it: its sides are not its own properties');
  assert.deepEqual([634, 636, 636, 641].map((left, i) => liftOver(tray, [said(left, 370, 0, [214, 214, 0, 214][i])])[0]), [214, 214, 0, 0], 'at the side of the tray who is over it stays over it for a few pixels more');
  assert.deepEqual(liftOver(tray, [said(300, 370)], 0, 130), [214], 'the height of the pile counts from the tray, however far behind it the head is');
  assert.deepEqual(liftOver(undefined, [said(100, 60), said(110, 59)], 50), [0, 0], 'not over the buttons at the top');
});
test('words over the heads are calm: two heads that cross do not make their lines change places back and forth', () => {
  let was = [0, 0]; const up: string[] = [];
  // side by side one passes the other, in height as well, and every picture both bob by 3 px
  for (let k = 0; k <= 80; k++) { const bob = k % 2 * 3; was = liftOver(undefined, [said(100 + k * 4, 300 + (k % 7 - 3) * 2 + bob, 0, was[0]), said(420 - k * 4, 300 - (k % 5 - 2) * 2 - bob, 0, was[1])]);
    const now = was.map((d) => d > 0 ? 'up' : 'on').join(' '); if (up.at(-1) !== now) up.push(now); assert.ok(was.some((d) => !d), 'one is on its head'); }
  assert.equal(up.length, 2, up.join(', ')); assert.equal(up[0], 'on on');
  assert.deepEqual(liftOver(undefined, [said(100, 300), said(160, 293, 0, 22)]), [0, 22], 'its head moved a little: the line keeps its height');
  assert.deepEqual(liftOver(undefined, [said(100, 300), said(300, 290, 0, 22)]), [0, 22], 'its head is free again: the line stays where it is until it ends');
  assert.deepEqual([140, 160].map((was) => liftOver(undefined, [said(100, 300), said(300, 290, 0, was)])[1]), [140, 0], 'unless it would hang far above its head');
  assert.deepEqual(liftOver(undefined, [said(100, 300), said(300, 290, 0, 22), said(310, 266)]), [0, 22, 30], 'and a new one goes over it');
  assert.deepEqual(liftOver(undefined, [said(300, 390, 0, 214)]), [0], 'but none hangs far above a free head');
  const over = { left: 300, right: 430, top: 296, bottom: 325, since: 2 };
  assert.deepEqual([130, 110].map((tall) => liftOver(undefined, [said(300, 390, 1, 60), over], 0, tall)), [[60, 27], [0, 0]], 'a pile over a line that hangs counts from its head');
  assert.deepEqual(liftOver(undefined, [said(100, 300), { left: 120, right: 250, top: 281, bottom: 310 }]), [0, 42], 'a new line leaves those that stand where they are, though its head is lower');
  const full = { left: 300, right: 430, top: 128, bottom: 164 };
  assert.deepEqual([13, 8, 0].map((was, i) => liftOver(tray, [{ ...full, was }], [118, 124, 124][i])[0]), [13, 8, 0], 'nearly no room over the tray: who is up does not blink, a new line does not go up');
  const tall = (bottom: number, since: number, was: number) => ({ left: 300, right: 430, top: bottom - 47, bottom, since, was });
  assert.deepEqual(liftOver(tray, [tall(161, 2, 20), tall(157, 1, 66)], 56), [5, 51], 'the lower one kept high would leave no room for the other: both as low as they can');
  assert.deepEqual(liftOver(tray, [tall(161.4, 2, 0), tall(157.4, 1, 0)], 58.9), [6, 52], 'half a pixel lost by rounding costs nobody its place');
  assert.deepEqual(liftOver(tray, [said(637, 370, 2, 40), said(637, 345, 1, 0)], 50, 130), [0, 0], 'who is up beside the tray does not leap over it');
  const four = (was: number[]) => liftOver(undefined, was.map((w, i) => said(100 + i * 10, 300 + i, i + 1, w)), 0, 80); assert.deepEqual(four([0, 0, 0, 0]), [0, 0, 31, 0]); assert.deepEqual(four(four([0, 0, 0, 0])), [0, 0, 31, 0], 'a pile told once stays told');
});
test('the button of a conversation stands beside the words that went up, not over them', () => {
  const button = { left: 400, right: 438, top: 118, bottom: 156 }, line = (left: number, bottom: number) => ({ left, right: left + 130, top: bottom - 29, bottom });
  assert.equal(besideWords(button, [line(420, 154), line(350, 122), line(300, 90)]), 100, 'left of both lines at its height; the one above does not count');
  assert.equal(besideWords(button, [line(300, 90), line(460, 154)]), 0, 'it covers none: it stays'); assert.equal(besideWords(button, []), 0);
  assert.equal(besideWords(button, [line(20, 154), line(140, 154), line(270, 154), line(398, 154)]), 0, 'no room beside them: it stays');
  assert.equal(besideWords(button, [line(404, 154)], 41), 41, 'the words moved a little to the right: the button stays aside'); assert.equal(besideWords(button, [line(396, 154)], 41), 54, 'to the left: it goes with them');
  assert.equal(besideWords(button, [line(600, 154)], 41), 41, 'free again: it stays while words are raised'); assert.equal(besideWords(button, [line(600, 154)], 160), 0, 'but not far away');
  const wide = (left: number) => ({ left, right: left + 240, top: 125, bottom: 154 }); assert.deepEqual([162, 160, 158, 145].map((left, i) => besideWords(button, [wide(left)], [0, 288, 288, 288][i])), [288, 288, 288, 0], 'a line that only just touches it does not make it hop');
  assert.deepEqual([117, 118, 119, 109].map((bottom) => besideWords(button, [line(396, bottom)], 54)), [54, 54, 54, 54]); assert.deepEqual([117, 119].map((bottom) => besideWords(button, [{ ...wide(162), top: bottom - 29, bottom }], 288)), [288, 288], 'nor one that sways at its upper edge');
});
test('Off hides the lines drawn between speakers in the world as well', () => {
  const layer = new SpectatorSpeechLayer(), source = readFileSync(new URL('../src/world/LiveWorld.tsx', import.meta.url), 'utf8');
  assert.match(source, /speechLayer\.group\.visible=speechShown\.look!=='off';[^\n]*\n\s*speechLayer\.update\(/);
  layer.group.visible = false; layer.update([], 0, () => null); assert.equal(layer.group.visible, false, 'the layer leaves it so'); layer.dispose();
});
test('talk with words is shown before a private turn without, though that is nearer the middle', () => {
  const both = store(...sealed(null), say('ada', 10, 'The bread is ready.'));
  assert.deepEqual(who(show(both, places({ ...CAR, ada: at(12, { off: 0.9 }) }), 11)), ['ada']);
});
test('looking back shows a public line at the time it was said, live does not say an old one again', () => {
  const t = store(say('kit', 10, 'Off we go!', { replay: true })), here = places(CAR);
  assert.equal(show(t, here, 11), null, 'live: the bubble does not show it either');
  assert.deepEqual(who(show(t, here, 11, undefined, {}, true)), ['kit']);
  for (const s of [9.9, 14, 60]) assert.equal(show(t, here, s, undefined, {}, true), null, `${s} s`);
});

/* who speaks: the mark and the colours */
class El {
  children: El[] = []; dataset: Record<string, string> = {}; hidden = false; textContent = ''; title = ''; tabIndex = 0; offsetWidth = 0; className = ''; names = new Set<string>(); vars: Record<string, string> = {};
  style = { opacity: '', display: '', visibility: '', setProperty: (k: string, v: string) => { this.vars[k] = v; } };
  classList = { add: (n: string) => { this.names.add(n); }, remove: (...n: string[]) => { for (const x of n) this.names.delete(x); }, toggle: (n: string, on: boolean) => { if (on) this.names.add(n); else this.names.delete(n); } };
  querySelector(q: string) { const key = q.includes('dot') ? 'speakingDot' : 'speechPopup'; return this.children.find((c) => key in c.dataset) ?? null; }
  append(...c: El[]) { this.children.push(...c); } addEventListener() {} setAttribute() {}
}
test('under subtitles no bubble: a mark in the speaker’s colour over who is shown, nothing over the others; off: nothing', () => {
  const g = globalThis as { document?: unknown }, was = g.document; g.document = { createElement: () => new El() };
  try {
    let now = performance.now(); const heads = { kit: new El(), ada: new El() };
    for (const id of ['kit', 'ada']) speakNow(id, { colour: '#111111', since: now, thread: 't', text: 'Hello', key: id });
    const paint = () => { for (let pass = 0; pass < 3; pass++) { now += 200; for (const [id, el] of Object.entries(heads)) paintSpeakingDot(el as never, id, true, now, 8, true); } };
    const seen = () => Object.values(heads).map((el) => el.children.filter((c) => !c.hidden).map((c) => ('speechPopup' in c.dataset ? c.textContent : `dot ${c.vars['--thread']}`)));
    paint(); assert.deepEqual(seen(), [['Hello'], ['Hello']]);
    const v = speakingClock.version; showSpeech('subtitles', new Map([['kit', { colour: '#4cc9f0', thread: 't' }]])); assert.ok(speakingClock.version > v, 'painted in the next picture');
    paint(); assert.deepEqual(seen(), [['dot #4cc9f0'], []]);
    showSpeech('off'); paint(); assert.deepEqual(seen(), [[], []]);
    showSpeech('bubbles'); paint(); assert.deepEqual(seen(), [['Hello'], ['Hello']], 'bubbles as before');
  } finally { speakingNow.clear(); showSpeech('bubbles'); g.document = was; }
});
test('two speakers of one conversation never share a colour, among fifty Souls over many talks; nobody’s changes while it lasts', () => {
  assert.equal(new Set(COLOURS).size, 8); const rnd = rng(11), ids = Array.from({ length: 50 }, (_, i) => `soul-${i * 7919}`), page = new SoulColours();
  for (let k = 0; k < 600; k++) {
    const three = [...ids].sort(() => rnd() - 0.5).slice(0, 3), talk = `t${k}`, two = page.of(three.slice(0, 2), talk), all = page.of(three, talk), v = [...all.values()];
    assert.deepEqual([...all].slice(0, 2), [...two], 'nobody changes colour when another joins'); for (const a of v) assert.equal(v.filter((b) => alike(a, b)).length, 1, `${v}`);
    assert.deepEqual([...page.of(three.slice(1), talk)], [...all].slice(1), 'nor when one leaves'); assert.deepEqual(page.of(three, talk), all, 'nor when it comes back');
  }
  assert.equal(new Set(new SoulColours().of(ids.slice(0, 8), 't').values()).size, 8, 'eight in one conversation: all different');
});
test('on the screen a speaker keeps its colour when one with the same comes from another thread', () => {
  const a = coloursFor(['kit']), wish = () => a.get('kit')!, both = coloursFor(['oona', 'kit'], a, wish);
  assert.equal(both.get('kit'), a.get('kit')); assert.ok(!alike(both.get('oona')!, both.get('kit')!));
});
test('names and words can be read on bright snow and at night: 4.5 to 1 or more', () => {
  const css = readFileSync(new URL('../src/speech/Subtitles.css', import.meta.url), 'utf8'), [r, g, b, alpha] = css.match(/background:rgba\((\d+),(\d+),(\d+),([.\d]+)\)/)!.slice(1).map(Number);
  const lum = (c: number[]) => { const [x, y, z] = c.map((v) => (v / 255 <= 0.03928 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4)); return 0.2126 * x + 0.7152 * y + 0.0722 * z; };
  const older = css.match(/data-older\]\{color:(#\w{6})/)![1];
  for (const behind of [255, 0]) for (const c of [...COLOURS, '#ffffff', older]) {
    const ground = [r, g, b].map((v) => v * alpha + behind * (1 - alpha)), ratio = (lum([1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16))) + 0.05) / (lum(ground) + 0.05);
    assert.ok(ratio >= 4.5, `${c} on ${behind}: ${ratio.toFixed(2)}`);
  }
});
test('where a head is for the camera: in the picture, beside it, behind it', () => {
  const camera = { matrixWorldInverse: { elements: [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1] }, projectionMatrix: { elements: [1, 0, 0, 0, 0, 1.5, 0, 0, 0, 0, -1, -1, 0, 0, -0.2, 0] } };
  placeHeads([{ soulId: 'mid', point: [0, 0, -5] }, { soulId: 'right', point: [9, 0, -5] }, { soulId: 'behind', point: [-2, 0, 5] }], camera);
  const h = (id: string) => headPlaces.get(id)!;
  assert.deepEqual([h('mid').x, h('mid').ahead, h('mid').distance], [0, 5, 5]); assert.ok(h('right').x > 1); assert.ok(h('behind').ahead < 0 && h('behind').x < 0, 'behind and to the left is to the left');
  placeHeads([], camera); assert.equal(headPlaces.size, 0);
});

/* the scene Broadcast follows: one line at a time, slow enough to read (speech/scene-lines.ts) */
test('with a scene that Broadcast follows: only its people, whatever conversation they are in, seen or not; nothing outlives it, and while it is left nothing new begins', () => {
  const scene = (id: string, people: string[], leaving = false) => ({ scene: { id, leaving, has: (x: string) => people.includes(x) } }), here = places({ ...CAR, ...PAIRS }), on = new SubtitleStage();
  const t = store(say('ada', 10, 'The bread is out of the oven.'), say('kit', 10.2, 'All aboard, off we go!'), say('bram', 11, 'Ready when you are.'), say('juno', 12.5, 'Did you water the beans?'), say('oona', 15, 'Left at the sign.'), say('kit', 21, 'Here we are.'));
  const car = scene('1', ['kit', 'oona', 'bram']), at = (s: number, more: object = car) => who(show(t, here, s, on, more));
  assert.deepEqual([at(10), at(11), at(12.9), at(14), at(16.5)], [[], ['kit'], [], ['bram'], []]); assert.deepEqual(at(17.6), ['oona']);
  assert.deepEqual(at(21, scene('1', ['kit', 'oona', 'bram'], true)), []);
  assert.deepEqual(at(21.25, scene('2', ['ada', 'juno'])), [], 'what was said long before the picture came here is not shown');
});

test('where a scene has room every line is shown: one that began before the picture came, one that stands as the scene begins, an answer after a pause', () => {
  const scene = (id: string, people: string[]) => ({ scene: { id, leaving: false, has: (x: string) => people.includes(x) } }), here = places({ ...CAR, ...PAIRS });
  const t = store(say('kit', 10, 'A heron took my seat once. I rowed him over, no fare.')), late = new SubtitleStage(); show(store(), here, 16, late, scene('2', ['ada', 'juno'])); show(store(), here, 17, late, scene('2', ['ada', 'juno']));
  assert.deepEqual(who(show(t, here, 17.25, late, scene('1', ['kit', 'oona', 'bram']))), ['kit'], '7 s late');
  const on = new SubtitleStage(); show(t, here, 10, on); assert.deepEqual(who(show(t, here, 11, on)), ['kit']); const was = show(t, here, 12, on)!.up[0]!;
  const now = show(t, here, 12.25, on, scene('1', ['kit', 'oona', 'bram']))!.up[0]!; assert.deepEqual([now.key, now.from], [was.key, was.from], 'it goes on');
  assert.deepEqual(who(show(t, here, 12.5, on, scene('2', ['ada', 'juno']))), [], 'not with others on screen');
});

test('whole exchanges are left out: no answer without its question, and after it another exchange begins', () => {
  const out: Timed[] = [], last: Exchange = new Map(), says = (soul: string, s: number, text: string) => addInExchange(last, out, { ...line(soul, s, text), thread: 't' }, TICK);
  const long = 'Shall we all go down to the lake before it gets dark tonight, all of us?';
  assert.equal(says('a', 10, long), true); assert.equal(says('b', 12, 'Yes, let me fetch my coat first.'), true, 'an answer is waited for');
  assert.equal(says('c', 13, 'Which way is the lake from here?'), false); assert.equal(says('a', out.at(-1)!.until / 1000 + .5, 'Past the mill.'), false, 'there was time for it, but its question was left out');
  assert.equal(says('b', out.at(-1)!.until / 1000 + 4, 'Look, the lamps are on.'), true);
  // (however they talk, whoever answers a line left out as the first of an exchange is left out too, and nothing is far behind)
  let seed = 3; const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648; let t = 100;
  for (let i = 0; i < 300; i++) says('abcde'[Math.floor(rnd() * 5)], t += rnd() * 7, 'word '.repeat(2 + Math.floor(rnd() * 16)).trim());
  for (const x of out) assert.ok(x.from - x.line.tick * TICK <= BEHIND_MS);
});

test('no answer without its question, also where there is room for it', () => {
  const last: Exchange = new Map(), out: Timed[] = [], line = (who: string, s: number, n: number, thread: string) => addInExchange(last, out, { key: who + s, tick: s * 20, soulId: who, name: who, text: 'word '.repeat(n / 5).trim(), thread } as Spoken, 50);
  assert.deepEqual([line('a', 0, 80, 'x'), line('a', 5, 20, 'x'), line('b', 5.5, 80, 't'), line('c', 14, 30, 't')], [true, true, false, false]);
  assert.equal(line('a', 25, 30, 'x'), true);
});

test('in a followed scene, whatever they say and when: one line at a time, 12 letters a second and 2.5 s at least, a second between two, none far behind the voice; with room none is left out', () => {
  let seed = 7; const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
  for (let round = 0; round < 40; round++) {
    const out: Timed[] = [], last: Exchange = new Map(); let t = 10;
    for (let i = 0; i < 25; i++) { const l = { ...line('abcde'[Math.floor(rnd() * 5)]!, t += rnd() * 9, 'word '.repeat(1 + Math.floor(rnd() * 30)).trim()), thread: 't' + Math.floor(rnd() * 2) }, room = !out.length || l.tick * TICK - out.at(-1)!.until >= ROOM_MS, fresh = [...last.values()].every(x => l.tick * TICK - x.at >= 10_000);
      const shown = addInExchange(last, out, l, TICK); if (room && fresh) assert.ok(shown); }
    out.forEach((x, i) => { const at = x.line.tick * TICK; assert.ok(!i || x.from - out[i - 1]!.until >= REST_MS - 1e-6); assert.ok(x.from - at <= BEHIND_MS + 1e-6);
      x.parts.forEach((q, n) => assert.ok((x.parts[n + 1]?.from ?? x.until) - q.from >= Math.max(READ_MIN_MS, readMs(q.text)) - 1e-6)); });
  }
});
test('in a followed scene a private speaker outside the picture is not told of', () => {
  const on = new SubtitleStage(), scene = { scene: { id: '1', leaving: false, has: () => true } }, away = places({ kit: at(0, { seen: false }) });
  const t = store(...sealed('Meet me at nine.')); assert.deepEqual(show(t, away, 11, on, scene)?.speakers ?? [], []);
});
