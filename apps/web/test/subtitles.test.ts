// #10938: conversation as subtitles. Which conversation is shown, how long a line stands, who may read it, and the choice.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { createDialogueStore, ingestDialogue, type DialogueThread } from '../src/dialogue-threads.ts';
import { headPlaces, paintSpeakingDot, placeHeads, showSpeech, speakingClock, speakingNow, speakNow } from '../src/dialogue-speaking.ts';
import { alike, COLOURS, SoulColours } from '../src/soul-colours.ts';
import { arrowOf, chooseConversation, CHOICE_KEY, conversationsAt, cutLine, GONE_MS, partMs, PART_MIN_MS, PART_WIDTH, PAUSE_MS, readChoice, rowsOf, showConversation, speechLook, textWidth, timeLines, upAt, voiceMs, type Place, type Shown, type Spoken } from '../src/subtitles.ts';

const TICK = 50, sec = (s: number) => Math.round(s * 1000 / TICK);
const line = (soulId: string, at: number, text: string): Spoken => ({ key: `${soulId}@${at}`, tick: sec(at), soulId, name: soulId, text });
const at = (x: number, over: Partial<Place> = {}): Place => ({ p: [x, 0, 0], seen: true, out: false, off: 0.2, side: 1, ...over });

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

/* which conversation */
const HEARS: Record<string, string[]> = { kit: ['oona', 'bram'], oona: ['kit', 'bram'], bram: ['kit', 'oona'], ada: ['basil'], basil: ['ada'], juno: ['otis'], otis: ['juno'] };
const say = (who: string, at: number, text: string, more: object = {}) => ({ type: 'edge' as const, kind: 'speech', id: `${who}${at}`, tick: sec(at), at: at * 1000, from: { soulId: who, name: who }, text, channel: { kind: 'earshot', radius: 5 }, heardBy: HEARS[who], ...more });
const store = (...m: object[]) => { const s = createDialogueStore(); ingestDialogue(s, m as never, [], 1e9); return [...s.threads.values()]; };
const CAR = { kit: at(0), oona: at(1), bram: at(2) }, PAIRS = { ada: at(12, { off: 0.7 }), basil: at(13, { off: 0.7 }), juno: at(-12, { off: 0.9 }), otis: at(-13, { off: 0.9 }) };
const places = (o: Record<string, Place>) => new Map(Object.entries(o));
const show = (threads: readonly DialogueThread[], where: Map<string, Place>, t: number, was: Shown | null = null, more: object = {}, past = false) =>
  showConversation(was, conversationsAt(threads, where, t * 1000, TICK, past), where, { now: t * 1000, clock: t * 1000, tickMs: TICK, ...more });
const who = (s: Shown | null) => s?.up.map((u) => u.soulId) ?? null;
const THREE = store(say('ada', 10, 'The bread is out of the oven.'), say('kit', 10.2, 'All aboard, off we go!'), say('juno', 10.6, 'Did you water the beans?'), say('bram', 11, 'Ready when you are.'), say('basil', 11.3, 'I will fetch the butter.'));

test('three talk in a car, two pairs near: only the car, then only whom the camera turns to', () => {
  const here = places({ ...CAR, ...PAIRS });
  assert.deepEqual(who(show(THREE, here, 12)), ['kit', 'bram']);
  const turned = places({ kit: at(0, { off: 0.9 }), oona: at(1, { off: 0.9 }), bram: at(2, { off: 0.9 }), ada: at(12, { off: 0.1 }), basil: at(13, { off: 0.1 }) });
  assert.deepEqual(who(show(THREE, turned, 12, show(THREE, here, 12))), ['ada', 'basil']);
});
test('a car that stops beside another group and drives on is its own conversation again, though the panel holds one thread', () => {
  const mixed = store(say('kit', 10, 'Morning, Ada!', { heardBy: ['oona', 'bram', 'ada'] }), say('ada', 12, 'Morning! Bread?', { heardBy: ['kit', 'basil'] }), say('basil', 40, 'They are gone.'), say('kit', 41, 'What a nice morning.'), say('oona', 42, 'Left at the sign.'));
  assert.equal(mixed.length, 1, 'one thread');
  assert.deepEqual(who(show(mixed, places({ ...CAR, ...PAIRS }), 43)), ['kit', 'oona']);
});
test('the followed Soul’s conversation comes first, even outside the picture; then that of Broadcast’s subject', () => {
  const here = places({ ...CAR, ...PAIRS, juno: at(-12, { seen: false, out: true, side: -1 }), otis: at(-13, { seen: false, out: true }) });
  assert.deepEqual(who(show(THREE, here, 12, null, { followed: 'juno' })), ['juno']);
  assert.deepEqual(who(show(THREE, here, 12, null, { subject: 'ada' })), ['ada', 'basil']);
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
test('the conversation shown stays through a pause and a moment out of sight, and gives way after', () => {
  const t = store(say('kit', 10, 'Off we go!'), say('ada', 14, 'The bread is ready.'), say('ada', 19.5, 'Shall we eat outside?')), here = places({ ...CAR, ...PAIRS });
  const first = show(t, here, 10.5); assert.deepEqual(who(first), ['kit']);
  assert.deepEqual(who(show(t, here, 14.5, first)), [], 'a pause: nothing, not the pair beside');
  assert.deepEqual(who(show(t, here, 13 + PAUSE_MS / 1000 + 2, first)), ['ada']);
  const alone = store(say('kit', 10, 'Off we go!')), gone = places({ ...PAIRS }), hidden = show(alone, gone, 10.6, first);
  assert.deepEqual(who(hidden), ['kit']);
  assert.equal(show(alone, gone, 10.5 + GONE_MS / 1000 + 0.1, hidden), null, 'the moment out of sight counts from when it was last in the picture');
});

/* who may read a line */
const sealed = (text: string | null, more: object = {}) => [{ type: 'edge', kind: 'conversation.start', conversation: 'c1', private: true, from: { soulId: 'kit', name: 'kit' }, invited: [{ soulId: 'oona', name: 'oona' }], tick: sec(9), at: 9000 },
  text === null ? { type: 'edge', kind: 'conversation.talking', conversation: 'c1', from: { soulId: 'kit', name: 'kit' }, tick: sec(10), at: 10_000, ...more }
    : { type: 'edge', kind: 'conversation.turn', conversation: 'c1', turn: { seq: 1, from: { soulId: 'kit', name: 'kit' }, text }, tick: sec(10), at: 10_000, ...more }];
test('a private turn: its words only where a bubble has them now, never when looking back, never from a replay', () => {
  const here = places(CAR);
  assert.deepEqual(show(store(...sealed(null)), here, 11)!.up.map((u) => [u.text, u.private]), [['…', true]], 'to others: that somebody speaks, as the bubble');
  assert.deepEqual(show(store(...sealed('Meet me at nine.')), here, 11)!.up.map((u) => [u.text, u.private]), [['Meet me at nine.', true]], 'to a member, whom the world sent the words');
  assert.equal(show(store(...sealed('Meet me at nine.')), here, 11, null, {}, true), null, 'no bubble shows it in the past');
  assert.equal(show(store(...sealed('Meet me at nine.', { replay: true })), here, 11), null);
});
test('talk with words is shown before a private turn without, though that is nearer the middle', () => {
  const both = store(...sealed(null), say('ada', 10, 'The bread is ready.'));
  assert.deepEqual(who(show(both, places({ ...CAR, ada: at(12, { off: 0.9 }) }), 11)), ['ada']);
});
test('looking back shows a public line at the time it was said, live does not say an old one again', () => {
  const t = store(say('kit', 10, 'Off we go!', { replay: true })), here = places(CAR);
  assert.equal(show(t, here, 11), null, 'live: the bubble does not show it either');
  assert.deepEqual(who(show(t, here, 11, null, {}, true)), ['kit']);
  for (const s of [9.9, 14, 60]) assert.equal(show(t, here, s, null, {}, true), null, `${s} s`);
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
test('a Soul has one colour on the page, and nobody it talks with has one like it', () => {
  assert.equal(new Set(COLOURS).size, 8);
  const ids = Array.from({ length: 60 }, (_, i) => `soul-${i}`);
  for (let i = 0; i + 4 <= ids.length; i += 4) {
    const page = new SoulColours(), two = page.of(ids.slice(i, i + 2)), four = page.of(ids.slice(i, i + 4));
    assert.deepEqual([...four].slice(0, 2), [...two], 'nobody changes colour when others join');
    const v = [...four.values()]; for (const a of v) assert.equal(v.filter((b) => alike(a, b)).length, 1, `${v}`);
    assert.deepEqual([...page.of([ids[i + 3], ids[i]])], [[ids[i + 3], four.get(ids[i + 3])], [ids[i], four.get(ids[i])]], 'the same in the panel, in whatever order it asks');
  }
  const crowd = new SoulColours().of(ids.slice(0, 8)); assert.equal(new Set(crowd.values()).size, 8, 'eight in one conversation: all different, as before');
});
test('names and words can be read on bright snow and at night: 4.5 to 1 or more', () => {
  const css = readFileSync(new URL('../src/Subtitles.css', import.meta.url), 'utf8'), [r, g, b, alpha] = css.match(/background:rgba\((\d+),(\d+),(\d+),([.\d]+)\)/)!.slice(1).map(Number);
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
