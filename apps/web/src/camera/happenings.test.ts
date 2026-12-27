// #10941: one test for each way a thing ends. The events are built as the world writes them (the field numbers of the Rust code named
// at each), read by the reader the page's worker uses, and fed in half-second parts as the stream gives them.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { toldIn, ToldRows } from '../v2-engine/source/told-record.ts';
import { KEEP_US, TALK_QUIET_US, Happenings, type Happening, type PartLike } from './happenings.ts';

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

/** What the page's worker keeps of a stream: one for each `Happenings`. */
const keeps = new WeakMap<Happenings, { rows: ToldRows; kinds: Map<string, string> }>();
/** Plays events and node changes in half-second parts, as far as `until` seconds. */
function play(events: Ev[], until: number, changes: Record<number, Partial<PartLike>> = {}, h = new Happenings(), from = 0): Happenings {
  if (from === 0) h.snapshot({ nodes: [node(ROOT, 'eden:ground@1'), node(BENCH, 'core/bench@1'), body(ANN), body(BO), body(CY)], removed: [] });
  const keep = keeps.get(h) ?? { rows: new ToldRows(), kinds: new Map<string, string>() }; keeps.set(h, keep);
  for (let t = from; t < until; t += .5) {
    const entries = events.filter(([at]) => t < at && at <= t + .5).map(([at, name, n, f]) => F({ 2: us(at), 6: id(n), 8: [F({ 1: name, 2: F(f) })] }));
    const part = { from: us(t), to: us(t) + P, nodes: [], removed: [], ...(changes[t + .5] ?? {}) };
    h.part({ ...part, told: toldIn(entries, keep.rows, part.nodes, (n) => keep.kinds.get(n), part.to) });
    for (const n of part.nodes) keep.kinds.set(n.id, n.kind);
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

test('a sit cut short before it touches the seat leaves no seat open; cut after that, the body sits', () => {
  // sim/src/slots/mod.rs `cancelled`: before contact (the end of the first phase, moves/sit.diag) the seat is given back, after it the body is left seated
  const sit = (cut: number, how: 'record' | 'run') => play([run(1, 8, ANN, BENCH), move(1, 8, ANN, 'sit', [1.6, 2], { target: BENCH }),
    how === 'run' ? ran(cut, 8, ANN, 'souls:left', BENCH) : move(cut, 8, ANN, 'sit', [1.6, 2], { target: BENCH, start: 1, ended: [cut, 'form-ended'] })], 5);
  for (const how of ['record', 'run'] as const) {
    assert.deepEqual([only(sit(1.4, how), 5, 'seat'), over(sit(1.4, how), 0, 5, 'seat')], [undefined, [[1.4, how === 'run' ? 'souls:left' : 'form-ended']]]);
    assert.equal(only(sit(1.8, how), 5, 'seat').target, key(BENCH));
  }
  // moving over to another seat, cut: it sits where it sat; a rise cut before it is on its feet: it sits still
  const h = play([move(1, 8, ANN, 'sit', [1.6, 2], { target: BENCH }), move(4, 9, ANN, 'sit', [4.6, 5], { target: CUP }), ran(4.3, 9, ANN, 'souls:left', CUP)], 5);
  assert.equal(only(h, 5, 'seat').target, key(BENCH));
  play([move(6, 10, ANN, 'rise', [6.5, 6.8], { target: BENCH }), move(6.2, 10, ANN, 'rise', [6.5, 6.8], { target: BENCH, start: 6, ended: [6.2, 'form-ended'] })], 8, {}, h, 5);
  assert.equal(only(h, 8, 'seat').target, key(BENCH));
});

test('one who walks sits nowhere: a walk that cuts its rise short closes the seat, and so does one that cuts a sit that had touched it', () => {
  // sim/src/slots/mod.rs `give_way`: the walk has claimed its legs, so the body is put on the floor and the seat is free; the cut move is written again
  const sat = move(1, 8, ANN, 'sit', [1.6, 2], { target: BENCH }), walk = (at: number) => [started(at, ANN, CUP), due(at + .05, ANN, at + 27)];
  const cut = (at: number, name: string, start: number, ends: number[]) => move(at, 9, ANN, name, ends, { target: BENCH, start, ended: [at, 'cancelled'] });
  // the record before the walk's start, after it, and in the next part, after the walk's deadline
  for (const [t, name, start, ends, before] of [[10.2, 'rise', 10, [10.5, 10.8], [sat, move(10, 9, ANN, 'rise', [10.5, 10.8], { target: BENCH })]], [1.8, 'sit', 1, [1.6, 2], [sat]]] as const)
    for (const events of [[cut(t, name, start, [...ends]), ...walk(t)], [...walk(t), cut(t + .01, name, start, [...ends])], [...walk(t), cut(t + .4, name, start, [...ends])]]) {
      const h = play([...before, ...events], 20);
      assert.deepEqual([only(h, 20, 'seat'), over(h, 0, 20, 'seat')], [undefined, [[t, 'walked-off']]], `${name} cut`);
    }
  // a walk over before its deadline was told (one step, or stopped at once) had begun all the same
  assert.deepEqual(over(play([sat, started(5, ANN, CUP), arrived(5.04, ANN)], 20), 0, 20, 'seat'), [[5, 'walked-off']]);
  // a walk that began before the sit, to the seat, leaves it alone
  assert.equal(only(play([...walk(.2), arrived(.9, ANN), sat], 5), 5, 'seat').target, key(BENCH));
});

test('a seat whose thing is taken away is over then: the world writes no rise for it', () => {
  const h = play([move(1, 8, ANN, 'sit', [1.6, 2], { target: BENCH }), move(1, 9, BO, 'lie', [1.9, 2.5], { target: CUP })], 5, { 4: { removed: [key(BENCH)] } });
  assert.deepEqual([over(h, 0, 5, 'seat'), h.now(us(5)).map((x) => [x.what, x.who])], [[[4, 'thing-gone']], [['seat', [key(BO)]]]]);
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

test('lines that name nobody are a talk once somebody they reached answers and is heard; to be reached is not to talk', () => {
  const reach = (near: Record<number, number[]>) => new Happenings((b) => (near[Number(b.split('.')[1])] ?? []).map(key)), all = { [ANN]: [BO, CY], [BO]: [ANN, CY], [CY]: [ANN, BO, BENCH] };
  // Ann speaks, Bo answers, Cy only hears; it is over like any talk
  const h = play([said(1, ANN, 2), said(5, BO, 2), said(9, ANN, 1)], 30, {}, reach(all));
  assert.deepEqual([only(h, 4, 'talk'), only(h, 9.5, 'talk').who, over(h, 0, 30, 'talk')], [undefined, [key(ANN), key(BO)], [[18, 'quiet']]]);
  assert.deepEqual(h.begun(us(4), us(6)).map((x) => [x.what, x.since]), [['line', us(5)], ['talk', us(5)]], 'it begins with the answer, so it is told ahead like all else');
  // a third who answers comes into the same talk, one who names somebody else begins another
  assert.deepEqual(only(play([said(1, ANN, 2), said(5, BO, 2), said(8, CY, 2)], 11, {}, reach(all)), 11, 'talk').who, [key(ANN), key(BO), key(CY)]);
  const two = play([said(1, ANN, 2, BO), said(4, CY, 2, BENCH)], 5, {}, reach(all));
  assert.deepEqual(two.now(us(5)).filter((x) => x.what === 'talk').map((x) => x.who), [[key(ANN), key(BO)], [key(CY), key(BENCH)]]);
  // no talk: nobody answers; the answer comes too late; out of reach; only one hears the other
  for (const [events, near] of [[[said(1, ANN, 2), said(5, ANN, 2)], all], [[said(1, ANN, 2), said(12, BO, 2)], all], [[said(1, ANN, 2), said(5, BO, 2)], {}], [[said(1, ANN, 2), said(5, BO, 2)], { [ANN]: [BO] }]] as const)
    assert.deepEqual(over(play([...events], 30, {}, reach(near as never)), 0, 30, 'talk'), []);
  // a line that names somebody is answered by that one alone: Cy, who speaks to nobody a little later, is not in their talk
  assert.deepEqual(only(play([said(1, ANN, 2, BO), said(6, CY, 2)], 7, {}, reach(all)), 7, 'talk').who, [key(ANN), key(BO)]);
  assert.deepEqual(only(play([said(1, ANN, 2, BO), said(4, BO, 1), said(6, CY, 2)], 7, {}, reach(all)), 7, 'talk').who, [key(ANN), key(BO), key(CY)], 'but Bo had named nobody');
  // one named too far off to hear it is spoken to in vain, now and when somebody near speaks next; the line goes on with its speaker's talk
  const far = { [ANN]: [BO], [BO]: [ANN] }, vain = play([said(1, ANN, 2, CY), said(5, BO, 2)], 6, {}, reach(far));
  assert.deepEqual([only(vain, 2, 'line').target, only(vain, 2, 'talk'), only(vain, 6, 'talk')], [key(CY), undefined, undefined]);
  const on = play([said(1, ANN, 2, BO), said(5, ANN, 2, CY)], 30, {}, reach(far));
  assert.deepEqual([only(on, 6, 'talk').who, over(on, 0, 30, 'talk')], [[key(ANN), key(BO)], [[15, 'quiet']]]);
  // hearers the world did write down are those
  const wrote = (at: number, b: number, to: number): Ev => { const [t, name, n, f] = said(at, b, 2); return [t, name, n, { ...f, 3: [id(to)] }]; };
  assert.deepEqual(only(play([wrote(1, ANN, BO), wrote(5, BO, ANN)], 6), 6, 'talk').who, [key(ANN), key(BO)]);
});

test('a public talk is over when one of two walks off, not when one comes nearer; three talk on', () => {
  // (the world writes a walk's deadline a tick after its start: from it the page knows that there is a way to go)
  const off = (at: number, to: number) => [started(at, BO, to), due(at + .05, BO, at + 27)];
  assert.deepEqual(over(play([said(1, ANN, 3, BO), ...off(5, BENCH)], 8), 0, 8, 'talk'), [[5, 'walked-off']]);
  assert.deepEqual(over(play([said(1, ANN, 3, BO), ...off(5, ANN)], 8), 0, 8, 'talk'), []);
  const h = play([said(1, ANN, 3, BO), said(4, CY, 1, ANN), ...off(6, BENCH)], 8);
  assert.deepEqual([only(h, 8, 'talk').who, over(h, 0, 8, 'talk')], [[key(ANN), key(CY)], []]);
});

test('sitting down, lying down or getting up in a talk of two does not end it, though the world writes a move for each', () => {
  // worldd/src/answers.rs `answer_started`: a sit, a lie and a rise write `move-started` too, and a deadline of one step
  for (const name of ['sit', 'lie', 'rise']) {
    const h = play([said(1, ANN, 3, BO), started(5, BO), due(5, BO, 21.4), move(5, 8, BO, name, [5.6, 6], { target: BENCH }), arrived(6, BO)], 8);
    assert.deepEqual([over(h, 0, 8, 'talk'), only(h, 8, 'talk').who.length, only(h, 8, 'walk')], [[], 2, undefined], name);
  }
});

test('a private talk: its single turns and among whom; not when it began or ended, though its node says who is in it', () => {
  // sim/src/speech/mod.rs `private_record`: 1 the activity, 3 its members; no length on purpose
  const turn = (at: number, b: number): Ev => [at, 'souls:said-privately', b, { 1: id(ACT), 3: [id(ANN), id(BO)] }];
  const talk = (members: number[], state: 1 | 2) => ({ nodes: [crew(members, state, 'souls:conversation@12')] }), at = (t: number, name: string, n = ACT): Ev => [t, `souls:activity-${name}`, n, {}];
  const asks: Ev = [1, 'souls:offer', ROOT, { ...offer(1, ANN, [BO], 61)[3], 2: 'souls:conversation@12' }];
  const h = play([asks, at(1, 'proposed', ROOT), [2, 'souls:activity-joined', ACT, { 1: id(ACT) }], at(2.5, 'started'), turn(3, ANN), turn(9, BO), at(12, 'left')], 14,
    { 1: talk([ANN], 1), 2: talk([ANN, BO], 1), 2.5: talk([ANN, BO], 2), 12: talk([ANN], 2), 13: { removed: [key(ACT)] } });
  assert.deepEqual(h.begun(us(0), us(14)).map((x) => ({ ...x, id: '' })), [[3, ANN, BO], [9, BO, ANN]].map(([t, a, b]) => (
    { id: '', what: 'turn', name: null, who: [key(a), key(b)], target: null, since: us(t), begun: us(t), ends: { sure: 'known', at: us(t), by: us(t) }, ended: null })));
  assert.deepEqual([h.now(us(5)), h.announced(us(1.5)), h.next(us(1), 100 * S).map((n) => n.happening.what)], [[], [], ['turn', 'turn', 'turn', 'turn']]);
  const s = new Happenings(); s.snapshot({ nodes: [body(ANN), body(BO), crew([ANN, BO], 2, 'souls:conversation@12')], removed: [] });
  assert.deepEqual(s.now(us(0)), []);
});

test('an offer: those asked are announced; then it is over, and not why: taken, declined, never answered', () => {
  const ask = offer(1, ANN, [BO], 21), h = play([ask], 3);
  assert.deepEqual(h.announced(us(3)).map((a) => [a.what, a.who, a.of.name, a.of.who, a.of.ends]), [['offer', [key(BO)], 'handshake', [key(ANN)], { sure: 'open', at: null, by: null }]]);
  assert.deepEqual(over(play([ask, [4, 'souls:activity-joined', ACT, { 1: id(ACT) }]], 5), 0, 5, 'offer'), [[4, 'over']]);
  assert.deepEqual(over(play([ask, [4, 'souls:offer-declined', ACT, { 1: id(ACT), 2: id(ANN), 3: [id(BO)] }]], 5), 0, 5, 'offer'), [[4, 'over']]);
  assert.deepEqual(over(play([ask, [21, 'souls:offer-lapsed', ACT, { 1: id(ACT), 2: id(ANN), 3: [id(BO)] }]], 22), 0, 22, 'offer'), [[21, 'over']]);
  assert.deepEqual(over(play([ask], 23), 0, 23, 'offer'), [[22.5, 'over']], 'its end was in a part passed over');
  assert.deepEqual(over(play([ask], 5, { 4: { removed: [key(ANN)] } }), 0, 5, 'offer'), [[4, 'over']], 'one who asked and left');
  const two = play([offer(1, ANN, [BO, CY], 21), [4, 'souls:offer-declined', ACT, { 1: id(ACT), 3: [id(BO)] }]], 5);
  assert.deepEqual(h.announced(us(3)).length && two.announced(us(5)).map((a) => a.who), [[key(BO), key(CY)]], 'open while one may still answer, and not who said no');
});

test("a group's offer stays open for the rest after an accept, and closes with the last", () => {
  const ask = offer(1, ANN, [BO, CY], 21, { 7: 20 * S, 8: us(101) }), h = play([ask, [4, 'souls:activity-joined', ACT, { 1: id(ACT), 2: us(24) }]], 5, { 1: { nodes: [crew([ANN], 1)] }, 4: { nodes: [crew([ANN, BO], 1)] } });
  assert.deepEqual(h.announced(us(5)).map((a) => [a.what, a.who]), [['offer', [key(CY)]]]);
  play([[6, 'souls:activity-joined', ACT, { 1: id(ACT) }]], 7, { 6: { nodes: [crew([ANN, BO, CY], 1)] } }, h, 5);
  assert.deepEqual([over(h, 0, 7, 'offer'), only(h, 7, 'activity').who.length], [[[6, 'over']], 3]);
});

test('a thing given: the offer names it, the give is one moment with its two bodies', () => {
  const h = play([offer(1, ANN, [BO], 21, { 6: id(CUP) }), [5, 'souls:given', ROOT, { 1: id(ACT), 2: id(CUP), 3: id(ANN), 4: id(BO) }]], 6);
  assert.deepEqual([over(h, 0, 6, 'offer'), over(h, 0, 6, 'give')], [[[5, 'over']], [[5, 'done']]]);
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
  assert.deepEqual([h.now(us(3)), h.over(us(0), us(4)).map((o) => [o.happening.what, o.how])], [[], [['walk', 'gone'], ['line', 'gone'], ['talk', 'gone'], ['offer', 'over']]]);
});

test('a page that opens in the middle knows who uses what and who is together, since before it looked', () => {
  const h = new Happenings(); h.snapshot({ nodes: [body(ANN, { links: [['souls:reserves', key(BENCH)]] }), crew([ANN, BO], 2)], removed: [] });
  assert.deepEqual(h.now(us(0)).map((x) => [x.what, x.who, x.target, x.since]), [['activity', [key(ANN), key(BO)], key(ROOT), null], ['act', [key(ANN)], key(BENCH), null]]);
  play([ran(3, 5, ANN, 'souls:left', BENCH)], 4, {}, h, .5);
  assert.deepEqual(over(h, 0, 4, 'act'), [[3, 'souls:left']]);
});

test('#11327: an act is going on by either link to its thing, and goes on when a picture has the other one', () => {
  const at = (type: string, thing = BENCH) => ({ nodes: [body(ANN, { links: [[type, key(thing)]] })], removed: [] });
  // a page that opens while Ann only moves at the bench
  const h = new Happenings(); h.snapshot(at('souls:moves-at'));
  assert.deepEqual(h.now(us(0)).map((x) => [x.what, x.who, x.target]), [['act', [key(ANN)], key(BENCH)]]);
  // the picture again with the other link to the same bench, then with the first: one act, never ended and begun again
  const act = play([run(1, 5, ANN, BENCH)], 2, {}, h, .5), first = only(act, 2, 'act');
  for (const type of ['souls:reserves', 'souls:moves-at']) {
    act.snapshot(at(type));
    assert.equal(only(act, 2, 'act'), first, type);
    assert.deepEqual([first.since, over(act, 0, 2, 'act')], [us(1), []], type);
  }
  // at another thing, it is over
  act.snapshot(at('souls:moves-at', CUP));
  assert.deepEqual(over(act, 0, 2, 'act').map(([, how]) => how), ['unseen']);
});

test('an act the first picture shows already and the part after it tells of is one act; a new act replaces the last', () => {
  // where little happens the newest part is hours old: the first picture is the world after it, and then it is played
  const h = new Happenings(); h.snapshot({ nodes: [body(ANN, { links: [['souls:reserves', key(BENCH)]] })], removed: [] });
  play([due(1, ANN, 30), run(1, 5, ANN, BENCH)], 1.5, {}, h, .5);
  const a = only(h, 1.5, 'act');
  assert.deepEqual([a.since, a.target, a.ends.by, over(h, 0, 2, 'act')], [us(1), key(BENCH), us(30), []]);
  play([ran(3, 5, ANN, 'souls:done', BENCH)], 4, {}, h, 1.5);
  assert.deepEqual([only(h, 4, 'act'), over(h, 0, 4, 'act')], [undefined, [[3, 'souls:done']]]);
  // one whose end never came does not stay beside the next
  const g = play([run(1, 5, ANN, BENCH), run(3, 6, ANN, CUP)], 4);
  assert.deepEqual([only(g, 4, 'act').target, over(g, 0, 4, 'act')], [key(CUP), [[3, 'replaced']]]);
});

test('the whole picture shown again keeps what it still shows, and ends the walks it passed over', () => {
  const h = play([started(1, ANN, BO), run(1, 5, BO, BENCH), run(1, 6, CY, CUP)], 3, { 1: { nodes: [crew([BO, CY], 2)] } });
  h.snapshot({ nodes: [body(ANN), body(BO, { links: [['souls:reserves', key(BENCH)]] }), body(CY), crew([BO, CY], 2)], removed: [] });
  assert.deepEqual(h.now(us(3)).map((x) => [x.what, x.who.length, (x.since! - T0) / S]), [['act', 1, 1], ['activity', 2, .5]], 'an activity no public event made: since the start of its part');
});

test('the whole picture with the events of the parts it stands for: what they began goes on, what they ended is over when they say', () => {
  // the page fell behind: what these parts wrote comes with the copy they make (worker.ts `catchUp`)
  const kinds = new Map<string, string>(), told = (events: Ev[], to: number, all = true) => ({ rows: toldIn(events.map(([at, name, n, f]) => F({ 2: us(at), 6: id(n), 8: [F({ 1: name, 2: F(f) })] })), new ToldRows(), [], (n) => kinds.get(n), us(to)), to: us(to), all });
  const all = [node(ROOT, 'eden:ground@1'), node(BENCH, 'core/bench@1'), body(ANN), body(BO), body(CY)], before: Ev[] = [started(1, ANN, BO), due(1.05, ANN, 60), started(1, BO, CUP), due(1.05, BO, 60)];
  const after = [arrived(8.2, ANN), move(9, 8, ANN, 'sit', [9.6, 10], { target: BENCH }), move(12, 9, CY, 'dance', [90])], h = play(before, 3);
  h.snapshot({ nodes: all, removed: [], told: told(after, 20) });
  assert.deepEqual([h.to, over(h, 0, 20, 'walk')], [us(20), [[8.2, 'done']]]);
  assert.deepEqual(h.now(us(20)).map((x) => [x.what, x.who[0], (x.since! - T0) / S]), [['walk', key(BO), 1], ['seat', key(ANN), 9], ['move', key(CY), 12]], 'Bo walks still: no part said that he stopped');
  // the bench is not in the picture any more
  h.snapshot({ nodes: all.filter((n) => n.id !== key(BENCH)), removed: [], told: told([], 30) });
  assert.deepEqual(over(h, 0, 30, 'seat'), [[30, 'unseen']]);
  // some parts were never read: what went on before them is over, what the read ones began is not
  const g = play(before, 3);
  g.snapshot({ nodes: all, removed: [], told: told([started(15, CY, CUP), due(15.05, CY, 60)], 20, false) });
  assert.deepEqual([over(g, 0, 20, 'walk'), g.now(us(20)).map((x) => [x.what, x.who[0]])], [[[3, 'unseen'], [3, 'unseen']], [['walk', key(CY)]]]);
  // Ann sat on the bench; when the page has a picture again she sits on something else, on the bench still, or stands
  const sits = (on?: number) => { const s = play([move(1, 8, ANN, 'sit', [1.6, 2], { target: BENCH })], 3); s.snapshot({ nodes: all.map((n) => (n.id === key(ANN) && on ? { ...n, parent: key(on), slot: 0 } : n)), removed: [], told: told([], 20, false) }); return [s.now(us(20)).length, over(s, 0, 20, 'seat')]; };
  assert.deepEqual([sits(CUP), sits(BENCH), sits()], [[0, [[3, 'unseen']]], [1, []], [0, [[3, 'unseen']]]]);
  // hours in one copy: what was over long ago is not kept
  const first = new Happenings();
  first.snapshot({ nodes: all, removed: [], told: told([started(1, ANN, BO), arrived(5, ANN), said(7, BO, 2, ANN), started(3000, BO, CUP), due(3000.05, BO, 3060)], 3010) });
  assert.deepEqual([first.over(0, us(3010)).length, first.now(us(3010)).map((x) => x.what)], [0, ['walk']]);
});

test('an event that cannot be read says nothing, and what ended is let go after a minute', () => {
  const h = play([[1, 'souls:move-started', ROOT, {}], [1, 'souls:said', ANN, { 1: 3 }], [1, 'souls:form-move', ANN, { 1: 5, 2: id(ANN) }], [1, 'souls:effect', ANN, { 1: 5 }]], 2);
  assert.deepEqual(h.now(us(1.5)), []);
  play([said(3, ANN, 1)], 3 + KEEP_US / S, {}, h, 2); assert.equal(h.over(0, us(200)).length, 1);
  play([], 6 + KEEP_US / S, {}, h, 3 + KEEP_US / S); assert.equal(h.over(0, us(200)).length, 0);
});
