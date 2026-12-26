// #10945: the directors that stay while a scene develops, on written-out worlds: what is on screen, second by second.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldDirector, type DirectorChoice, type DirectorInput, type SubjectChoice } from '../../WorldDirector.ts';
import type { Happening, Over, What } from '../happenings.ts';
import type { WorldFacts } from '../world-facts.ts';
import { Sequences } from '../broadcast-sequences.ts';
import { sideOf } from './side.ts';
import { Newsroom, RULES, type Director, type Name, type World } from './newsroom.ts';

/** `end`: when it is over; `known`: told beforehand; `quiet`: a talk that fell silent (nobody said that it is over). */
type Fact = { what: What; who: string[]; from: number; end?: number; begun?: number; target?: string; known?: boolean; quiet?: boolean };
type Spot = readonly [number, number];
type Town = { souls: Record<string, Spot>; facts: Fact[]; things?: Record<string, Spot>; views?: number };
const S = 1e6, NAMES: Name[] = ['newsroom', 'rota', 'ahead'];
const line = (who: string, to: string, from: number, end: number): Fact => ({ what: 'line', who: [who], target: to, from, end, known: true });
/** Lines at these times, 2 s each, and the talk they make as the page's facts have it: over 8 s after the last of a run. */
function talk(who: string[], at: number[], left?: number): Fact[] {
  const out = at.map((t, i) => line(who[i % who.length], who[(i + 1) % who.length], t, t + 2)); let from = at[0], last = from + 2;
  for (const t of [...at.slice(1), Infinity]) { if (t - last > 8) { const cut = left !== undefined && left > from && left < last + 8; out.push({ what: 'talk', who, from, end: cut ? left : last + 8, quiet: !cut }); from = t; } last = t + 2; }
  return out;
}
const activity = (who: string[], from: number, end?: number): Fact => ({ what: 'activity', who, from, begun: from, end });
const works = (who: string, from: number, end: number, target: string): Fact => ({ what: 'act', who: [who], from, begun: from, end, target });

function world(town: Town): World {
  const all = town.facts.map((f, i): { h: Happening; f: Fact } => ({ f, h: { id: `f${i}`, what: f.what, name: null, who: f.who, target: f.target ?? null, since: f.from * S, begun: f.begun === undefined ? null : f.begun * S, ends: { sure: 'open', at: null, by: null }, ended: null } }));
  const told = (t: number, { h, f }: { h: Happening; f: Fact }): Happening => {
    const end = f.end === undefined ? null : f.end * S;
    if (end !== null && f.known) return { ...h, ends: { sure: 'known', at: end, by: end } };
    return end !== null && end <= t && !f.quiet ? { ...h, ended: { at: end, how: 'done' } } : h;
  };
  const happenings = {
    to: 0, now: (t: number) => all.filter(({ f }) => f.from * S <= t && (f.end ?? Infinity) * S > t).map((x) => told(t, x)),
    over: (since: number, t: number): Over[] => all.filter(({ f }) => f.end !== undefined && f.end * S > since && f.end * S <= t).map((x) => ({ happening: told(t, x), at: x.f.end! * S, how: 'done' })).sort((a, b) => a.at - b.at),
  };
  const facts = { version: 1, happenings, of: () => ({ soul: 'some' }), thing: (id: string) => ({ kind: 'x:' + id + '@1', slots: id === 'chair', moving: false }), at: (id: string) => { const p = town.things?.[id]; return p ? [p[0], 0, p[1]] : null; } };
  return { facts: facts as unknown as WorldFacts, nodeOf: new Map(Object.keys(town.souls).map((id) => [id, id])) };
}
type Shown = { at: number; key: string; who: string; choice: DirectorChoice };
/** What is on screen from `from` to `to` s: one entry for each change. */
function watch(town: Town, name: Name, seed: number, to: number, o: { fps?: number; mine?: string[]; each?: (t: number, c: DirectorChoice | null, d: Director) => void } = {}): Shown[] {
  const w = world(town), d: Director = new Newsroom(seed, name, () => w, new WorldDirector(seed)), out: Shown[] = [], fps = o.fps ?? 20;
  const bodies = Object.entries(town.souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]] as const, activity: 'idle' })), landmarks = Array.from({ length: town.views ?? 0 }, (_, i) => ({ id: `v${i}`, label: `view ${i}`, target: [i * 50, 0, 0] as const, eye: [i * 50, 20, 40] as const }));
  for (let i = 0; i <= to * fps; i++) {
    const t = i / fps, c = d.choose({ bodies, landmarks, speaking: new Map(), now: 1000 + t, us: t * S, mine: new Set(o.mine ?? []) } as unknown as DirectorInput);
    if (c && c.key !== out.at(-1)?.key) out.push({ at: t, key: c.key, who: c.kind === 'subjects' ? [...c.members].sort().join('+') : c.key, choice: c });
    o.each?.(t, c, d);
  }
  return out;
}
const list = (shown: Shown[]) => shown.map((s) => `${s.at.toFixed(1)} ${s.who}`).join(' | ');
const at = (shown: Shown[], t: number) => shown.findLast((s) => s.at <= t)!;
const every = (n: number, from: number, to: number) => Array.from({ length: Math.ceil((to - from) / n) }, (_, i) => from + i * n);

test('two people at a table are silent for 25 s: the camera waits with them, whoever walks by or sits elsewhere', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [1, 0], cid: [40, 0], dee: [80, 0], eve: [120, 0] },
    facts: [...talk(['ann', 'bob'], [0, 4, 8, 35, 39, 43, 47]), { what: 'walk', who: ['cid'], from: 12, end: 34 }, { what: 'walk', who: ['dee'], from: 20, end: 30 }], views: 3 };
  for (const name of NAMES) for (let seed = 1; seed <= 20; seed++) {
    const on = watch(town, name, seed, 50), first = on.find((s) => s.who === 'ann+bob')!;
    assert.ok(first.at < 1, list(on)); assert.equal(at(on, name === 'rota' ? 28 : 49).key, first.key, `${name} ${seed}: ${list(on)}`);
  }
});

test('a scene that ends is left within 2 s of its end, and not before', () => {
  for (const end of [22, 31.3, 47.8]) {
    const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [4, 0], dee: [80, 0], eve: [120, 0] }, facts: [activity(['ann', 'bob', 'cid'], 0, end), { what: 'walk', who: ['dee'], from: end - 9, end: end + 40 }] };
    for (const name of ['newsroom', 'ahead'] as const) for (let seed = 1; seed <= 20; seed++) {
      const on = watch(town, name, seed, end + 6);
      assert.equal(on.length, 2, list(on)); assert.ok(on[1].at >= end && on[1].at <= end + 2, `${name} ${seed}, over at ${end}: ${list(on)}`);
    }
  }
});

test('nothing just as good takes the camera away in the middle', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [80, 0], dee: [82, 0] }, facts: [activity(['ann', 'bob'], 0, 300), activity(['cid', 'dee'], 10, 300)] };
  for (const name of ['newsroom', 'ahead'] as const) for (let seed = 1; seed <= 20; seed++) {
    const on = watch(town, name, seed, 70);
    assert.ok(on[1].at >= 30, `${name} ${seed}: ${list(on)}`); assert.ok(on[1].at <= 61, list(on));
  }
});

test('three who begin together take the camera from one who walks', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [80, 0], cid: [82, 0], dee: [84, 0] }, facts: [{ what: 'walk', who: ['ann'], from: 0, end: 60 }, activity(['bob', 'cid', 'dee'], 9, 300)] };
  for (const name of NAMES) for (let seed = 1; seed <= 20; seed++) { const on = watch(town, name, seed, 30); assert.ok(on[1]?.who === 'bob+cid+dee' && on[1].at < 15, `${name} ${seed}: ${list(on)}`); }
});

test('nobody is shown again within two minutes while nothing new began among them', () => {
  const souls: Town['souls'] = {}, facts: Fact[] = [];
  for (let g = 0; g < 8; g++) { const ids = [0, 1].map((k) => `s${g}${k}`); ids.forEach((id, k) => { souls[id] = [g * 60, k]; }); if (g < 4) facts.push(activity(ids, 0)); }
  for (const name of NAMES) for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, facts, views: 4 }, name, seed, 900), left = new Map<string, number>();
    on.forEach((s, i) => { if (s.choice.kind !== 'subjects') return; const was = left.get(s.who); if (was !== undefined && !(s.choice as SubjectChoice).side) assert.ok(s.at - was >= 119.4, `${name} ${seed} at ${s.at}: ${list(on)}`); left.set(s.who, on[i + 1]?.at ?? 900); });
  }
});

test('a scene without an end is left for another group that does something after two minutes at most', () => {
  const many = Array.from({ length: 8 }, (_, i) => `m${i}`), town: Town = { souls: { ...Object.fromEntries(many.map((id, i) => [id, [i % 4, i >> 2] as const])), fay: [80, 0], gus: [81, 0] }, facts: [activity(many, 0), activity(['fay', 'gus'], 20)] };
  for (const name of NAMES) for (let seed = 1; seed <= 10; seed++) { const on = watch(town, name, seed, 130); assert.ok(on.some((s) => s.who === 'fay+gus' && s.at <= 120), `${name} ${seed}: ${list(on)}`); }
});

const fair: Town = { souls: Object.fromEntries(Array.from({ length: 12 }, (_, i) => [`s${String(i).padStart(2, '0')}`, [Math.floor(i / 2) * 60, i % 2] as const])), facts: Array.from({ length: 6 }, (_, g) => activity([`s${String(2 * g).padStart(2, '0')}`, `s${String(2 * g + 1).padStart(2, '0')}`], -30)) };
test('200 openings on one moment: no first scene in more than 40 %', () => {
  for (const name of NAMES) {
    const n = new Map<string, number>();
    for (let seed = 1; seed <= 200; seed++) { const who = watch(fair, name, seed * 7919, 0)[0].who; n.set(who, (n.get(who) ?? 0) + 1); }
    assert.ok(Math.max(...n.values()) <= 80, JSON.stringify([...n])); assert.equal(n.size, 6);
  }
});

test("the viewer's own Souls come first where scenes are as good as each other, and not where another is clearly better", () => {
  const better: Town = { souls: { ...fair.souls, big1: [600, 0], big2: [601, 0], big3: [602, 0] }, facts: [...fair.facts, activity(['big1', 'big2', 'big3'], -1)] };
  for (const name of NAMES) {
    let tie = 0, worse = 0;
    for (let seed = 1; seed <= 200; seed++) { tie += +watch(fair, name, seed, 0, { mine: ['s04'] })[0].who.includes('s04'); worse += +watch(better, name, seed, 0, { mine: ['s04'] })[0].who.includes('s04'); }
    assert.equal(tie, 200); assert.ok(worse <= 40, `${name}: ${worse} of 200`);
  }
});

const busy: Town = { views: 4, souls: { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [62, 1], fay: [120, 0], gus: [180, 0], hal: [181, 0] }, things: { drum: [120, 2] },
  facts: [...talk(['ann', 'bob'], [3, 7, 11, 33, 37, 90, 94], 103), activity(['cid', 'dee', 'eve'], 41.3, 77.7), works('fay', 20.2, 58.4, 'drum'), { what: 'walk', who: ['gus'], from: 80, end: 99.5 }, ...talk(['gus', 'hal'], every(6, 101, 150))] };
test('at 10, 20, 30 and 60 pictures a second the same Souls are shown, from the same half second', () => {
  for (const name of NAMES) for (let seed = 1; seed <= 6; seed++) {
    const runs = [10, 20, 30, 60].map((fps) => watch(busy, name, seed, 200, { fps }).map((s) => `${Math.floor(s.at / RULES.grid + 1e-6)} ${s.who}`).join('|'));
    assert.equal(new Set(runs).size, 1, runs.join('\n'));
  }
});

test('no choice is left before 6 s, nor within 6 s of a cut on screen', () => {
  for (const name of NAMES) for (let seed = 1; seed <= 20; seed++) { const on = watch(busy, name, seed, 200); on.forEach((s, i) => { if (i) assert.ok(s.at - on[i - 1].at > 5.99, list(on)); }); }
  let cut = 0; const on = watch(busy, 'newsroom', 3, 200, { each: (t, _c, d) => { if (t === 40) { cut = t; d.noteCut(1000 + t); } } });
  assert.ok(!on.some((s) => s.at > cut && s.at < cut + 6), list(on));
});

test('nobody does anything: idle Souls and views take turns; within one group it goes on to another of them, from another side', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [1, 2] }, facts: [] };
  for (const name of NAMES) {
    const on = watch(town, name, 1, 90), turns = on.slice(1).map((s) => s.choice as SubjectChoice);
    assert.ok(turns.length >= 3 && turns.every((c, i) => c.side && c.focus !== ((i ? turns[i - 1] : on[0].choice) as SubjectChoice).focus), list(on));
    assert.ok(watch({ ...town, views: 3 }, name, 1, 90).some((s) => s.choice.kind === 'landmark'));
  }
});

test('ahead is there before an act begins; the newsroom when it has begun', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [80, 0] }, things: { easel: [82, 0] }, facts: [{ what: 'walk', who: ['ann'], from: 0, end: 60 }, { what: 'act', who: ['bob'], from: 4, begun: 13, end: 60, target: 'easel' }] };
  const when = (name: Name, seed: number) => watch(town, name, seed, 60).find((s) => s.who === 'bob')?.at ?? Infinity;
  const chair: Town = { ...town, things: { chair: [82, 0] }, facts: town.facts.map((f) => f.target ? { ...f, target: 'chair' } : f) };
  for (let seed = 1; seed <= 20; seed++) assert.deepEqual(list(watch(chair, 'ahead', seed, 13)), list(watch(chair, 'newsroom', seed, 13)), 'a chair is nothing to be early for');
  for (let seed = 1; seed <= 20; seed++) if (when('newsroom', seed) > 1) { assert.ok(when('ahead', seed) < 13, `ahead ${when('ahead', seed)}`); assert.ok(when('newsroom', seed) >= 13, `newsroom ${when('newsroom', seed)}`); }
});

test('what cannot be filmed is left at once and not taken again; the past, and a page without facts, go to the plain director', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [80, 0], dee: [82, 0] }, facts: [activity(['ann', 'bob'], 0), activity(['cid', 'dee'], 0)] };
  for (const name of NAMES) { let key = ''; const on = watch(town, name, 1, 30, { each: (t, c, d) => { if (t === 3) { key = c!.key; d.reject(key, 1000 + t, true); } } }); assert.ok(on[1].at < 4 && on[1].who !== on[0].who, list(on)); assert.ok(!on.slice(1).some((s) => s.who === on[0].who), list(on)); }
  const plain = new WorldDirector(5), w = world(town), input = { bodies: Object.entries(town.souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]], activity: 'idle' })), landmarks: [], speaking: new Map(), now: 1000 } as unknown as DirectorInput;
  const want = JSON.stringify(plain.choose(input));
  assert.equal(JSON.stringify(new Newsroom(5, 'newsroom', () => w, new WorldDirector(5)).choose({ ...input, us: 5 * S, past: true })), want);
  assert.equal(JSON.stringify(new Newsroom(5, 'newsroom', () => null, new WorldDirector(5)).choose({ ...input, us: 5 * S })), want);
});

test('something is on screen at every moment, also when a scene cannot be filmed, its Souls leave the page or nobody is there but them', () => {
  const alone: Town = { souls: { ann: [0, 0] }, facts: [{ what: 'walk', who: ['ann'], from: 5, end: 40 }] };
  for (const town of [busy, fair, alone]) for (const name of NAMES) for (let seed = 1; seed <= 4; seed++) {
    let refused = '';
    watch(town, name, seed, 200, { each: (t, c, d) => { assert.ok(c && c.key !== refused, `${name} ${seed}: nothing at ${t}`); refused = ''; if (t % 23 === 11) { d.reject(c.key, 1000 + t, t % 2 === 1); refused = c.key; } } });
  }
});

test('silent after a talk: waited with, until somebody elsewhere begins something', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0] }, said = talk(['ann', 'bob'], [0, 4, 8, 12]);
  for (const name of NAMES) for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, facts: [...said, works('cid', 25, 90, 'drum')] }, name, seed, 40);
    assert.ok(on[0].who === 'ann+bob' && on[1].who === 'cid' && on[1].at <= 30, `${name} ${seed}: ${list(on)}`);
  }
});

test('people who talk again are gone back to rather than idle ones, but not within 40 s, and no new act at the same easel within two minutes', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0], eve: [240, 0] };
  for (const name of NAMES) for (let seed = 1; seed <= 10; seed++) {
    const said = talk(['ann', 'bob'], [0, 4, 8, 60, 64, 68, 72, 76, 80, 84, 88]), on = watch({ souls, facts: [...said, works('cid', 14, 30, 'easel'), works('cid', 60, 76, 'easel')] }, name, seed, 100);
    const back = on.findIndex((s, i) => i > 0 && s.who === 'ann+bob');
    assert.ok(back > 0 && on[back].at <= 75 && on[back].at - on[1].at >= 40, `${name} ${seed}: ${list(on)}`); assert.equal(on.filter((s) => s.who === 'cid').length, 1, list(on));
  }
});

test('one Soul alone in the same doing is left after 30 s for whatever else goes on, after 60 s for anything', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [80, 0], cid: [160, 0] }, drums = works('ann', 0, 400, 'drum');
  for (const name of NAMES) for (let seed = 1; seed <= 10; seed++) {
    const alone = watch({ souls, facts: [drums], views: 2 }, name, seed, 70), walker = watch({ souls, facts: [drums, { what: 'walk', who: ['bob'], from: 20, end: 90 }] }, name, seed, 70);
    assert.ok(alone[0].who === 'ann' && alone[1].at <= 61, list(alone)); assert.ok(walker[1].at <= 47, list(walker));
  }
});

test('a second of work with 200 bodies takes under 2 ms', () => {
  const souls: Town['souls'] = {}, facts: Fact[] = [];
  for (let i = 0; i < 200; i++) { souls[`b${i}`] = [(i % 20) * 9 + (i % 2), Math.floor(i / 20) * 12]; if (i % 4 === 0) facts.push(...talk([`b${i}`, `b${i + 1}`], every(7, i % 7, 90))); else if (i % 4 === 2) facts.push(activity([`b${i}`, `b${i + 1}`], 0)); }
  const w = world({ souls, facts }), bodies = Object.entries(souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]], activity: 'idle' })), took: number[] = [];
  // (the facts are asked beforehand: their own work is not the director's)
  const h = w.facts.happenings, held = new Map<number, [Happening[], Over[]]>(); for (let t = 0; t <= 60; t += .5) held.set(t, [h.now(t * S), h.over((t - 30) * S, t * S)]);
  Object.assign(h, { now: (us: number) => held.get(us / S)![0], over: (_: number, us: number) => held.get(us / S)![1] });
  const d = new Newsroom(1, 'ahead', () => w, new WorldDirector(1));
  for (let t = 0; t < 60; t++) { const from = performance.now(); for (let k = 0; k < 4; k++) d.choose({ bodies, landmarks: [], speaking: new Map(), now: 1000 + t + k / 4, us: (t + k / 4) * S } as unknown as DirectorInput); took.push(performance.now() - from); }
  took.sort((a, b) => a - b); assert.ok(took[30] < 2, `the middle second took ${took[30].toFixed(2)} ms`);
});

test('a scene its director stays with is filmed whole from its first frame, near and wide by turns, never by one of its Souls', () => {
  const group = { id: 'g', age: 0, cast: ['ann', 'bob'], members: ['ann', 'bob'] };
  const beats = (stays: boolean) => { const s = new Sequences(3), out: string[] = [];
    for (let t = 0, cut = 0; t < 90; t += .1) { const b = s.next(t, { key: 'k', focus: 'ann', members: ['ann', 'bob'], tier: 1, ...(stays ? { stays: true as const } : {}) }, { ...group, age: t }, cut, 0, () => true); if ('kind' in b && `${b.kind} ${b.scale}` !== out.at(-1)) { out.push(`${b.kind} ${b.scale}`); cut = t; } }
    return out; };
  const on = beats(true); assert.deepEqual(on.slice(0, 4), ['scene W', 'scene M', 'scene W', 'scene M']); assert.ok(on.every((b) => b.startsWith('scene')), on.join());
  assert.equal(beats(false)[0], 'soul M', 'automatic waits until they have stood together');
});

test('another turn within a group is not filmed from the side it was filmed from', () => {
  const souls = [[10, 0, 5], [12, 0, 5]], places = sideOf([11, 1.6, 11], souls), kept = (deg: number, far: number) => { const a = deg / 180 * Math.PI, p = [11 + far * Math.cos(a), 1.6, 5 + far * Math.sin(a)]; return !places.some((q) => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) < 1.5); };
  for (const far of [3, 5, 8, 11]) { for (const by of [-40, -20, 0, 20, 40]) assert.equal(kept(90 + by, far), false, `${by} at ${far}`); for (const by of [90, 135, 180, 225, 270]) assert.equal(kept(90 + by, far), true, `${by} at ${far}`); }
});
