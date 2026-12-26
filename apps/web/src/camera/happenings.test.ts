// #10941: one test for each way a thing ends. The events are built as the world writes them (the field numbers of the Rust code named
// at each), read by the reader the page's worker uses, and fed in half-second parts as the stream gives them.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { toldIn } from '../v2-engine/source/told-record.ts';
import { KEEP_US, PRIVATE_QUIET_US, TALK_QUIET_US, Happenings, type Happening, type PartLike } from './happenings.ts';

const S = 1_000_000, T0 = 1_798_170_000 * S, P = S / 2;
const scope = new Uint8Array(16).fill(7), id = (n: number) => [scope, n], key = (n: number) => `${'07'.repeat(16)}.${n}`;
const bytes = (s: string) => new TextEncoder().encode(s), F = (o: Record<number, unknown>) => new Map(Object.entries(o).map(([k, v]) => [Number(k), v]));
const ROOT = 0, ANN = 1, BO = 2, CY = 3, BENCH = 20, CUP = 21, ACT = 30;
/** One event: seconds, name, the node its entry is written at, its fields. */
type Ev = [at: number, name: string, node: number, fields: Record<number, unknown>];
const us = (s: number) => T0 + Math.round(s * S);

// worldd/src/answers.rs `note_with`: 1 body, 2 how, 5 deadline, 6 target, 7 mm short; written at the world's zone
const started = (at: number, body: number, to?: number): Ev => [at, 'souls:move-started', ROOT, { 1: id(body), 3: [0, 0, 0], 4: id(ROOT), 5: 0, ...(to === undefined ? {} : { 6: id(to) }) }];
const due = (at: number, body: number, by: number): Ev => [at, 'souls:act-deadline', ROOT, { 1: id(body), 3: [0, 0, 0], 4: id(ROOT), 5: us(by) }];
const arrived = (at: number, body: number, how = 'done', short = 8): Ev => [at, 'souls:move-ended', ROOT, { 1: id(body), 2: bytes(how), 3: [0, 0, 0], 4: id(ROOT), 7: short }];
// sim/src/forms/mod.rs `write_start`, `write_end`, `seat_move`: 1 run, 2 body, 3 how or the move's record; written at the thing used
const run = (at: number, r: number, body: number, thing = body): Ev => [at, 'souls:form-started', thing, { 1: r, 2: id(body) }];
const ran = (at: number, r: number, body: number, how = 'souls:done', thing = body): Ev => [at, 'souls:form-ended', thing, { 1: r, 2: id(body), 3: bytes(how) }];
// replica/src/moves.rs `MoveRecord::to_value`: 1 body, 2 name, 4 limbs, 5 target, 6 contact, 7 start, 8 phase ends, 9 {1 at, 2 how}
const move = (at: number, r: number | [Uint8Array, number], body: number, name: string, ends: number[], more: { target?: number; ended?: [number, string]; start?: number } = {}): Ev =>
  [at, 'souls:form-move', more.target ?? body, { 1: r, 2: id(body), 3: F({ 1: id(body), 2: bytes(`souls:${name}`), 3: 1, 4: [bytes('souls:hand-left')], 5: id(more.target ?? body), 6: bytes('souls:argument'), 7: us(more.start ?? at), 8: ends.map(us), ...(more.ended ? { 9: F({ 1: us(more.ended[0]), 2: bytes(more.ended[1]) }) } : {}) }) }];
// replica/src/speech.rs `Said::event`, `address`: 1 words, 2 reach, 3 hearers, 4 length, 5 said to; written by the speaker's body
const said = (at: number, body: number, length: number, to?: number): Ev => [at, 'souls:said', body, { 1: F({ 21: id(900) }), 2: 5000, 4: length * S, ...(to === undefined ? {} : { 5: id(to) }) }];
// sim/src/activity/offer.rs `offer`, `accept`, `decline`, `lapse`, `give`
const offer = (at: number, by: number, asked: number[], until: number, more: Record<number, unknown> = {}): Ev => [at, 'souls:offer', ROOT, { 1: id(ACT), 2: 'souls:handshake@ab', 3: asked.map(id), 4: us(until), 5: id(by), ...more }];

const node = (n: number, kind: string, more: object = {}) => ({ id: key(n), kind, parent: key(ROOT), slot: null, ...more });
const body = (n: number, more: object = {}) => node(n, 'souls:body@1', { soul: `soul-${n}`, ...more });
/** An activity's node (replica/src/activity.rs): field 2 its state (1 proposed, 2 started), field 4 its members. */
const crew = (members: number[], state: 1 | 2, kind = 'souls:dance@ab') => node(ACT, kind, { fields: { 2: state }, crewMembers: members.map((b) => ({ role: 'one', body: key(b), soul: `soul-${b}`, link: `l${b}`, intent: `i${b}` })) });

/** Plays events and node changes in half-second parts, as far as `until` seconds. */
function play(events: Ev[], until: number, changes: Record<number, Partial<PartLike>> = {}, h = new Happenings(), from = 0): Happenings {
  if (from === 0) h.snapshot({ nodes: [node(ROOT, 'eden:ground@1'), node(BENCH, 'core/bench@1'), body(ANN), body(BO), body(CY)], removed: [] });
  for (let t = from; t < until; t += .5) {
    const entries = events.filter(([at]) => t < at && at <= t + .5).map(([at, name, n, f]) => F({ 2: us(at), 6: id(n), 8: [F({ 1: name, 2: F(f) })] }));
    h.part({ from: us(t), to: us(t) + P, nodes: [], removed: [], ...(changes[t + .5] ?? {}), told: toldIn(entries) });
  }
  return h;
}
const only = (h: Happenings, t: number, what: Happening['what']) => { const l = h.now(us(t)).filter((x) => x.what === what); assert.ok(l.length <= 1, `${l.length} of ${what}`); return l[0]; };
const over = (h: Happenings, a: number, b: number, what: Happening['what']) => h.over(us(a), us(b)).filter((o) => o.happening.what === what).map((o) => [(o.at - T0) / S, o.how]);

test('a walk: whom it goes to and about when it arrives are known at its start, its end when the world says so', () => {
  const h = play([started(1, ANN, BO), due(1.05, ANN, 28.05)], 5); // 7 s of way, 5 s for bends, 15 s more (acts.rs `walk_span`)
  const w = only(h, 5, 'walk');
  assert.deepEqual([w.who, w.target, (w.since! - T0) / S, w.ends.sure, (w.ends.at! - T0) / S, (w.ends.by! - T0) / S], [[key(ANN)], key(BO), 1, 'guess', 8.05, 28.05]);
  assert.deepEqual(h.announced(us(5)).map((a) => [a.what, a.who, a.target]), [['reach', [key(ANN)], key(BO)]]);
  play([arrived(8.2, ANN)], 9, {}, h, 5);
  assert.deepEqual([over(h, 0, 9, 'walk'), only(h, 8.1, 'walk')?.id, only(h, 8.2, 'walk')], [[[8.2, 'done']], w.id, undefined]);
  // the picture is behind: at 7.5 s, with the part up to 9 s held, the end is known 0.7 s ahead
  assert.deepEqual(h.next(us(7.5), S).map((n) => [n.what, n.sure, (n.at - T0) / S]), [['ends', 'known', 8.2]]);
});

test('a long walk is guessed by its half again; one replaced by another, and one whose end never comes, end too', () => {
  const h = play([started(1, ANN), due(1, ANN, 46), arrived(4, ANN, 'souls:replaced'), started(4, ANN, BENCH), due(4, ANN, 34)], 40);
  assert.deepEqual(h.begun(us(0), us(40)).filter((x) => x.what === 'walk').map((x) => (x.ends.at! - T0) / S), [21, 14]);
  assert.deepEqual(over(h, 0, 40, 'walk'), [[4, 'souls:replaced'], [34, 'timed-out']]);
});

test('a gesture: its end is known exactly as it begins, and its act (whose deadline comes just before it) ends with its record', () => {
  const h = play([due(2, ANN, 12.2), run(2, 5, ANN), move(2, 5, ANN, 'wave', [2.3, 3.2], { target: BO })], 2.5);
  const m = only(h, 2.5, 'move'), a = only(h, 2.5, 'act');
  assert.deepEqual([m.name, m.target, m.ends], ['wave', key(BO), { sure: 'known', at: us(3.2), by: us(3.2) }]);
  assert.deepEqual([a.name, a.begun, a.ends], ['wave', us(2), { sure: 'open', at: null, by: us(12.2) }]);
  play([ran(3.25, 5, ANN)], 4, {}, h, 2.5);
  assert.deepEqual([over(h, 0, 4, 'move'), over(h, 0, 4, 'act')], [[[3.2, 'done']], [[3.25, 'souls:done']]]);
});

test('a gesture cut short ends when it was cut, not as planned: by its record sent again, and by its run', () => {
  const h = play([run(1, 5, ANN), move(1, 5, ANN, 'cheer', [2, 5]), move(2.4, 5, ANN, 'cheer', [2, 5], { start: 1, ended: [2.4, 'released'] })], 6);
  assert.deepEqual(over(h, 0, 6, 'move'), [[2.4, 'released']]);
  const g = play([run(1, 5, ANN), move(1, 5, ANN, 'cheer', [2, 5]), ran(3, 5, ANN, 'souls:left')], 6);
  assert.deepEqual([over(g, 0, 6, 'move'), over(g, 0, 6, 'act')], [[[3, 'souls:left']], [[3, 'souls:left']]]);
});

test('using a thing: the thing is announced from the first step, the act begins with its first move', () => {
  const ev = [run(1, 6, ANN, BENCH), move(5, 6, ANN, 'press', [5.5, 6], { target: BENCH }), ran(6.1, 6, ANN, 'souls:done', BENCH)], h = play(ev, 7);
  assert.deepEqual(h.announced(us(3)).map((a) => [a.what, a.who, a.target, a.at]), [['use', [key(ANN)], key(BENCH), us(5)]]); // the page held the part with 5 s
  assert.deepEqual([h.announced(us(5.2)), over(h, 0, 7, 'act')], [[], [[6.1, 'souls:done']]]);
});

test('a dance for a minute: its plan is the latest it can end, and its run says when it stopped', () => {
  const h = play([run(1, 7, ANN), move(1, 7, ANN, 'dance', [2, 65]), move(16, 7, ANN, 'dance', [17, 65])], 20), m = only(h, 20, 'move');
  assert.deepEqual([(m.since! - T0) / S, m.ends.sure, (m.ends.by! - T0) / S], [1, 'guess', 65], 'the record written again is the same dance');
  play([ran(31, 7, ANN, 'souls:left')], 32, {}, h, 20);
  assert.deepEqual(over(h, 0, 32, 'move'), [[31, 'souls:left']]);
});

test('sitting goes on after its glide and its run, with no end known, until the rise, which says when it stands', () => {
  const h = play([run(1, 8, ANN, BENCH), move(1, 8, ANN, 'sit', [2], { target: BENCH }), ran(2.05, 8, ANN, 'souls:done', BENCH)], 30), s = only(h, 30, 'seat');
  assert.deepEqual([s.name, s.target, s.ends], ['sit', key(BENCH), { sure: 'open', at: null, by: null }]);
  play([move(30.2, 9, ANN, 'rise', [31.1], { target: BENCH })], 30.5, {}, h, 30);
  assert.deepEqual([only(h, 30.5, 'seat')?.id, h.next(us(30.3), S).filter((n) => n.happening.what === 'seat').map((n) => (n.at - T0) / S)], [s.id, [31.1]]);
});

test('a line lasts its true length, and says whom it is said to', () => {
  const h = play([said(1, ANN, 3.5, BO)], 1.5), l = only(h, 1.5, 'line');
  assert.deepEqual([l.who, l.target, l.ends.sure, (l.ends.at! - T0) / S], [[key(ANN)], key(BO), 'known', 4.5]);
  assert.deepEqual(over(play([said(1, CY, 2)], 4), 0, 4, 'line'), [[3, 'done']]);
  assert.equal(only(play([said(1, CY, 2)], 4), 2, 'talk'), undefined, 'a line to nobody is no talk');
});

test('a public talk is over eight seconds after its last line ends', () => {
  const h = play([said(1, ANN, 3, BO), said(10, BO, 2, ANN), said(14, CY, 2, BO)], 30), t = only(h, 13, 'talk');
  assert.equal(TALK_QUIET_US, 8 * S);
  assert.deepEqual([t.who, over(h, 0, 30, 'talk')], [[key(ANN), key(BO), key(CY)], [[24, 'quiet']]]);
});

test('a public talk is over when one of two walks off, not when one comes nearer; three talk on', () => {
  assert.deepEqual(over(play([said(1, ANN, 3, BO), started(5, BO, BENCH)], 8), 0, 8, 'talk'), [[5, 'walked-off']]);
  assert.deepEqual(over(play([said(1, ANN, 3, BO), started(5, BO, ANN)], 8), 0, 8, 'talk'), []);
  const h = play([said(1, ANN, 3, BO), said(4, CY, 1, ANN), started(6, BO, BENCH)], 8);
  assert.deepEqual([only(h, 8, 'talk').who, over(h, 0, 8, 'talk')], [[key(ANN), key(CY)], []]);
});

test('a private talk: who and since when, no line, no length, no guess of its end', () => {
  // sim/src/speech/mod.rs `private_record`: 1 the activity, 3 its members; no length on purpose
  const turn = (at: number, b: number): Ev => [at, 'souls:said-privately', b, { 1: id(ACT), 3: [id(ANN), id(BO)] }];
  const h = play([turn(1, ANN), turn(9, BO)], 10), t = only(h, 10, 'talk');
  assert.deepEqual({ ...t, id: '' }, { id: '', what: 'talk', name: null, who: [key(BO), key(ANN)], target: null, since: us(1), begun: us(1), ends: { sure: 'open', at: null, by: us(9) + PRIVATE_QUIET_US }, ended: null, private: true });
  assert.deepEqual([only(h, 10, 'line'), h.next(us(10), 100 * S)], [undefined, []]);
  // sim/src/activity/mod.rs `ENDED`: 1 the activity, 2 why, at a member's body
  play([[12, 'souls:activity-ended', ANN, { 1: id(ACT), 2: 'souls:thing-gone' }]], 13, {}, h, 10);
  assert.deepEqual(over(h, 0, 13, 'talk'), [[12, 'souls:thing-gone']]);
});

test('an offer: those asked are announced; it ends accepted, declined or lapsed, or by its own time', () => {
  const ask = offer(1, ANN, [BO], 21), h = play([ask], 3);
  assert.deepEqual(h.announced(us(3)).map((a) => [a.what, a.who, a.of.name, a.of.who, (a.of.ends.by! - T0) / S]), [['offer', [key(BO)], 'handshake', [key(ANN)], 21]]);
  assert.deepEqual(over(play([ask, [4, 'souls:activity-joined', ACT, { 1: id(ACT) }]], 5), 0, 5, 'offer'), [[4, 'accepted']]);
  assert.deepEqual(over(play([ask, [4, 'souls:offer-declined', ACT, { 1: id(ACT), 2: id(ANN), 3: [id(BO)] }]], 5), 0, 5, 'offer'), [[4, 'declined']]);
  assert.deepEqual(over(play([ask, [21, 'souls:offer-lapsed', ACT, { 1: id(ACT), 2: id(ANN), 3: [id(BO)] }]], 22), 0, 22, 'offer'), [[21, 'lapsed']]);
  assert.deepEqual(over(play([ask], 22), 0, 22, 'offer'), [[21, 'lapsed']]);
});

test("a group's offer stays open for the rest as each accept says, and closes with the last", () => {
  const ask = offer(1, ANN, [BO, CY], 21, { 7: 20 * S, 8: us(101) }), h = play([ask, [4, 'souls:activity-joined', ACT, { 1: id(ACT), 2: us(24) }]], 5, { 1: { nodes: [crew([ANN], 1)] }, 4: { nodes: [crew([ANN, BO], 1)] } });
  assert.deepEqual(h.announced(us(5)).map((a) => [a.what, a.who, (a.of.ends.by! - T0) / S]), [['offer', [key(CY)], 24]]);
  play([[6, 'souls:activity-joined', ACT, { 1: id(ACT) }]], 7, { 6: { nodes: [crew([ANN, BO, CY], 1)] } }, h, 5);
  assert.deepEqual([over(h, 0, 7, 'offer'), only(h, 7, 'activity').who.length], [[[6, 'accepted']], 3]);
});

test('a thing given: the offer names it, the give is one moment with its two bodies', () => {
  const h = play([offer(1, ANN, [BO], 21, { 6: id(CUP) }), [5, 'souls:given', ROOT, { 1: id(ACT), 2: id(CUP), 3: id(ANN), 4: id(BO) }]], 6);
  assert.deepEqual([over(h, 0, 6, 'offer'), over(h, 0, 6, 'give')], [[[5, 'accepted']], [[5, 'done']]]);
  const [g] = h.begun(us(4), us(6)); assert.deepEqual([g.what, g.who, g.target], ['give', [key(ANN), key(BO)], key(CUP)]);
});

test('a joint activity: proposed, joined by one still on the way, started, left one by one, over with the last', () => {
  const at = (t: number, name: string, n = ACT): Ev => [t, `souls:activity-${name}`, n, {}]; // mod.rs `write`: no fields; proposed is written at its place
  const h = play([at(1, 'proposed', ROOT), at(1.2, 'joined'), at(3, 'joined'), started(3.2, BO), due(3.2, BO, 26.2), at(8, 'started')], 10,
    { 1: { nodes: [crew([], 1)] }, 1.5: { nodes: [crew([ANN], 1)] }, 3: { nodes: [crew([ANN, BO], 1)] }, 8: { nodes: [crew([ANN, BO], 2)] } });
  const a = only(h, 10, 'activity');
  assert.deepEqual([a.name, a.who, (a.since! - T0) / S, (a.begun! - T0) / S, a.ends.sure], ['dance', [key(ANN), key(BO)], 1, 8, 'open']);
  assert.deepEqual(h.announced(us(5)).map((x) => [x.what, x.who, x.target, (x.at! - T0) / S]), [['join', [key(BO)], key(ACT), 6.2]]);
  play([at(40.2, 'left'), at(41.3, 'left')], 42, { 40.5: { nodes: [crew([ANN], 2)] }, 41.5: { removed: [key(ACT)] } }, h, 10);
  assert.deepEqual([over(h, 10, 41, 'activity'), over(h, 10, 42, 'activity')], [[], [[41.3, 'souls:left']]]);
});

test('an activity that ends by itself says why: its thing went, nobody started it in time', () => {
  const shown = { 1: { nodes: [crew([ANN, BO], 2)] } };
  // mod.rs `ENDED` {1 activity, 2 why} at the activity and at each body; `EXPIRED` {1 activity}
  assert.deepEqual(over(play([[5, 'souls:activity-ended', ANN, { 1: id(ACT), 2: 'souls:thing-gone' }]], 6, shown), 0, 6, 'activity'), [[5, 'souls:thing-gone']]);
  assert.deepEqual(over(play([[5, 'souls:activity-expired', ACT, { 1: id(ACT) }]], 6, shown), 0, 6, 'activity'), [[5, 'souls:activity-expired']]);
});

test('one who goes from the world ends all it did', () => {
  const h = play([started(1, ANN, BO), said(1, ANN, 3, BO), offer(1, ANN, [CY], 21)], 4, { 2: { removed: [key(ANN)] } });
  assert.deepEqual([h.now(us(3)), h.over(us(0), us(4)).map((o) => [o.happening.what, o.how])], [[], [['walk', 'gone'], ['line', 'gone'], ['talk', 'gone'], ['offer', 'gone']]]);
});

test('a page that opens in the middle knows who uses what and who is together, since before it looked', () => {
  const h = new Happenings(); h.snapshot({ nodes: [body(ANN, { links: [['souls:reserves', key(BENCH)]] }), crew([ANN, BO], 2)], removed: [] });
  assert.deepEqual(h.now(us(0)).map((x) => [x.what, x.who, x.target, x.since]), [['activity', [key(ANN), key(BO)], key(ROOT), null], ['act', [key(ANN)], key(BENCH), null]]);
  play([ran(3, 5, ANN, 'souls:left', BENCH)], 4, {}, h, .5);
  assert.deepEqual(over(h, 0, 4, 'act'), [[3, 'souls:left']]);
});

test('the whole picture shown again keeps what it still shows, and ends the walks it passed over', () => {
  const h = play([started(1, ANN, BO), run(1, 5, BO, BENCH), run(1, 6, CY, CUP)], 3, { 1: { nodes: [crew([BO, CY], 2)] } });
  h.snapshot({ nodes: [body(ANN), body(BO, { links: [['souls:reserves', key(BENCH)]] }), body(CY), crew([BO, CY], 2)], removed: [] });
  assert.deepEqual(h.now(us(3)).map((x) => [x.what, x.who.length, (x.since! - T0) / S]), [['act', 1, 1], ['activity', 2, .5]], 'an activity no public event made: since the start of its part');
});

test('an event that cannot be read says nothing, and what ended is let go after a minute', () => {
  const h = play([[1, 'souls:move-started', ROOT, {}], [1, 'souls:said', ANN, { 1: 3 }], [1, 'souls:form-move', ANN, { 1: 5, 2: id(ANN) }], [1, 'souls:effect', ANN, { 1: 5 }]], 2);
  assert.deepEqual(h.now(us(1.5)), []);
  play([said(3, ANN, 1)], 3 + KEEP_US / S, {}, h, 2); assert.equal(h.over(0, us(200)).length, 1);
  play([], 6 + KEEP_US / S, {}, h, 3 + KEEP_US / S); assert.equal(h.over(0, us(200)).length, 0);
});
