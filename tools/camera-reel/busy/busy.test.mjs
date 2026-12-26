import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { REPO_ROOT } from '../../lib/paths.mjs';
import { check, cut, plan, seconds } from './timetable.mjs';
import { corrections, factsOfEntry, happenings, judge, longestGap, whereabouts, wordOf } from './happened.mjs';
import { play, refusal } from './play.mjs';

const read = (f) => JSON.parse(readFileSync(join(import.meta.dirname, 'timetables', f), 'utf8'));
const FILES = ['a.json', 'b.json', 'unseen/c.json', 'trial.json', 'tryout.json'];

test('the timetables can be played, and A, B and C are what the plan asks for', () => {
  for (const f of FILES) assert.deepEqual(check(read(f)), [], f);
  const casts = new Set();
  for (const f of FILES.slice(0, 3)) {
    const p = plan(read(f));
    assert.equal(p.cast.length, 16); assert.equal(p.length, 1800);
    assert.equal(p.cast.filter((c) => c.yours).length, 4, `${f}: four are the viewer's own`);
    assert.equal(p.cast.filter((c) => c.joins).length, 1, `${f}: one arrives unannounced`);
    assert.ok(p.scenes.some((s) => s.activity === 'dance-together' && s.who.length === 7), `${f}: a dance grows to seven`);
    assert.ok(p.scenes.every((s) => s.to <= 900 || s.from >= 1080), `${f}: nobody does anything from 15 to 18`);
    const mine = new Set(p.cast.filter((c) => c.yours).map((c) => c.name)), last = p.scenes.filter((s) => s.play === 'sit' && s.from >= 1500);
    assert.equal(last.length, 2); assert.equal(last[0].who.length, last[1].who.length, `${f}: two equal scenes at the end`);
    assert.notEqual(last[0].who.some((n) => mine.has(n)), last[1].who.some((n) => mine.has(n)), `${f}: one of them with the viewer's Souls`);
    casts.add(p.cast.map((c) => c.name).join());
  }
  assert.equal(casts.size, 3);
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

const us = (s) => s * 1e6, at = (id, x, z, s) => ({ id, at: us(s), p: [x, 0, z] });
test('happenings come from the world\'s facts: a dance that grew, an invitation nobody took, a talk', () => {
  const where = whereabouts([at('a', 0, 0, 0), at('b', 1, 0, 0), at('c', 0, 1, 0), at('d', 50, 0, 0)]);
  const facts = [
    { at: us(10), t: 'offer', activity: 'x', kind: 'dance-together', by: 'a', asked: ['b', 'c'] }, { at: us(10), t: 'member', activity: 'x', body: 'a' },
    { at: us(12), t: 'member', activity: 'x', body: 'b' }, { at: us(12), t: 'started', activity: 'x' },
    { at: us(40), t: 'member', activity: 'x', body: 'c' }, { at: us(60), t: 'left', activity: 'x', body: 'b' },
    { at: us(70), t: 'left', activity: 'x', body: 'a' }, { at: us(70), t: 'left', activity: 'x', body: 'c' }, { at: us(70), t: 'removed', activity: 'x' },
    { at: us(20), t: 'offer', activity: 'y', kind: 'hug', by: 'd', asked: ['a'] }, { at: us(20), t: 'member', activity: 'y', body: 'd' }, { at: us(50), t: 'removed', activity: 'y' },
    { at: us(80), t: 'said', body: 'a', seconds: 2 }, { at: us(90), t: 'said', body: 'b', seconds: 2 }, { at: us(91), t: 'said', body: 'd', seconds: 2 }, { at: us(150), t: 'said', body: 'd', seconds: 2, to: 'a' }, { at: us(155), t: 'said', body: 'a', seconds: 2 },
    { at: us(160), t: 'act-began', body: 'b' }, { at: us(170), t: 'moves', body: 'b' }, { at: us(175), t: 'moves', body: 'b' }, { at: us(180), t: 'act', body: 'b', act: 'paint', how: 'done' },
    { at: us(100), t: 'act', body: 'c', act: 'sit', how: 'done', thing: 'bench' }, { at: us(130), t: 'walk', body: 'c' },
  ].sort((p, q) => p.at - q.at);
  const all = happenings(facts, { fromUs: 0, toUs: us(200), where }), of = (kind) => all.filter((h) => h.kind === kind);
  const [dance] = of('activity');
  assert.deepEqual([dance.what, dance.most, dance.from, dance.to, dance.ended], ['dance-together', 3, us(12), us(70), 'everyone left']);
  assert.deepEqual(of('invitation').map((h) => h.what), ['hug']);
  assert.deepEqual(of('talk').map((h) => h.who), [['a', 'b'], ['d'], ['d', 'a']], 'near enough, or said to one of them; a third far off is no part of it');
  assert.deepEqual(of('act').filter((h) => h.what === 'paint').map((h) => [h.from, h.begun, h.to]), [[us(160), us(170), us(180)]], 'the walk there is not the act');
  assert.deepEqual(of('stay').map((h) => [h.from, h.to, h.ended]), [[us(100), us(130), 'got up']]);
  const scene = { play: 'together', activity: 'dance-together', who: ['A', 'B', 'C'], from: 5, to: 75, least: 3 }, body = (n) => n.toLowerCase();
  assert.equal(judge(scene, all, body, 0).happened, true);
  assert.equal(judge({ ...scene, who: ['A', 'D'], least: 1, activity: 'hug' }, all, body, 0).happened, false, 'asked is not done');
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
async function simulated(p, answer = () => ({})) {
  let clock = 0; const due = [];
  const pause = (ms) => new Promise((ok) => due.push({ at: clock + Math.max(0, ms) / 1000, ok }));
  const at = new Map(p.cast.map((c) => [c.name, c.home])), said = [];
  const seats = Object.fromEntries(p.cast.map((c) => [c.name, { cli: async (...w) => {
    said.push({ who: c.name, at: clock, w }); let took = 0.4;
    const m = /^walk:(-?[\d.]+),(-?[\d.]+)$/.exec(w[1] ?? '');
    if (m) { const to = [Number(m[1]), Number(m[2])], from = at.get(c.name); took = Math.hypot(to[0] - from[0], to[1] - from[1]) / (/run|jog/.test(w[2] ?? '') ? 2.4 : 1.35) + 1; at.set(c.name, to); } else if (w.includes('--wait')) took = 12;
    await pause(took * 1000);
    if (w[0] === 'find') return { ok: true, found: [{ name: w[1], id: `id-${w[1]}`, metres: 1 }] };
    return { ok: true, ...(w[0] === 'carry' ? { crew: 'crew' } : {}), ...answer(c.name, w) };
  } }]));
  let over = false;
  const done = play({ plan: p, seats, now: () => clock, pause }).then((r) => { over = true; return r; });
  while (!over) { await new Promise((r) => setImmediate(r)); if (over || !due.length) continue; due.sort((a, b) => a.at - b.at); const next = due.shift(); clock = Math.max(clock, next.at); next.ok(); }
  return { ...(await done), clock, said };
}

test('every timetable plays to its end: no scene breaks, nobody is late for the next, each invitation is taken', async () => {
  for (const f of FILES) {
    const p = plan(read(f)), r = await simulated(p);
    assert.deepEqual(r.refused, [], f);
    assert.ok(r.clock <= p.length + 45, `${f}: it ends at ${Math.round(r.clock)} s of ${p.length}`);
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
