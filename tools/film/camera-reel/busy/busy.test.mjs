import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { REPO_ROOT } from '../../../lib/paths.mjs';
import { check, cut, plan, seconds } from './timetable.mjs';
import { corrections, poorness, factsOfEntry, happenings, counted, hearersOf, judge, kindOfScene, longestGap, whereabouts, wordOf } from './happened.mjs';
import { play, refusal } from './play.mjs';

const read = (f) => JSON.parse(readFileSync(join(import.meta.dirname, 'timetables', f), 'utf8'));
const FILES = ['a.json', 'b.json', 'unseen/c.json', 'trial.json', 'tryout.json'];

test('the timetables can be played, and A, B and C are what the plan asks for', () => {
  for (const f of FILES) assert.deepEqual(check(read(f)), [], f);
  const casts = new Set(), quiets = [], clock = (p) => p.scenes.map((s) => s.from), clocks = [];
  for (const f of FILES.slice(0, 3)) {
    const p = plan(read(f));
    assert.equal(p.cast.length, 16); assert.equal(p.length, 1800);
    assert.equal(p.cast.filter((c) => c.yours).length, 4, `${f}: four are the viewer's own`);
    assert.equal(p.cast.filter((c) => c.joins).length, 1, `${f}: one arrives unannounced`);
    assert.ok(p.scenes.some((s) => s.activity === 'dance-together' && s.who.length === 7), `${f}: a dance grows to seven`);
    const quiet = longestGap(p.scenes.filter((s) => s.play !== 'ride').map((s) => ({ from: s.from * 1e6, to: s.to * 1e6 })), 0, 1800e6);
    assert.ok(quiet.seconds >= 150, `${f}: nobody does anything for a while (${quiet.seconds} s)`);
    quiets.push(Math.round(quiet.from / 1e6));
    const mine = new Set(p.cast.filter((c) => c.yours).map((c) => c.name)), last = p.scenes.filter((s) => s.play === 'sit' && s.who.length === 3 && p.scenes.some((o) => o !== s && o.play === 'sit' && o.from === s.from && o.to === s.to && o.who.length === 3));
    assert.equal(last.length, 2, `${f}: two equal scenes at once`); assert.equal(last[0].who.length, last[1].who.length, `${f}: two equal scenes at once`);
    assert.notEqual(last[0].who.some((n) => mine.has(n)), last[1].who.some((n) => mine.has(n)), `${f}: one of them with the viewer's Souls`);
    clocks.push(new Set(clock(p)));
    casts.add(p.cast.map((c) => c.name).join());
  }
  assert.equal(casts.size, 3);
  // C is as full as A and B: two to five groups all along but for its quiet, and two ties or more with the viewer's own Souls
  const c = plan(read('unseen/c.json')), own = new Set(c.cast.filter((x) => x.yours).map((x) => x.name)), groups = c.scenes.filter((x) => x.who.length > 1 && x.play !== 'move');
  for (let t = 15; t < 1760; t += 5) { const n = groups.filter((x) => x.from <= t && t < x.to).length; if (t < quiets[2] || t > quiets[2] + 170) assert.ok(n >= 2 && n <= 5, `C has ${n} groups at ${t} s`); }
  const mineIn = (x) => x.who.some((n) => own.has(n)), ties = groups.filter((x) => mineIn(x) && groups.some((o) => !mineIn(o) && o.play === x.play && o.from === x.from && o.to === x.to && o.who.length === x.who.length));
  assert.ok(ties.length >= 2, `C has ${ties.length} ties`);
  assert.ok(Math.abs(quiets[2] - quiets[0]) > 180, 'C has its quiet at another time than A');
  const when = (f, id) => plan(read(f)).scenes.find((s) => s.id === id).from;
  for (const id of ['balloon', 'dance', 'quarrel', 'beam', 'high-five']) assert.ok(Math.abs(when('unseen/c.json', id) - when('a.json', id)) > 180 && Math.abs(when('unseen/c.json', id) - when('b.json', id)) > 180, `C has its ${id} at another time than A and B`);
});

test('every thing a timetable names is in its world', () => {
  for (const f of FILES) {
    const t = read(f), world = readFileSync(join(REPO_ROOT, t.template), 'utf8');
    for (const s of t.scenes) for (const n of [...(s.seats ?? []), ...(s.thing ? [s.thing] : []), ...(s.acts ?? []).flatMap((a) => [...a.matchAll(/@([a-z0-9-]+)/g)].map((m) => m[1]))]) assert.ok(world.includes(`"${n}"`), `${f} ${s.id}: ${n}`);
  }
});

test('a timetable that cannot be played says why', () => {
  const t = read('trial.json');
  assert.match(check({ ...t, scenes: [...t.scenes, { id: 'two', play: 'move', from: '0:10', to: '0:50', who: ['Ada'], path: [[1, 1]] }] }).join(), /Ada is in fire and two at once/);
  assert.match(check({ ...t, scenes: [{ ...t.scenes[0], who: ['Ada', 'Zed'] }] }).join(), /Zed is not in the cast/);
  assert.match(check({ ...t, scenes: [{ ...t.scenes[0], play: 'juggle' }] }).join(), /no play called juggle/);
  assert.ok(Number.isNaN(seconds('1:75')));
});

test('the same timetable gives the same small delays, and no two Souls set off together', () => {
  const a = plan(read('a.json')), b = plan(read('a.json'));
  assert.deepEqual(a, b);
  const table = a.scenes.find((s) => s.id === 'table').souls;
  assert.equal(new Set(table.map((s) => s.go)).size, table.length);
  assert.ok(table.find((s) => s.name === 'Dov').go >= 50, 'the late one is late');
  assert.deepEqual(cut(a, { souls: 4, minutes: 10 }).scenes.map((s) => s.id), ['table']);
});

/** Where the things of a template stand, by name: a thing in a room by the room's place and its own (turns left out). */
function placesOf(template) {
  const by = new Map(JSON.parse(readFileSync(join(REPO_ROOT, template), 'utf8')).batches.flatMap((b) => b.ops).filter((o) => o.op === 'place' && o.name).map((o) => [o.name, o]));
  const at = (o) => { const p = o.p?.length === 3 ? [o.p[0], o.p[2]] : o.p ?? [0, 0], room = by.get(o.in?.parent); if (!room) return p; const q = at(room); return [p[0] + q[0], p[1] + q[1]]; };
  return new Map([...by].map(([n, o]) => [n, at(o)]));
}

test('who is to talk sits where talk is heard: no seat of a scene with lines is 4 m or more from another', () => {
  for (const f of FILES) {
    const t = read(f), at = placesOf(t.template);
    for (const s of t.scenes.filter((x) => x.play === 'sit' && x.lines)) for (const a of s.seats) for (const b of s.seats) { const [p, q] = [at.get(a), at.get(b)], d = Math.hypot(p[0] - q[0], p[1] - q[1]); assert.ok(d < 4, `${f} ${s.id}: ${a} and ${b} are ${d.toFixed(1)} m apart`); }
  }
});

const us = (s) => s * 1e6, at = (id, x, z, s) => ({ id, at: us(s), p: [x, 0, z] });
test('happenings come from the world\'s facts: a dance that grew, an invitation nobody took, a talk', () => {
  const where = whereabouts([at('a', 0, 0, 0), at('b', 1, 0, 0), at('c', 0, 1, 0), at('d', 50, 0, 0)]);
  const facts = [
    { at: us(10), t: 'offer', activity: 'x', kind: 'dance-together', by: 'a', asked: ['b', 'c'] }, { at: us(10), t: 'member', activity: 'x', body: 'a' },
    { at: us(12), t: 'member', activity: 'x', body: 'b' }, { at: us(12), t: 'started', activity: 'x' },
    { at: us(40), t: 'member', activity: 'x', body: 'c' }, { at: us(60), t: 'left', activity: 'x', body: 'b' },
    { at: us(70), t: 'left', activity: 'x', body: 'a' }, { at: us(70), t: 'left', activity: 'x', body: 'c' }, { at: us(70), t: 'removed', activity: 'x' },
    { at: us(20), t: 'offer', activity: 'y', kind: 'hug', by: 'd', asked: ['a'] }, { at: us(20), t: 'member', activity: 'y', body: 'd' }, { at: us(50), t: 'removed', activity: 'y' },
    { at: us(80), t: 'said', body: 'a', seconds: 2, reach: 5 }, { at: us(108), t: 'said', body: 'b', seconds: 2, reach: 5, to: 'a' }, { at: us(109), t: 'said', body: 'd', seconds: 2, reach: 5 }, { at: us(150), t: 'said', body: 'd', seconds: 2, reach: 5, to: 'a' }, { at: us(195), t: 'said', body: 'd', seconds: 9, reach: 5 },
    { at: us(181), t: 'act-began', body: 'b' }, { at: us(183), t: 'moves', body: 'b' }, { at: us(185), t: 'act', body: 'b', act: 'sit', how: 'goal-unreachable' },
    { at: us(160), t: 'act-began', body: 'b' }, { at: us(170), t: 'moves', body: 'b' }, { at: us(175), t: 'moves', body: 'b' }, { at: us(180), t: 'act', body: 'b', act: 'paint', how: 'done' },
    { at: us(100), t: 'act', body: 'c', act: 'sit', how: 'done', thing: 'bench' }, { at: us(130), t: 'walk', body: 'c' },
  ].sort((p, q) => p.at - q.at);
  const all = happenings(facts, { fromUs: 0, toUs: us(200), where }), of = (kind) => all.filter((h) => h.kind === kind);
  const [dance] = of('activity');
  assert.deepEqual([dance.what, dance.most, dance.from, dance.to, dance.ended], ['dance-together', 3, us(12), us(70), 'everyone left']);
  assert.deepEqual(of('invitation').map((h) => h.what), ['hug']);
assert.deepEqual(of('talk').map((h) => [h.who, h.ended]), [[['a', 'b'], 'fell silent'], [['d'], 'the recording ended']], 'heard within 5 m, half a minute apart; a line said to somebody 50 m off is no talk');
  assert.deepEqual(of('talk')[0].lines.map((l) => l.heard), [['b', 'c'], ['a', 'c']]);
  assert.equal(of('talk').at(-1).to, us(200));
  assert.deepEqual(of('act').filter((h) => h.failed).map((h) => [h.what, h.ended]), [['sit', 'goal-unreachable']], 'begun and failed: kept, and marked');
  assert.deepEqual(of('act').filter((h) => h.what === 'paint').map((h) => [h.from, h.begun, h.to]), [[us(160), us(170), us(180)]], 'the walk there is not the act');
  assert.deepEqual(of('stay').map((h) => [h.from, h.to, h.ended]), [[us(100), us(130), 'got up']]);
  const scene = { play: 'together', activity: 'dance-together', who: ['A', 'B', 'C'], from: 5, to: 60, least: 3 }, body = (n) => n.toLowerCase();
  assert.equal(judge(scene, all, body, 0).happened, true);
  assert.equal(judge({ ...scene, who: ['A', 'D'], least: 1, activity: 'hug' }, all, body, 0).happened, false, 'asked is not done');
  const pair = (ids, from, to) => ids.map((id) => ({ kind: 'stay', what: 'sit', who: [id], from: us(from), to: us(to) })), nine = { play: 'sit', who: ['A', 'B'], from: 0, to: 540, least: 2 };
  assert.equal(judge(nine, [...pair(['a'], 5, 501), ...pair(['b'], 500, 540)], body, 0).happened, false, 'one second together is no table');
  assert.equal(judge(nine, [...pair(['a'], 5, 520), ...pair(['b'], 60, 540)], body, 0).happened, true);
  const seated = { play: 'sit', who: ['A', 'C'], from: 95, to: 140, least: 1 };
  assert.equal(judge(seated, all, body, 0).happened, true);
  assert.equal(judge({ ...seated, who: ['C'], lines: [['C', 'x'], ['D', 'y']] }, all, body, 0).happened, false, 'seated, but no talk');
  assert.equal(judge({ play: 'sit', who: ['C', 'D'], from: 95, to: 140, least: 2 }, all, body, 0).happened, false);
  assert.equal(longestGap(of('activity'), 0, us(200)).seconds, 130);
});

test('an entry of a history bundle is read as the world writes it', () => {
  const scope = new Uint8Array(16).fill(7), id = (n) => [scope, n], key = (n) => `${'07'.repeat(16)}.${n}`, links = new Map(), M = (o) => new Map(Object.entries(o).map(([k, v]) => [Number(k), v]));
  const joined = factsOfEntry(M({ 2: 5, 6: id(9), 7: [M({ 1: 5, 2: id(3), 3: 'souls:member', 4: [id(1), id(9)] })], 8: [M({ 1: 'souls:activity-joined' })] }), links);
  assert.deepEqual(joined, [{ at: 5, t: 'member', body: key(1), activity: key(9) }]);
  assert.deepEqual(factsOfEntry(M({ 2: 6, 6: id(9), 7: [M({ 1: 6, 2: id(3) })], 8: [] }), links), [{ at: 6, t: 'left', body: key(1), activity: key(9) }]);
  const ended = factsOfEntry(M({ 2: 7, 6: id(0), 7: [], 8: [M({ 1: 'souls:act-ended', 2: M({ 1: id(1), 2: new TextEncoder().encode('done'), 12: new TextEncoder().encode('eden:sit'), 13: id(4) }) })] }), links);
  assert.deepEqual(ended, [{ at: 7, t: 'act', body: key(1), how: 'done', act: 'sit', thing: key(4) }]);
  const words = [scope, 99], said = (more) => factsOfEntry(M({ 2: 8, 6: id(1), 7: [], 8: [M({ 1: 'souls:said', 2: M({ 1: M({ 21: words }), 2: 5000, 4: 2_000_000, ...more }) })] }), links);
  assert.deepEqual(said({ 3: [id(2)], 5: id(2) }), [{ at: 8, t: 'said', body: key(1), seconds: 2, reach: 5, to: key(2), heard: [key(2)] }]);
  assert.deepEqual(said({ 5: id(2) })[0].heard, [], 'an ordinary say records no hearer');
  assert.equal(wordOf('eden:oral_story_circle_activity@12ab'), 'oral-story-circle');
});

test('a refused step is kept with the world\'s words, waited for when the world says how long, and never done otherwise', async () => {
  let clock = 0; const said = [];
  const no = { ok: false, phase: 'refused', receipt: { answers: [{ answer: 'refused', reason: 'boarding-frame-away', detail: 'under way', step: { wait_s: 30 } }] } };
  assert.deepEqual(refusal(no), { reason: 'boarding-frame-away', detail: 'under way', waitS: 30 });
  const seats = { Ada: { cli: async (...w) => { said.push([Math.round(clock), w.join(' ')]); if (w[0] === 'find') return { ok: true, found: [{ name: 'kite', id: 'far', metres: 90 }, { name: 'kite', id: 'near', metres: 4 }] }; return w[1]?.startsWith('ride') && clock < 40 ? no : { ok: true }; } } };
  const p = plan({ name: 'x', length: 200, template: 't', cast: [{ name: 'Ada', home: [0, 0] }], scenes: [{ id: 'up', play: 'ride', from: 0, to: 150, who: ['Ada'], thing: 'kite', at: [3, 3] }] });
  const r = await play({ plan: p, seats, now: () => clock, pause: async (ms) => { clock += Math.max(0, ms) / 1000; } });
  assert.ok(r.refused.length >= 1);
  for (const x of r.refused) assert.deepEqual([x.who, x.scene, x.reason, x.detail], ['Ada', 'up', 'boarding-frame-away', 'under way']);
  assert.equal(said.at(-1)[1], 'act ride:near --wait'); assert.ok(said.at(-1)[0] >= 40);
});

test('the list for a correction round names what did not happen and each refusal once, with its words', () => {
  const r = { who: 'Ada', scene: 'sofa', asked: 'act sit:1 --wait', reason: 'no-way', detail: 'a table is in the way' };
  assert.deepEqual(corrections([{ scene: 'sofa', play: 'sit', happened: false, how: 'seated at one time: 0 of 1 (1 wanted)' }, { scene: 'hug', happened: true }], [r, { ...r, who: 'Bo' }]),
    ['did not happen: sofa (sit), seated at one time: 0 of 1 (1 wanted)', 'refused 2 times (Ada, Bo): sofa: act sit:1 --wait: no-way: a table is in the way']);
});

/** A clock that jumps to the next thing due, and Souls whose walks take the time they need: a timetable in a second. */
async function simulated(p, answer = () => ({}), things = new Map()) {
  let clock = 0; const due = [];
  const pause = (ms) => new Promise((ok) => due.push({ at: clock + Math.max(0, ms) / 1000, ok }));
  const at = new Map(p.cast.map((c) => [c.name, c.home])), said = [];
  const seats = Object.fromEntries(p.cast.map((c) => [c.name, { cli: async (...w) => {
    const step = { who: c.name, at: clock, w }; said.push(step); let took = 0.4;
    const m = /^walk:(-?[\d.]+),(-?[\d.]+)$/.exec(w[1] ?? '');
    if (m) { const to = [Number(m[1]), Number(m[2])], from = at.get(c.name); took = Math.hypot(to[0] - from[0], to[1] - from[1]) / (/run|jog/.test(w[2] ?? '') ? 2.4 : 1.35) + 1; at.set(c.name, to); } else if (w.includes('--wait')) { const to = things.get(/id-([a-z0-9-]+)/.exec(w[1])?.[1]), from = at.get(c.name); took = to ? Math.hypot(to[0] - from[0], to[1] - from[1]) / 1.35 + (/^(sit|ride)/.test(w[1]) ? 4 : 24) : 6; if (to) at.set(c.name, to); }
    step.took = took;
    await pause(took * 1000);
    if (w[0] === 'find') return { ok: true, found: [{ name: w[1], id: `id-${w[1]}`, metres: 1 }] };
    return { ok: true, ...(w[0] === 'carry' ? { crew: 'crew' } : {}), ...answer(c.name, w) };
  } }]));
  let over = false;
  const done = play({ plan: p, seats, now: () => clock, pause }).then((r) => { over = true; return r; });
  while (!over) { await new Promise((r) => setImmediate(r)); if (over || !due.length) continue; due.sort((a, b) => a.at - b.at); const next = due.shift(); clock = Math.max(clock, next.at); next.ok(); }
  return { ...(await done), clock, said };
}

test('every timetable plays to its end with the walks as long as they are: no step breaks or falls after its scene, nobody is late for the next, each invitation is taken', async () => {
  for (const f of FILES) {
    const p = plan(read(f)), r = await simulated(p, undefined, placesOf(p.template));
    assert.deepEqual(r.refused, [], f);
    assert.deepEqual(r.late, [], `${f}: no scene waits for somebody who is still in another`);
    for (const x of r.said) { const s = p.scenes.findLast((s) => s.who.includes(x.who) && s.from <= x.at); assert.ok(s && x.at <= s.to + 5, `${f}: ${x.who} does ${x.w.join(' ')} at ${Math.round(x.at)} s, ${s ? `${Math.round(x.at - s.to)} s after ${s.id} is over` : 'before any scene'}`); }
    for (const s of p.scenes.filter((x) => x.play === 'sit')) for (const n of s.who) { const sat = r.said.find((x) => x.who === n && x.at >= s.from && /^sit:/.test(x.w[1])), up = sat && sat.at + sat.took; assert.ok(sat && up <= s.from + (s.to - s.from) / 2, `${f} ${s.id}: ${n} sits by ${Math.round(up)} s of ${s.from} to ${s.to}`); }
    for (const s of p.scenes.filter((x) => x.play === 'together')) {
      const accepts = r.said.filter((x) => x.w[1] === 'accept' && x.w[2] === s.activity && x.at >= s.from && x.at <= s.to && s.who.includes(x.who));
      assert.ok(accepts.length >= s.who.length - 1, `${f} ${s.id}: ${accepts.length} accepted`);
    }
    for (const s of p.scenes.filter((x) => x.play === 'carry')) assert.ok(r.said.some((x) => x.w[1] === 'set-down' && x.at <= s.to + 10), `${f} ${s.id}: set down`);
  }
});

test('a line of a talk names whom it is for, and one that was not heard is listed', async () => {
  const p = plan({ name: 'x', length: 90, template: 't', cast: ['Ada', 'Bo'].map((name) => ({ name, home: [0, 0] })), scenes: [{ id: 'chat', play: 'talk', from: 0, to: 80, who: ['Ada', 'Bo'], at: [3, 3], lines: [['Ada', 'Hello.'], ['Bo', 'Yes?'], ['Ada', 'Nothing.']] }] });
  const r = await simulated(p, (who, w) => (w[0] === 'say' && who === 'Bo' ? { heard: false } : {})), said = r.said.filter((x) => x.w[0] === 'say').map((x) => [x.who, ...x.w.slice(1)]);
  assert.deepEqual(said.slice(-2), [['Bo', 'Yes?', '--to', 'Ada'], ['Ada', 'Nothing.', '--to', 'Bo']]);
  assert.deepEqual(r.unheard.map((u) => [u.who, u.to, u.scene]), [['Bo', 'Ada', 'chat']]);
  assert.match(corrections([], [], r.unheard)[0], /^not heard: chat: Bo to Ada/);
});

test('a command that breaks is a step that did not happen: the rest is played, and nothing is left unhandled', async () => {
  const p = plan({ name: 'x', length: 120, template: 't', cast: ['Ada', 'Bo'].map((name) => ({ name, home: [0, 0] })), scenes: [
    { id: 'chat', play: 'sit', from: 0, to: 50, who: ['Ada', 'Bo'], seats: ['q', 'q'], lines: [['Ada', 'Hello.'], ['Bo', 'Yes?']] }, { id: 'go', play: 'move', from: 60, to: 110, who: ['Ada', 'Bo'], path: [[5, 5]] }] });
  const r = await simulated(p, (who, w) => { if (w[0] === 'say') throw Error('ENOSPC: no space left on device'); return {}; });
  assert.ok(r.refused.length >= 2 && r.refused.every((x) => x.reason === 'the command broke' && /ENOSPC/.test(x.detail)));
  assert.ok(r.said.some((x) => /^walk:/.test(x.w[1])), 'the next scene is played');
});

test('a scene that has to wait for one of its Souls is listed as late, and too few scenes or a Soul who never came make a poor recording', async () => {
  const p = plan({ name: 'x', length: 120, template: 't', cast: [{ name: 'Ada', home: [0, 0] }], scenes: [{ id: 'far', play: 'move', from: 0, to: 30, who: ['Ada'], path: [[80, 0]] }, { id: 'next', play: 'move', from: 31, to: 110, who: ['Ada'], path: [[0, 0]] }] });
  const r = await simulated(p); assert.deepEqual(r.late.map((l) => l.scene), ['next']); assert.ok(r.late[0].seconds > 20);
  assert.deepEqual(poorness({ planned: 10, happened: 9, share: 90, never_came: [], scene_kinds: [{ kind: 'ride', planned: 2, happened: 1 }] }), []);
  assert.deepEqual(poorness({ planned: 5, happened: 4, share: 80, never_came: ['Gwen'], scene_kinds: [{ kind: 'ride', planned: 1, happened: 0 }] }), ['4 of 5 planned scenes happened, 80 %; 90 % is the least', 'no scene of this kind happened: ride (1 planned)', 'Gwen never came into the world']);
});

test('who hears a line is worked out by the engine\'s rule: the activity first, else the reach, and the Soul it was said to besides', () => {
  const y = { up: 3.6 }, places = { a: [0, 0], b: [3, 0], c: [4.9, 0], d: [5.1, 0], up: [1, 0], far: [29, 0], off: [31, 0] };
  const where = Object.assign((b) => places[b] ?? null, { bodies: Object.keys(places), height: (b) => y[b] ?? 0 }), say = (more) => ({ body: 'a', at: 0, reach: 5, heard: [], ...more });
  assert.deepEqual(hearersOf(say(), { where }), ['b', 'c'], 'within 5 m, on the same floor');
  assert.deepEqual(hearersOf(say({ to: 'd' }), { where }), ['b', 'c'], 'said to somebody out of reach');
  const circles = [new Set(['a', 'far', 'off'])];
  assert.deepEqual(hearersOf(say(), { where, circles }), ['far'], 'in an activity: its members within 30 m, and nobody else however near');
  assert.deepEqual(hearersOf(say({ to: 'b' }), { where, circles }), ['b', 'far'], 'and the Soul it is said to');
  assert.deepEqual(hearersOf(say(), { where, circles: [new Set(['a'])] }), ['b', 'c'], 'alone in an activity is in none');
  assert.deepEqual(hearersOf(say({ reach: 12 }), { where, circles }), ['b', 'c', 'd'], 'a shout goes by its own reach');
  assert.deepEqual(hearersOf(say({ reach: undefined }), { where }), ['b', 'c'], 'no reach in the record: the engine\'s own');
});

test('a talk needs two who were in it: what B says to C afterwards is another one, and a line the world says was not heard is none', () => {
  const pos = [['a', 0, 0], ['b', 3, 0], ['c', 12, 0]], where = whereabouts(pos.map(([id, x, z]) => at(id, x, z, 0))), said = (s, body, to) => ({ at: us(s), t: 'said', body, to, seconds: 2, reach: 5, heard: [] });
  const talks = (facts, more = {}) => happenings(facts, { fromUs: 0, toUs: us(300), where, ...more }).filter((h) => h.kind === 'talk').map((h) => [h.what, h.who]);
  const apartNow = whereabouts([...pos.map(([id, x, z]) => at(id, x, z, 0)), at('b', 9, 0, 40)]); // b goes from a to c, out of a's hearing
  assert.deepEqual(talks([said(10, 'a', 'b'), said(20, 'b', 'a'), said(50, 'b', 'c'), said(60, 'c', 'b')], { where: apartNow }), [['talk', ['a', 'b']], ['talk', ['b', 'c']]]);
  assert.deepEqual(talks([said(10, 'a', 'b'), said(20, 'b', 'a')], { unheard: [{ who: 'b', to: 'a', at: us(21) }] }), [['said', ['a']], ['said', ['b']]]);
});

test('walks do not count in the share, and every kind of scene is counted by itself', () => {
  const j = (kind, play, happened, more = {}) => ({ scene: kind, how: 'aboard: 0 of 1', kind, play, happened, ...more });
  const n = counted([...Array(20).fill(j('move', 'move', true)), ...Array(9).fill(j('sit', 'sit', true)), j('ride', 'ride', false)]);
  assert.deepEqual([n.planned, n.happened, n.share, n.walks], [10, 9, 90, { planned: 20, happened: 20 }]);
  assert.deepEqual(poorness({ ...n, never_came: [] }), ['no scene of this kind happened: ride (1 planned), ride: aboard: 0 of 1']);
  const near = counted([j('short', 'sit', false, { wanted_s: 55, lasted_s: 50.4 }), j('far', 'sit', false, { wanted_s: 55, lasted_s: 30 }), j('mute', 'sit', false, { wanted_s: 55, lasted_s: 60, spoke: false }), j('good', 'sit', true, { wanted_s: 9, lasted_s: 9 }), j('untimed', 'ride', false, { wanted_s: 60 }), j('hug', 'together', false, { wanted_s: 0, lasted_s: 0 })]);
  assert.deepEqual([near.near_misses, near.happened], [[{ scene: 'short', lasted_s: 50.4, wanted_s: 55 }], 1], 'a near miss is named and has not happened');
  assert.deepEqual([{ play: 'together', activity: 'hug' }, { play: 'solo', acts: ['paint:@x'] }, { play: 'sit', lines: [['A', 'x'], ['B', 'y']] }, { play: 'sit' }].map(kindOfScene), ['together hug', 'solo paint', 'sit and talk', 'sit']);
});

test('turning to somebody is not getting up, an act the world broke off is told with its words, and short acts count as done', () => {
  const act = (s, body, what, how = 'done', thing = 'chair') => [{ at: us(s), t: 'act-began', body, thing }, { at: us(s), t: 'moves', body }, { at: us(s + 1), t: 'act', body, act: what, how, thing }];
  const all = happenings([...act(10, 'a', 'sit'), ...act(20, 'a', 'look_at', 'done', 'a'), { at: us(90), t: 'rose', body: 'a' }, ...act(12, 'b', 'sit'), ...act(30, 'b', 'wipe', 'done', 'table'),
    ...act(40, 'c', null, 'walk.blocked: the edge of the walked ground', null), ...act(50, 'd', 'sow', 'done', 'bed-1'), ...act(60, 'd', 'weed', 'done', 'bed-1')].sort((p, q) => p.at - q.at), { fromUs: 0, toUs: us(100) });
  assert.deepEqual(all.filter((h) => h.kind === 'stay').map((h) => [h.who[0], h.to / 1e6]), [['a', 90], ['b', 30]], 'another act from the seat ends the sitting');
  assert.deepEqual(all.filter((h) => h.what === 'broken off').map((h) => [h.who[0], h.ended, h.failed]), [['c', 'walk.blocked: the edge of the walked ground', true]]);
  const solo = (acts, { who = 'd', to = 20 } = {}) => judge({ play: 'solo', from: 50, to: 50 + to, who: [who], least: 1, acts }, all, (n) => n, 0).happened;
  assert.equal(solo(['sow:@bed-1', 'sow:@bed-4', 'weed:@bed-1', 'water:@bed-1']), true, 'two of four short acts, over 11 of 20 s');
  assert.equal(solo(['sow:@bed-1', 'sow:@bed-4', 'weed:@bed-1', 'water:@bed-1'], { to: 40 }), false, 'they do not fill 40 s');
  assert.equal(solo(['sow:@bed-1', 'sow:@bed-4', 'weed:@bed-1', 'water:@bed-1', 'dig:@bed-1']), false, 'two of five');
  assert.equal(solo(['sow:@bed-2', 'weed:@bed-2']), false, 'done on another thing');
  assert.equal(solo(['build_sandcastle:@pit'], { who: 'c' }), false, 'broken off is not done');
  assert.equal(solo(['play:@drums']), false, 'what one goes on with needs its time');
  const at = (list, to) => judge({ play: 'solo', from: 0, to, who: ['p'], least: 1, acts: ['paint:@easel', 'wipe:@table'] }, list.map(([from, till, what, thing]) => ({ kind: 'act', what, thing, who: ['p'], begun: from * 1e6, from: from * 1e6, to: till * 1e6 })), (n) => n, 0);
  assert.deepEqual([at([[50, 71, 'paint', 'easel']], 690).happened, at([[10, 11, 'wipe', 'table'], [360, 361, 'wipe', 'table']], 400).happened], [false, false], 'one painting of 21 s, or two wipes far apart, are no scene of minutes');
  const still = judge({ play: 'solo', from: 0, to: 100, who: ['p'], least: 1, acts: ['wait:@post'] }, [[10, 40], [55, 75]].map(([from, till]) => ({ kind: 'act', what: 'wait', thing: 'post', who: ['p'], begun: null, ended: 'done', from: from * 1e6, to: till * 1e6 })), (n) => n, 0);
  assert.deepEqual([still.happened, still.lasted_s], [true, 65], 'an act that is done without a move of its own counts too');
  const painter = at(Array.from({ length: 8 }, (_, i) => [50 + i * 35, 71 + i * 35, 'paint', 'easel']), 400);
  assert.deepEqual([painter.happened, painter.lasted_s, painter.wanted_s], [true, 266, 200], 'one painting after another is one, the short pauses counted in');
  const mat = happenings([{ at: us(10), t: 'act-began', body: 'e', thing: 'mat' }, { at: us(11), t: 'moves', body: 'e' }, { at: us(12), t: 'act', body: 'e', act: 'yoga', how: 'done', thing: 'mat' }, { at: us(80), t: 'rose', body: 'e' }], { fromUs: 0, toUs: us(100) });
  assert.deepEqual(mat.filter((h) => h.kind === 'stay').map((h) => [h.what, h.from / 1e6, h.to / 1e6]), [['yoga', 12, 80]], 'on the mat until one gets up');
});
