// #10945: the directors that stay while a scene develops, on written-out worlds: what is on screen, second by second.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WorldDirector, type DirectorChoice, type DirectorInput, type SubjectChoice } from '../../WorldDirector.ts';
import type { Happening, Over } from '../happenings.ts';
import type { WorldFacts } from '../world-facts.ts';
import { activity, line, talk, works, world, type Fact, type Town } from '../../../test/broadcast-town-fake.ts';
import { Sequences } from '../broadcast-sequences.ts';
import { LIVELY, STILL, lively, share } from './lively.ts';
import { Scenes } from './scenes.ts';
import { sideOf } from './side.ts';
import { Newsroom, RULES, type Director } from './newsroom.ts';

const S = 1e6;
type Shown = { at: number; key: string; who: string; choice: DirectorChoice };
/** What is on screen from `from` to `to` s: one entry for each change. */
function watch(town: Town, seed: number, to: number, o: { fps?: number; mine?: string[]; each?: (t: number, c: DirectorChoice | null, d: Director) => void } = {}): Shown[] {
  const w = world(town), d: Director = new Newsroom(seed, () => w, new WorldDirector(seed)), out: Shown[] = [], fps = o.fps ?? 20;
  const bodies = Object.entries(town.souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]] as const, activity: 'idle' })), landmarks = Array.from({ length: town.views ?? 0 }, (_, i) => ({ id: `v${i}`, label: `view ${i}`, target: [i * 50, 0, 0] as const, eye: [i * 50, 20, 40] as const }));
  for (let i = 0; i <= to * fps; i++) {
    const t = i / fps, c = d.choose({ bodies, landmarks, speaking: new Map(), now: 1000 + t, us: t * S, mine: new Set(o.mine ?? []) } as unknown as DirectorInput);
    if (c && c.key !== out.at(-1)?.key) out.push({ at: t, key: c.key, who: c.kind === 'subjects' ? [...c.members].sort().join('+') : c.key, choice: c });
    o.each?.(t, c, d);
  }
  return out;
}
const list = (shown: Shown[]) => shown.map((s) => `${s.at.toFixed(1)} ${s.who}`).join(' | ');
const at = (shown: Shown[], t: number) => shown.filter((s) => s.at <= t).at(-1)!;
/** Whom it shows, one entry for each change of Souls: a pause waited for from another side is one stay. */
const stays = (shown: Shown[]) => shown.filter((s, i) => s.who !== shown[i - 1]?.who);
const every = (n: number, from: number, to: number) => Array.from({ length: Math.ceil((to - from) / n) }, (_, i) => from + i * n);

test('two people fall silent: they are left 20 s after their last word for whoever goes on elsewhere, and where nobody does only 30 s after it, from another side meanwhile; whoever answers by then is still on screen', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [40, 0], dee: [80, 0], eve: [120, 0] }, sits: Fact = { ...activity(['ann', 'bob'], -100, 400), still: true }, last = 10;
  for (let seed = 1; seed <= 20; seed++) for (const with_ of [[], [sits]]) {
    const said = [...with_, ...talk(['ann', 'bob'], [0, 4, 8])], left = (facts: Fact[]) => { const all = watch({ souls, facts: [...said, ...facts], views: 3 }, seed, 60), on = stays(all), i = on.findIndex((s) => s.who === 'ann+bob'); assert.ok(on[i].at < 1, list(on)); assert.ok(all.some((s) => s.who === 'ann+bob' && s.at > last + RULES.silent && s.at < last + RULES.pause), list(all)); return { next: on[i + 1], on }; };
    const alone = left([]); assert.ok(alone.next.at >= last + RULES.answer && alone.next.at <= last + RULES.answer + RULES.still[1] + .5, `${seed}: ${list(alone.on)}`);
    // (somebody may answer: who works elsewhere waits as long; but is gone to at once from one who has stopped to work)
    const other = left([works('eve', 5, 90, 'drum')]); assert.ok(other.next.who === 'eve' && other.next.at >= last + RULES.pause && other.next.at <= last + RULES.pause + RULES.still[1] + .5, `seed ${seed}: ${list(other.on)}`);
    const answer = stays(watch({ souls, facts: [...with_, ...talk(['ann', 'bob'], [0, 4, 8, 22, 26]), works('eve', 5, 90, 'drum')], views: 3 }, seed, 28)), from = answer.find((s) => s.who === 'ann+bob')!; assert.equal(at(answer, 24).at, from.at, `seed ${seed}: ${list(answer)}`);
    const goes = watch({ souls, facts: [...with_, ...talk(['ann', 'bob'], every(8, 0, 44))], views: 3 }, seed, 44); assert.equal(goes.length, 1, `seed ${seed}: ${list(goes)}`);
  }
});

test('two lines at a table and a long silence, while others talk elsewhere: nobody waits at the table longer than a pause and one more picture last, and who was on not long ago comes again', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [62, 0] }, sits: Fact = { ...activity(['ann', 'bob'], -100, 400), still: true };
  for (let seed = 1; seed <= 20; seed++) {
    const facts = [sits, ...talk(['ann', 'bob'], [62, 66, 120]), ...talk(['cid', 'dee', 'eve'], [...every(5, 0, 55), ...every(5, 75, 200)])], on = watch({ souls, facts, views: 3 }, seed, 200); let mute = 0;
    on.forEach((s, i) => { if (s.who === 'ann+bob') for (let t = s.at; t < (on[i + 1]?.at ?? 200); t += .5) if (![62, 66, 120].some((x) => t >= x && t <= x + 2 + RULES.pause + RULES.still[1] + .5)) mute += .5; });
    assert.equal(mute, 0, `${seed}: ${mute} s silent, ${list(on)}`); assert.ok(on.some((s) => s.at > 68 && s.at < 100 && s.who === 'cid+dee+eve'), `${seed}: ${list(on)}`);
  }
});

test('two slow talks at once: each is gone to while it is silent and heard when it goes on, the camera leaves after a line, never in one; quick answers are stayed with', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [120, 0], fay: [121, 0] }, one = every(24, 0, 280), two = every(24, 12, 280);
  for (let seed = 1; seed <= 20; seed++) {
    const seen: (string | null)[] = [], on = watch({ souls, facts: [...talk(['ann', 'bob'], one), ...talk(['cid', 'dee'], two), activity(['eve', 'fay'], 0)] }, seed, 280, { fps: 4, each: (t, c) => { if (t % .5 === 0) seen.push(c?.kind === 'subjects' ? [...c.members].sort().join('+') : null); } });
    const heard = (lines: number[], who: string) => lines.filter((t) => t > 40 && t < 276 && [.5, 1, 1.5].every((d) => seen[Math.round((t + d) * 2)] === who)).length, n = heard(one, 'ann+bob') + heard(two, 'cid+dee');
    assert.ok(n >= 12, `seed ${seed}: ${n} of 20 lines, ${list(on)}`);
    for (const s of on.slice(1)) assert.ok(!one.some((t) => s.at > t + .5 && s.at < t + 1.5 && at(on, s.at - .1).who === 'ann+bob' && s.who !== 'ann+bob'), `seed ${seed}: ${list(on)}`);
    const quick = stays(watch({ souls, facts: [...talk(['ann', 'bob'], every(5, 0, 120)), ...talk(['cid', 'dee'], [-6, 12, 36])] }, seed, 45)); if (quick[0].who === 'ann+bob') assert.equal(quick.length, 1, `seed ${seed}: ${list(quick)}`);
  }
});

test('a slow talk is left just after a line for who works or dances elsewhere, and come back to before its next line; the page is told who speaks', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [62, 0], fay: [120, 0] };
  for (const [name, more] of [['a dance', [activity(['cid', 'dee', 'eve'], 0, 600)]], ['a drum', [works('fay', 0, 600, 'drum')]]] as const) for (const pace of [11, 14, 17, 20, 23]) for (let seed = 1; seed <= 4; seed++) {
    const lines = every(pace, 0, 596), said = `${name}, a line every ${pace} s, seed ${seed}: `, two = (c: DirectorChoice | null) => c?.kind === 'subjects' && c.members.includes('ann'); let on = 0, most = 0, heard = 0;
    const shown = watch({ souls, facts: [...talk(['ann', 'bob'], lines), ...more] }, seed, 600, { fps: 4, each: (t, c) => { on = two(c) ? on + .25 : 0; most = Math.max(most, on); if (lines.includes(t - 1) && two(c)) { heard++; assert.equal((c as SubjectChoice).speaks?.length, 1, said + 'nobody is said to speak'); } } });
    assert.ok(most <= RULES.last + RULES.ends, `${said}${most} s without the others, ${list(shown)}`); assert.ok(heard >= .75 * lines.length, `${said}${heard} of ${lines.length} lines`);
    shown.forEach((s, i) => { if (i && two(shown[i - 1].choice) && !two(s.choice)) assert.ok(!lines.some((t) => s.at > t && s.at < t + 1.75), `${said}left in a line at ${s.at}`); });
  }
});

test('two who talk without any pause are left for who works elsewhere, `ends` after the last of their time', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], fay: [120, 0] };
  for (let seed = 1; seed <= 10; seed++) {
    let on = 0, most = 0; const shown = watch({ souls, facts: [...talk(['ann', 'bob'], every(2, 0, 400)), works('fay', 0, 400, 'drum')] }, seed, 400, { fps: 4, each: (_t, c) => { on = c?.kind === 'subjects' && c.members.includes('ann') ? on + .25 : 0; most = Math.max(most, on); } });
    assert.ok(most <= RULES.last + RULES.ends + 1, `${seed}: ${most} s without the other, ${list(shown)}`); assert.ok(shown.some((s) => s.who === 'fay'), `${seed}: ${list(shown)}`);
  }
});

test('the first picture after a change shows where something happens at that moment, not only a while ago', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [62, 0], fay: [120, 0] }; let moves = 0;
  for (let seed = 1; seed <= 40; seed++) {
    // (three have just stopped as the first scene ends; one works)
    const on = watch({ souls, facts: [activity(['ann', 'bob'], 0, 20), activity(['cid', 'dee', 'eve'], 0, 17), works('fay', 15, 60, 'drum')], views: 3 }, seed, 28);
    if (on[0].who === 'ann+bob' && on[1]) { moves++; assert.equal(on[1].who, 'fay', `${seed}: ${list(on)}`); }
    // (and at the opening)
    const first = watch({ souls, facts: [...talk(['cid', 'dee', 'eve'], [-10, -7]), works('fay', -20, 60, 'drum')], views: 3 }, seed, 1); assert.equal(first[0].who, 'fay', list(first));
  }
  assert.ok(moves >= 5, `${moves}`);
});

test('a scene that ends is left within 2 s of its end, and not before', () => {
  for (const end of [22, 31.3, 47.8]) {
    const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [4, 0], dee: [80, 0], eve: [120, 0] }, facts: [activity(['ann', 'bob', 'cid'], 0, end), { what: 'walk', who: ['dee'], from: end - 9, end: end + 40 }] };
    for (let seed = 1; seed <= 20; seed++) {
      const on = watch(town, seed, end + 6);
      assert.equal(on.length, 2, list(on)); assert.ok(on[1].at >= end + .9 && on[1].at <= end + 2, `seed ${seed}, over at ${end}: ${list(on)}`);
    }
  }
});

test('nothing just as good takes the camera away in the middle', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [80, 0], dee: [82, 0] }, facts: [activity(['ann', 'bob'], 0, 300), activity(['cid', 'dee'], 10, 300)] };
  for (let seed = 1; seed <= 20; seed++) {
    const on = watch(town, seed, 70);
    assert.ok(on[1].at >= 30, `seed ${seed}: ${list(on)}`); assert.ok(on[1].at <= 61, list(on));
  }
});

test('three who begin together take the camera from one who walks', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [80, 0], cid: [82, 0], dee: [84, 0] }, facts: [{ what: 'walk', who: ['ann'], from: 0, end: 60 }, activity(['bob', 'cid', 'dee'], 9, 300)] };
  for (let seed = 1; seed <= 20; seed++) { const on = watch(town, seed, 30); assert.ok(on[1]?.who === 'bob+cid+dee' && on[1].at < 15, `seed ${seed}: ${list(on)}`); }
});

test('nobody is shown again within two minutes while nothing new began among them', () => {
  const souls: Town['souls'] = {}, facts: Fact[] = [];
  for (let g = 0; g < 8; g++) { const ids = [0, 1].map((k) => `s${g}${k}`); ids.forEach((id, k) => { souls[id] = [g * 60, k]; }); if (g < 4) facts.push(activity(ids, 0)); }
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, facts, views: 4 }, seed, 900), left = new Map<string, number>();
    on.forEach((s, i) => { if (s.choice.kind !== 'subjects') return; const was = left.get(s.who); if (was !== undefined && !(s.choice as SubjectChoice).side) assert.ok(s.at - was >= 119.4, `seed ${seed} at ${s.at}: ${list(on)}`); left.set(s.who, on[i + 1]?.at ?? 900); });
  }
});

test('a scene without an end is left for another group that does something after two minutes at most', () => {
  const many = Array.from({ length: 8 }, (_, i) => `m${i}`), town: Town = { souls: { ...Object.fromEntries(many.map((id, i) => [id, [i % 4, i >> 2] as const])), fay: [80, 0], gus: [81, 0] }, facts: [activity(many, 0), ...many.map((id): Fact => ({ what: 'move', who: [id], from: 0, end: 400 })), activity(['fay', 'gus'], 20)] };
  for (let seed = 1; seed <= 10; seed++) { const on = watch(town, seed, 130); assert.ok(on.some((s) => s.who === 'fay+gus' && s.at <= 120), `seed ${seed}: ${list(on)}`); }
});

const fair: Town = { souls: Object.fromEntries(Array.from({ length: 12 }, (_, i) => [`s${String(i).padStart(2, '0')}`, [Math.floor(i / 2) * 60, i % 2] as const])), facts: Array.from({ length: 6 }, (_, g) => activity([`s${String(2 * g).padStart(2, '0')}`, `s${String(2 * g + 1).padStart(2, '0')}`], -30)) };
test('200 openings on one moment: no first scene in more than 40 %', () => {
  {
    const n = new Map<string, number>();
    for (let seed = 1; seed <= 200; seed++) { const who = watch(fair, seed * 7919, 0)[0].who; n.set(who, (n.get(who) ?? 0) + 1); }
    assert.ok(Math.max(...n.values()) <= 80, JSON.stringify([...n])); assert.equal(n.size, 6);
  }
});

test("the viewer's own Souls come first where scenes are as good as each other, and not where another is clearly better", () => {
  const better: Town = { souls: { ...fair.souls, big1: [600, 0], big2: [601, 0], big3: [602, 0] }, facts: [...fair.facts, activity(['big1', 'big2', 'big3'], -1)] };
  {
    let tie = 0, worse = 0;
    for (let seed = 1; seed <= 200; seed++) { tie += +watch(fair, seed, 0, { mine: ['s04'] })[0].who.includes('s04'); worse += +watch(better, seed, 0, { mine: ['s04'] })[0].who.includes('s04'); }
    assert.equal(tie, 200); assert.ok(worse <= 40, `${worse} of 200`);
  }
});

const busy: Town = { views: 4, souls: { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [62, 1], fay: [120, 0], gus: [180, 0], hal: [181, 0] },
  facts: [...talk(['ann', 'bob'], [3, 7, 11, 33, 37, 90, 94], 103), activity(['cid', 'dee', 'eve'], 41.3, 77.7), works('fay', 20.2, 58.4, 'drum'), { what: 'walk', who: ['gus'], from: 80, end: 99.5 }, ...talk(['gus', 'hal'], every(6, 101, 150))] };
test('at 10, 20, 30 and 60 pictures a second the same Souls are shown, from the same half second', () => {
  for (let seed = 1; seed <= 6; seed++) {
    const runs = [10, 20, 30, 60].map((fps) => watch(busy, seed, 200, { fps }).map((s) => `${Math.floor(s.at / RULES.grid + 1e-6)} ${s.who}`).join('|'));
    assert.equal(new Set(runs).size, 1, runs.join('\n'));
  }
});

test('no choice is left before 6 s, nor within 6 s of a cut on screen', () => {
  for (let seed = 1; seed <= 20; seed++) { const on = watch(busy, seed, 200); on.forEach((s, i) => { if (i) assert.ok(s.at - on[i - 1].at > 5.99, list(on)); }); }
  let cut = 0; const on = watch(busy, 3, 200, { each: (t, _c, d) => { if (t === 40) { cut = t; d.noteCut(1000 + t); } } });
  assert.ok(!on.some((s) => s.at > cut && s.at < cut + 6), list(on));
});

test('nobody does anything: idle Souls and views take turns; within one group it goes on to another of them, from another side', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [1, 2] }, facts: [] };
  {
    const on = watch(town, 1, 90), turns = on.slice(1).map((s) => s.choice as SubjectChoice);
    assert.ok(turns.length >= 3 && turns.every((c, i) => c.side && c.focus !== ((i ? turns[i - 1] : on[0].choice) as SubjectChoice).focus), list(on));
    assert.ok(watch({ ...town, views: 3 }, 1, 90).some((s) => s.choice.kind === 'landmark'));
  }
});

test('what cannot be filmed is left at once and not taken again; the past, and a page without facts, go to the plain director', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [80, 0], dee: [82, 0] }, facts: [activity(['ann', 'bob'], 0), activity(['cid', 'dee'], 0)] };
  { let key = ''; const on = watch(town, 1, 30, { each: (t, c, d) => { if (t === 3) { key = c!.key; d.reject(key, 1000 + t, true); } } }); assert.ok(on[1].at < 4 && on[1].who !== on[0].who, list(on)); assert.ok(!on.slice(1).some((s) => s.who === on[0].who), list(on)); }
  const plain = new WorldDirector(5), w = world(town), input = { bodies: Object.entries(town.souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]], activity: 'idle' })), landmarks: [], speaking: new Map(), now: 1000 } as unknown as DirectorInput;
  const want = JSON.stringify(plain.choose(input));
  assert.equal(JSON.stringify(new Newsroom(5, () => w, new WorldDirector(5)).choose({ ...input, us: 5 * S, past: true })), want);
  assert.equal(JSON.stringify(new Newsroom(5, () => null, new WorldDirector(5)).choose({ ...input, us: 5 * S })), want);
});

test('something is on screen at every moment, also when a scene cannot be filmed, its Souls leave the page or nobody is there but them', () => {
  const alone: Town = { souls: { ann: [0, 0] }, facts: [{ what: 'walk', who: ['ann'], from: 5, end: 40 }] };
  for (const town of [busy, fair, alone]) for (let seed = 1; seed <= 4; seed++) {
    let refused = '';
    watch(town, seed, 200, { each: (t, c, d) => { assert.ok(c && c.key !== refused, `seed ${seed}: nothing at ${t}`); refused = ''; if (t % 23 === 11) { d.reject(c.key, 1000 + t, t % 2 === 1); refused = c.key; } } });
  }
});

test('nobody is cut off in the middle of a line, also when the time of the scene is up, but for something worth twice as much', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0] }, words = every(5, 0, 170);
  for (let seed = 1; seed <= 20; seed++) {
    const on = watch({ souls, facts: [...talk(['ann', 'bob'], words), works('cid', 20, 170, 'drum'), works('dee', 40, 170, 'easel')], views: 3 }, seed, 170), left = on.flatMap((s, i) => i && on[i - 1].who === 'ann+bob' && s.who !== 'ann+bob' ? [s.at] : []);
    assert.ok(left.length >= 1, `seed ${seed}: ${list(on)}`); for (const at of left) assert.ok(!words.some((x) => at > x + .5 && at < x + 1.9), `seed ${seed}: ${at} ${list(on)}`);
  }
});
test('silent after a talk: waited with, until somebody elsewhere begins something', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0] }, said = talk(['ann', 'bob'], [0, 4, 8, 12]);
  for (let seed = 1; seed <= 10; seed++) {
    const on = stays(watch({ souls, facts: [...said, works('cid', 25, 90, 'drum')] }, seed, 45));
    assert.ok(on[0].who === 'ann+bob' && on[1].who === 'cid' && on[1].at <= 14 + RULES.pause + RULES.still[1] + .5, `seed ${seed}: ${list(on)}`);
  }
});

test('silent after a talk while several others go on elsewhere: they are waited with for 20 s and no longer', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [81, 0], eve: [82, 0] }, facts: [activity(['cid', 'dee', 'eve'], 0), ...talk(['ann', 'bob'], [20, 24, 28, 32, 36, 40, 44, 48, 52, 56])] };
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch(town, seed, 130), pair = on.filter((s) => s.who === 'ann+bob').at(-1);
    if (pair) assert.ok(on.find((x) => x.at > pair.at)!.at <= Math.max(79, pair.at + 25.5), `seed ${seed}: ${list(on)}`); assert.equal(at(on, 129).who, 'cid+dee+eve');
  }
});

test('people who talk again are gone back to rather than idle ones, and no new act at the same easel within two minutes', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0], eve: [240, 0] };
  for (let seed = 1; seed <= 10; seed++) {
    const said = talk(['ann', 'bob'], [0, 4, 8, ...every(4, 60, 92)]), on = stays(watch({ souls, facts: [...said, works('cid', 14, 45, 'easel'), works('cid', 60, 90, 'easel')] }, seed, 90));
    assert.ok(on[1].who === 'cid' && on[1].at <= 10 + RULES.pause + RULES.still[1] + .5, `seed ${seed}: ${list(on)}`); assert.equal(on.at(-1)!.who, 'ann+bob'); assert.ok(on.at(-1)!.at <= 74.5, `seed ${seed}: ${list(on)}`);
  }
});

test('one lively scene and nothing else: about a minute from each side, and nobody idle in between', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [80, 0], cid: [160, 0] }, drums = works('ann', 0, 400, 'drum');
  for (let seed = 1; seed <= 10; seed++) for (const who of [souls, { ann: souls.ann }]) {
    const on = watch({ souls: who, facts: [drums], views: 2 }, seed, 390); assert.ok(on.length >= 6 && on.slice(1).every((s) => s.who === 'ann' && (s.choice as SubjectChoice).side), list(on));
    on.slice(0, -1).forEach((s, i) => { const lasts = on[i + 1].at - s.at; assert.ok(lasts >= 52 && lasts <= 64.5, `seed ${seed}: ${list(on)}`); });
  }
});

test('a second of work with 200 bodies takes under 2 ms', () => {
  const souls: Town['souls'] = {}, facts: Fact[] = [];
  for (let i = 0; i < 200; i++) { souls[`b${i}`] = [(i % 20) * 9 + (i % 2), Math.floor(i / 20) * 12]; if (i % 4 === 0) facts.push(...talk([`b${i}`, `b${i + 1}`], every(7, i % 7, 90))); else if (i % 4 === 2) facts.push(activity([`b${i}`, `b${i + 1}`], 0)); }
  const w = world({ souls, facts }), bodies = Object.entries(souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]], activity: 'idle' })), took: number[] = [];
  // (the facts are asked beforehand: their own work is not the director's)
  const h = w.facts.happenings, held = new Map<number, [Happening[], Over[]]>(); for (let t = 0; t <= 60; t += .5) held.set(t, [h.now(t * S), h.over((t - 30) * S, t * S)]);
  Object.assign(h, { now: (us: number) => held.get(us / S)![0], over: (_: number, us: number) => held.get(us / S)![1] });
  const d = new Newsroom(1, () => w, new WorldDirector(1));
  for (let n = 0; n < 5; n++) for (let t = 0; t < 60; t++) { const from = performance.now(); for (let k = 0; k < 4; k++) d.choose({ bodies, landmarks: [], speaking: new Map(), now: 1000 + t + k / 4, us: (t + k / 4) * S } as unknown as DirectorInput); took.push(performance.now() - from); }
  // (the quickest tenth of five minutes: what the work costs once the code is warm, not what else the machine does meanwhile)
  took.sort((a, b) => a - b); assert.ok(took[30] < 2, `a second took ${took[30].toFixed(2)} ms, the middle one ${took[150].toFixed(2)}`);
});

test('several who go on and one alone: the several for about a minute, the one for 25 s at least, nobody in between for one who has just begun something', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0] }, facts = [activity(['ann', 'bob'], 0, 400), works('dee', -200, 500, 'easel'), works('cid', 20, 26, 'drum')];
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, facts, views: 3 }, seed, 390), from = on.findIndex((s) => s.who === 'ann+bob');
    assert.ok(on[from].at <= 26, list(on)); on.slice(from, -1).forEach((s, i, l) => { const lasts = (l[i + 1] ?? on.at(-1)!).at - s.at; assert.equal(s.who, i % 2 ? 'dee' : 'ann+bob', `seed ${seed}: ${list(on)}`); assert.ok(lasts >= (i % 2 ? 25 : 46) && lasts <= 61, `seed ${seed}: ${list(on)}`); });
  }
});

test('when a group ends, another that still goes on is gone back to before one alone', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [81, 0], eve: [82, 0], fay: [160, 0], gus: [240, 0] }, facts: [activity(['ann', 'bob'], 0), activity(['cid', 'dee', 'eve'], 20, 75), works('fay', 10, 400, 'drum'), works('gus', 60, 400, 'easel')] };
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch(town, seed, 200), three = on.findIndex((s) => s.who === 'cid+dee+eve');
    assert.ok(three >= 0 && on.filter((s) => s.at > on[three].at && s.at < 120).every((s) => s.who === 'ann+bob' || on.find((x) => x.at > s.at)!.at - s.at <= 47), `seed ${seed}: ${list(on)}`);
    assert.equal(at(on, 199).who, 'ann+bob', `seed ${seed}: ${list(on)}`);
  }
});

/** How long somebody was off screen at most, while they did something from `from` to `to`. */
const unseen = (on: Shown[], id: string, from: number, to: number) => { let most = 0, last = from; on.forEach((s, i) => { if (s.who.split('+').includes(id) && s.at < to) { most = Math.max(most, s.at - last); last = Math.max(from, on[i + 1]?.at ?? to); } }); return Math.max(most, to - last); };
test('one who works alone is not forgotten among several who talk on and on: shown for a while where a scene ends or has had its time, before a group seen already', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [61, 0], eve: [120, 0], fay: [121, 0], pat: [200, 0] };
  // (at work with their hands all the time, or with one touch and then only standing there)
  for (const still of [false, true]) for (const pauses of [false, true]) {
    const lines = (from: number) => every(5, from, 1800).filter((t) => !pauses || t % 90 < 60), facts = [...talk(['ann', 'bob'], lines(0)), ...talk(['cid', 'dee'], lines(1)), ...talk(['eve', 'fay'], lines(2)), { ...works('pat', -100, 1900, 'easel'), still }];
    for (let seed = 1; seed <= 4; seed++) {
      const on = watch({ souls, facts, views: 3 }, seed, 1800, { fps: 4 }), visits = on.filter((s) => s.who === 'pat');
      assert.ok(unseen(on, 'pat', 0, 1800) <= 350, `seed ${seed}, ${unseen(on, 'pat', 0, 1800)} s: ${list(on)}`);
      // (who only stands there may also be shown in a silence of the others, and is left when they go on)
      visits.forEach((v, i) => { const next = on.find((s) => s.at > v.at), before = i ? on[on.indexOf(visits[i - 1]) + 1].at : 0; if (next && !(still && v.at - before < RULES.wait)) assert.ok(next.at - v.at >= RULES.still[0], list(on)); });
      for (const id of ['ann', 'cid', 'eve']) assert.ok(unseen(on, id, 0, 1800) <= 360, `seed ${seed}: ${id} ${unseen(on, id, 0, 1800)}`);
    }
  }
});

test('nor where slow talks take turns, or groups that begin and end: who works alone, or only stands at their work, is shown about every four minutes, for the time of a still scene', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [81, 0], pat: [300, 0] }, groups = [0, 1, 2, 3].map((g) => ['a', 'b', 'c'].slice(0, 2 + g % 2).map((x, i) => { souls[x + g] = [g * 50 + i, 200]; return x + g; }));
  const talks = [...talk(['ann', 'bob'], every(14, 0, 1200)), ...talk(['cid', 'dee'], every(15, 5, 1200))], change = groups.flatMap((who, g) => every(80, g * 20, 1200).map((t) => activity(who, t, t + 60)));
  for (const others of [talks, change]) for (const still of [false, true]) for (let seed = 1; seed <= 4; seed++) {
    const on = watch({ souls, facts: [...others, { ...works('pat', -30, 1250, 'bench'), still }], views: 3 }, seed, 1200, { fps: 4 }), most = unseen(on, 'pat', 0, 1200); assert.ok(most <= RULES.wait + 60, `seed ${seed}: ${most} s: ${list(on)}`);
    on.forEach((s, i) => { if (s.who === 'pat' && on[i + 1]) assert.ok(on[i + 1].at - s.at >= RULES.still[0], `seed ${seed}: ${list(on)}`); });
  }
});

test('who only stands at their work and has waited too long comes next, but takes no still picture its time', () => {
  const souls: Town['souls'] = {}, facts = [0, 1, 2].map((k): Fact => { souls['w' + k] = [k * 50, 300]; return { ...works('w' + k, -200 + k * 7, 500, 'bench' + k), still: true }; }); for (let k = 0; k < 30; k++) souls['i' + k] = [k * 40, 0];
  for (let seed = 1; seed <= 4; seed++) {
    const on = watch({ souls, facts }, seed, 400, { fps: 4 }); assert.ok(on.some((s, i) => i && s.who[0] === 'w' && on[i - 1].who[0] === 'i'), list(on));
    on.forEach((s, i) => { if (on[i + 1]?.who[0] === 'w') assert.ok(on[i + 1].at - s.at >= RULES.still[0], `seed ${seed}: ${list(on)}`); });
  }
});

test('several who have joined for something are on screen when it begins; an invitation nobody comes to moves no camera', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0], eve: [240, 0] }, walks = (who: string, from: number, end: number): Fact => ({ what: 'walk', who: [who], from, end });
  for (let seed = 1; seed <= 20; seed++) for (const begins of [33, 36.5, 41]) {
    const on = watch({ souls, facts: [walks('ann', 20, begins), walks('bob', 20, begins), { ...activity(['ann', 'bob'], 20, 90), begun: begins }, walks('cid', 5, 70), walks('dee', 10, 70)], views: 3 }, seed, 60);
    assert.ok(at(on, begins).who.includes('ann') || at(on, begins).who.includes('bob'), `seed ${seed}, begins at ${begins}: ${list(on)}`);
    const asks = every(20, 0, 300).map((t): Fact => ({ what: 'offer', who: ['cid', 'dee', 'eve'], from: t, end: t + 20 })), cid: Fact[] = [walks('ann', 0, 300)], said = (f: Fact[]) => list(watch({ souls, facts: f, views: 3 }, seed, 300, { fps: 4 }));
    if (begins === 33) assert.equal(said([...cid, ...asks]), said(cid));
  }
});

test('one who sits at a thing is busy by what they do, not by what the thing is called', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [80, 0] }, sits = (target: string): Fact[] => [{ what: 'act', who: ['ann'], from: 0, begun: 0, end: .6, target }, { what: 'seat', who: ['ann'], from: .6, begun: .6, target }];
  for (const target of ['piano-bench', 'drum_kit', 'stool']) {
    watch({ souls, facts: sits(target) }, 1, 40, { each: (t, c) => { if (t > 1 && c!.kind === 'subjects') assert.equal(c!.label, 'idle'); } });
    let label = ''; watch({ souls, facts: [...sits(target), { what: 'move', who: ['ann'], from: 5, end: 40 }] }, 1, 30, { each: (_t, c) => { label = c!.label; } }); assert.equal(label, 'busy');
  }
});

test('one at a bench who touches it once and then only stands there is left like any still scene, however long the act goes on; with a blow every few seconds they are stayed with', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [80, 0], cid: [160, 0] }, touch = (t: number): Fact => ({ what: 'move', who: ['ann'], from: t, end: t + 1, known: true, limbs: ['souls:hand-left'] });
  for (let seed = 1; seed <= 10; seed++) for (const more of [[], [works('bob', -100, 200, 'easel')]]) {
    // (the act begins while they are on screen: nobody else is lively before)
    const on = (touches: number[]) => watch({ souls, facts: [{ ...works('ann', 0, 60, 'bench'), still: true }, ...touches.map(touch), ...more.map((f) => ({ ...f, from: 4, begun: 4 }))], views: 3 }, seed, 60);
    const once = on([0]), first = once.findIndex((s) => s.who === 'ann'), left = (once[first + 1]?.at ?? 60) - Math.max(once[first].at, 1); assert.ok(left >= 6 && left <= 8 + RULES.still[1] + .5, `seed ${seed}: ${left}, ${list(once)}`);
    const blows = on(every(5, 0, 60)), from = blows.findIndex((s) => s.who === 'ann'); assert.ok((blows[from + 1]?.at ?? 60) - blows[from].at >= 25, `seed ${seed}: ${list(blows)}`);
  }
});

test('of an act its beginning, its end and every movement of the body count as something that happens, the time between them does not', () => {
  const at = (facts: Fact[], t: number) => new Scenes().at(world({ souls: { ann: [0, 0] }, facts }).facts.happenings, t, [{ id: 'ann', node: 'ann', p: [0, 0, 0], ride: null, asleep: false }])[0].stirred;
  const act: Fact = { ...works('ann', 10, 50, 'bench'), still: true }, touch = (limb: string): Fact => ({ what: 'move', who: ['ann'], from: 30, end: 31, known: true, limbs: [limb] });
  for (const [t, last] of [[15, 10], [29, 10], [49, 10], [50.5, 50], [60, 50]]) assert.equal(at([act], t), last, `${t} s`);
  for (const [t, last] of [[29, 10], [30.5, 30.5], [40, 31], [55, 50]]) assert.equal(at([act, touch('souls:hand-left')], t), last, `${t} s, with a touch`);
  assert.equal(at([act, touch('souls:eyes')], 40), 10, 'a look is no movement');
  // (in company one short touch is not enough: only what fills enough of the time)
  const two = [{ ...activity(['ann', 'bob'], 0, 100), still: true }, act, touch('souls:hand-left')], beside = new Scenes().at(world({ souls: { ann: [0, 0], bob: [1, 0] }, facts: two }).facts.happenings, 40, ['ann', 'bob'].map((id, i) => ({ id, node: id, p: [i, 0, 0] as const, ride: null, asleep: false })));
  assert.deepEqual(beside.map((s) => [s.core.length, s.stirred]), [[2, 10]], 'in company');
});

test('lively is what moves or is said, whatever it is called: a circle that only looks on, sits together or shifts in its seats is still; dancers, a teller, and who works are not', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [81, 0], eve: [160, 0], fay: [240, 0] }, who = ['ann', 'bob'], sit: Fact = { ...activity(who, -100, 400), still: true }, move = (id: string, from: number, end: number, limbs?: string[]): Fact => ({ what: 'move', who: [id], from, end, ...(limbs ? { limbs } : {}) });
  const first = (facts: Fact[], seed: number) => { const on = watch({ souls: { ann: souls.ann, bob: souls.bob, eve: souls.eve, fay: souls.fay }, facts, views: 3 }, seed, 40); return on[0].who === 'ann+bob' ? on[1]?.at ?? Infinity : NaN; };
  for (let seed = 1; seed <= 10; seed++) {
    for (const extra of [[], [move('ann', -50, 300, ['souls:eyes']), move('bob', -50, 300, ['souls:eyes'])], [move('eve', 3, 3.8), { what: 'walk', who: ['fay'], from: -30, end: -20 } as Fact]]) { const left = first([sit, ...extra], seed); assert.ok(Number.isNaN(left) || left >= 8 && left <= 14.5, `${seed}: ${left}`); }
    for (const extra of [[move('ann', -50, 300, ['souls:leg-left'])], [move('bob', -50, 300, ['souls:voice', 'souls:hand-left'])], talk(who, every(5, 0, 60))]) assert.equal(first([sit, ...extra], seed), Infinity);
  }
});

test('four at a table: one who only sips now and then leaves it still, and the others elsewhere are shown within a minute; one at work while three watch is stayed with', () => {
  const four = { ann: [0, 0], bob: [1.2, 0], cid: [0, 1.2], dee: [1.2, 1.2] } as const, else_ = { eve: [60, 45], fay: [61.5, 45], gus: [0, 90], hal: [90, 0] } as const, who = Object.keys(four), table: Fact = { ...activity(who, -500), still: true };
  const now_and_then = (id: string, n: number, len: number, from = -40): Fact[] => every(n, from, 600).map((t) => ({ what: 'move', who: [id], from: t, end: t + len }));
  const stays = (facts: Fact[], seed: number) => { const on = watch({ souls: { ...four, ...else_ }, facts: [table, ...facts] }, seed, 300, { fps: 10 }), out: number[] = []; let other = Infinity;
    on.forEach((s, i) => { if (s.who === who.join('+')) { if (on[i + 1]) out.push(on[i + 1].at - s.at); } else other = Math.min(other, s.at); }); return { mean: out.reduce((a, b) => a + b, 0) / out.length, most: Math.max(...out), other, on }; };
  for (let seed = 1; seed <= 10; seed++) {
    for (const facts of [[], now_and_then('ann', 10, 1.5), now_and_then('ann', 30, 1.5), [...now_and_then('ann', 20, 1.5), ...now_and_then('cid', 20, 1.5, -30)]]) { const x = stays(facts, seed); assert.ok(x.other < 60 && x.most < 20 && x.mean < 16, `${seed}: ${x.mean}, ${list(x.on)}`); }
    // (at work with one long act, or blow after blow; and a dance that pauses)
    for (const facts of [[works('ann', -30, 600, 'easel')], now_and_then('ann', 2, 1.5), [...now_and_then('ann', 15, 10), ...now_and_then('bob', 15, 10)]]) { const x = stays(facts, seed); assert.ok(x.on[0].who === who.join('+') && (x.on[1]?.at ?? 300) >= 25, `${seed}: ${list(x.on)}`); }
  }
});

test('two talk with long pauses and the rest only stand there: nobody comes back into the middle of a line, and once the talk is over the others are shown', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [60, 0], dee: [0, 60] };
  for (let seed = 1; seed <= 20; seed++) {
    let x = seed * 7919; const at: [number, number][] = []; for (let t = 1; t < 200;) { x = (x * 16807) % 2147483647; at.push([t, t + 2]); t += 8 + 13 * (x % 1000) / 1000; }
    const lines = talk(['ann', 'bob'], at.map(([a]) => a)), over = at.at(-1)![1], on = watch({ souls, facts: lines }, seed, 400);
    let left = false; on.forEach((s) => { if (s.at > over) return; if (s.who !== 'ann+bob') left = true; else if (left) assert.ok(!at.some(([a, b]) => s.at > a + 1 && s.at < b), `${seed}: ${list(on)}`); });
    for (const id of ['cid', 'dee']) assert.ok(on.some((s) => s.who === id && s.at > over && s.at < over + 60), `${seed}, over at ${over}: ${list(on)}`);
  }
});

test('one Soul alone, and a town view that showed nobody: the views come back within a minute, so that it is no single picture for minutes', () => {
  for (let seed = 1; seed <= 10; seed++) { const on = watch({ souls: { ann: [0, 0] }, facts: [], views: 3 }, seed, 120, { each: (t, _c, d) => { if (t === 0) d.restViews(1000); } }); assert.ok(on.some((s) => s.choice.kind === 'landmark' && s.at < 60), `${seed}: ${list(on)}`); }
});

test('one Soul alone of whom no other side is found (no cut comes): a town view after two of its times, not one picture for minutes', () => {
  for (let seed = 1; seed <= 10; seed++) { let view = false; const on = watch({ souls: { ann: [0, 0] }, facts: [], views: 3 }, seed, 200, { each: (t, c, d) => { const v = c!.kind === 'landmark'; if (v !== view) { view = v; d.noteCut(1000 + t); } } }); let from = 0;
    on.forEach((s, i) => { if (s.choice.kind !== 'landmark') return; assert.ok(s.at - from <= 30, `${seed}: ${list(on)}`); from = on[i + 1]?.at ?? 200; }); assert.ok(from > 150, list(on)); }
});

test('how much of the time somebody moved: movements at once count once, and between the two bounds nothing goes to and fro', () => {
  assert.equal(share([[-20, -12], [0, 2], [1, 3], [9, 14]], 10), .4); assert.equal(share([], 5), 0);
  let on = false, turns = 0; for (let t = 0; t <= 120; t += .5) { const is = lively(share(every(5, -20, t).map((x) => [x, Math.min(t, x + 1.8)] as const), t), on); if (is !== on) turns++; on = is; } assert.equal(turns, 0);
  assert.ok(lively(LIVELY, false) && lively(STILL + .01, true) && !lively(LIVELY - .01, false) && !lively(STILL, true));
});

test('a still scene that comes to life while it is on screen is stayed with; who passes by gives it none', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [2, 0], dee: [160, 0], eve: [240, 0] };
  for (let seed = 1; seed <= 20; seed++) for (const at of [3, 7]) {
    const on = watch({ souls: { ann: souls.ann, bob: souls.bob, dee: souls.dee }, facts: talk(['ann', 'bob'], every(4, at, 90)), views: 3 }, seed, 40);
    if (on[0].who === 'ann+bob') assert.equal(on.length, 1, `${seed}: ${list(on)}`);
    const by = watch({ souls: { ann: souls.ann, cid: souls.cid, dee: souls.dee }, facts: [{ what: 'walk', who: ['cid'], from: -5, end: 1 }, { what: 'walk', who: ['cid'], from: at, end: at + 2 }] }, seed, 40).find((s, i) => i > 0 && s.at > 14.5);
    assert.ok(by, 'another scene comes');
  }
});

test('no scene is left as it comes to life: somebody speaks again just when its time is up, or has just begun to work', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0] }, two = talk(['ann', 'bob'], every(5, 0, 44)); let n = 0;
  for (let seed = 1; seed <= 40; seed++) for (const again of [51, 52.5, 54]) {
    const on = stays(watch({ souls: { ...souls, dee: [81, 0] }, facts: [...two, ...talk(['ann', 'bob'], [again, again + 4, again + 8])] }, seed, 110));
    if (on[0].who === 'ann+bob' && on[1].at > again + .5) { n++; assert.ok(on[1].at >= again + 6, `${seed}, again at ${again}: ${list(on)}`); }
  }
  assert.ok(n >= 10, `${n} cases`);
  for (let seed = 1; seed <= 20; seed++) for (const from of [7.6, 9.6, 11.6]) {
    const on = watch({ souls: { ann: souls.ann, cid: souls.cid }, facts: [works('ann', from, 60, 'easel')], views: 2 }, seed, 40);
    if (on[0].who === 'ann' && on[1]?.at !== undefined) assert.ok(on[1].at < from + .5, `${seed}, begins at ${from}: ${list(on)}`);
  }
});

test('nobody does anything: everybody has a turn before anybody has a second one within a minute, no picture comes twice in a row, a sleeper only where all sleep and never one afloat', () => {
  const souls: Town['souls'] = Object.fromEntries(Array.from({ length: 7 }, (_, i) => [`s${i}`, [i * 60, 0] as const]));
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, facts: [], views: 3 }, seed, 600), was = new Map<string, number>(), all = Object.keys(souls);
    on.forEach((s, i) => { if (i) assert.notEqual(s.who, on[i - 1].who, list(on)); if (s.choice.kind !== 'subjects') return; const again = was.get(s.who); if (again !== undefined && s.at - again < 60) assert.ok(all.every((id) => was.has(id) && s.at - was.get(id)! < 75), `${seed}: ${list(on)}`); was.set(s.who, on[i + 1]?.at ?? 600); });
  }
  const asleep = (ids: string[], wet: string[], n: number) => { const w = world({ souls, facts: [] }), d = new Newsroom(3, () => w, new WorldDirector(3)), out: string[] = [];
    for (let i = 0; i < 4 * 300; i++) { const c = d.choose({ bodies: Object.entries(souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]], activity: 'idle', inWater: wet.includes(id) })), asleep: new Set(ids), landmarks: Array.from({ length: n }, (_, k) => ({ id: `v${k}`, label: 'v', target: [k, 0, 0], eye: [k, 9, 9] })), speaking: new Map(), now: 1000 + i / 4, us: i / 4 * S } as unknown as DirectorInput); const who = c?.kind === 'subjects' ? c.focus : c?.key ?? 'nothing'; if (who !== out.at(-1)) out.push(who); } return out; };
  const some = asleep(['s0', 's1', 's2', 's3'], ['s4'], 2); assert.ok(some.every((x) => /^s[56]|^landmark/.test(x)) && some.includes('s5') && some.includes('s6'), some.join());
  const night = asleep(Object.keys(souls), ['s4'], 3); assert.ok(night.every((x, i) => /^landmark/.test(x) || /^landmark/.test(night[i - 1]) && /^landmark/.test(night[i - 2])) && !night.includes('s4') && night.some((x) => /^s/.test(x)), night.join());
});

test('a small quiet world with one view and one Soul: the Soul is never away for long, and never the same picture twice', () => {
  for (const views of [0, 1]) for (let seed = 1; seed <= 20; seed++) {
    let key = ''; const on = watch({ souls: { ann: [0, 0] }, facts: [], views }, seed, 600, { each: (t, c, d) => { if (c!.key !== key) { key = c!.key; d.noteCut(1000 + t); } } }); let away = 0;
    on.forEach((s, i) => { const to = on[i + 1]?.at ?? 600; if (s.who !== 'ann') { away += to - s.at; assert.ok(to - s.at <= 12.5); } else if (i && on[i - 1].who === 'ann') assert.ok((s.choice as SubjectChoice).side, list(on)); if (i < on.length - 1) assert.ok(to - s.at >= 8 && to - s.at <= 14.5, list(on)); });
    assert.ok(away <= 240, `${away} s away`);
  }
});

test('while anybody does something no town view comes on, and one that is on goes at once; one who walks alone is stayed with', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [80, 0], cid: [160, 0] }, bouts = [[0, 70], [95, 180], [200, 260], [300, 420]], walks = bouts.map(([from, end]): Fact => ({ what: 'walk', who: ['ann'], from, end }));
  for (const facts of [walks, [works('ann', 0, 420, 'easel')]]) for (let seed = 1; seed <= 10; seed++) {
    let seen = 0, busy = 0; const on = watch({ souls, facts, views: 4 }, seed, 420, { fps: 4, each: (t, c) => { if (!bouts.some(([from, end]) => t >= from + 6.5 && t < end)) return; busy++; assert.notEqual(c!.kind, 'landmark', `seed ${seed} at ${t}`); seen += +(c!.kind === 'subjects' && c!.members.includes('ann')); } });
    assert.ok(seen / busy > .56, `seed ${seed}: ${(100 * seen / busy).toFixed(0)} %: ${list(on)}`);
  }
});

test('no scene is left while the camera goes round it, nor before it has stood for 3 s', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [80, 0], dee: [82, 0] }, facts: [activity(['ann', 'bob'], 0, 24), activity(['cid', 'dee'], 22)] };
  for (const ends of [26, 29]) {
    const on = watch(town, 1, 40, { each: (t, _c, d) => { if (t >= 20 && t <= ends) d.noteMove!(1000 + t); } }), cut = on.find((s) => s.who === 'cid+dee')!.at;
    if (on[0].who === 'ann+bob') assert.ok(cut >= ends + 3 && cut <= ends + 4, `${list(on)}`);
  }
});

test('a cut waits for a line that ends within 4 s, but not for one where something worth twice as much goes on', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [81, 0], eve: [82, 0] }, many = Object.fromEntries(Array.from({ length: 8 }, (_, i) => [`m${i}`, [80 + i % 4, i >> 2] as const]));
  const lines = every(4, 1, 200).map((t, i) => line(i % 2 ? 'ann' : 'bob', i % 2 ? 'bob' : 'ann', t, t + 3.4)), said: Fact = { what: 'talk', who: ['ann', 'bob'], from: 0, end: 200 }; let n = 0;
  for (let seed = 1; seed <= 20; seed++) {
    const cut = watch({ souls, facts: [...lines, said, activity(['cid', 'dee', 'eve'], 13), ...['cid', 'dee', 'eve'].map((id): Fact => ({ what: 'move', who: [id], from: 13, end: 200 }))] }, seed, 110).find((s, i) => i > 0 && s.who === 'cid+dee+eve');
    if (cut) { n++; const into = (cut.at - 1) % 4; assert.ok(into >= 3.4 || into < .3, `seed ${seed}: ${cut.at}`); }
  }
  assert.ok(n >= 20, `${n} cuts`);
  const alone = every(5, 0, 200).map((t): Fact => ({ what: 'move', who: ['ann'], from: t + .4, end: t + 5, known: true })), late = (who: string[]) => watch({ souls: { ann: [0, 0], ...many }, facts: [works('ann', 0, 200, 'drum'), ...alone, activity(who, 21.5)] }, 1, 40)[1].at;
  assert.ok(late(Object.keys(many)) <= 22, `${late(Object.keys(many))}`);
});

test('what could not be filmed is tried again after 40 s; after a jump in time all begins anew', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [2, 0], cid: [80, 0] }, facts: [activity(['ann', 'bob'], 0)] };
  {
    let done = false; const on = watch(town, 1, 120, { each: (t, c, d) => { if (!done && t > 3 && c!.kind === 'subjects' && c!.members.includes('ann')) { done = true; d.reject(c!.key, 1000 + t, true); } } });
    const back = on.findIndex((s, i) => i > 0 && s.who === 'ann+bob'); assert.ok(back > 0 && on[back].at >= 43 && on[back].at <= 52, `${list(on)}`);
    const w = world(town), d = new Newsroom(1, () => w, new WorldDirector(1)), ask = (t: number, now: number) => d.choose({ bodies: Object.entries(town.souls).map(([id, p]) => ({ id, p: [p[0], 0, p[1]], activity: 'idle' })), landmarks: [], speaking: new Map(), now, us: t * S } as unknown as DirectorInput) as SubjectChoice;
    const first = ask(50, 1000).key; assert.equal(ask(52, 1002).key, first); for (const to of [10, 4000]) { const c = ask(to, 1003); assert.ok(c.why === 'opening', `to ${to}: ${c.why}`); }
  }
});

test('how long: idle Souls 8 to 14 s, a town view 8 to 12 s and one after three of them at the latest, none for five minutes once views rest', () => {
  const souls: Town['souls'] = Object.fromEntries(Array.from({ length: 12 }, (_, i) => [`s${i}`, [i * 60, 0] as const]));
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, facts: [], views: 6 }, seed, 400); let idle = 0;
    on.slice(0, -1).forEach((s, i) => { const lasts = on[i + 1].at - s.at, view = s.choice.kind === 'landmark'; idle = view ? 0 : idle + 1; assert.ok(idle <= 3 && lasts >= 8 && lasts <= (view ? 12.5 : 14.5), list(on)); });
    assert.ok(!watch({ souls, facts: [], views: 6 }, seed, 299, { fps: 4, each: (t, _c, d) => { if (t === 0) d.restViews(1000); } }).some((s) => s.at > 25 && s.choice.kind === 'landmark'));
  }
});

test('where a scene ends: the clearly better one, and not one that is over in a moment', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0], eve: [161, 0], fay: [240, 0], gus: [241, 0], hal: [242, 0], ida: [243, 0], pat: [320, 0] };
  for (let seed = 1; seed <= 20; seed++) {
    const next = (facts: Fact[], from: number) => watch({ souls, facts }, seed, from + 4, { mine: ['ann'] }).find((s) => s.at >= from)?.who, first = activity(['ann', 'bob'], 0, 14);
    assert.equal(next([first, { what: 'move', who: ['cid'], from: 11, end: 18, known: true }, works('pat', 11, 90, 'drum')], 14), 'pat');
    assert.equal(next([first, activity(['dee', 'eve'], 12), activity(['fay', 'gus', 'hal', 'ida'], 12)], 14), 'fay+gus+hal+ida');
  }
});

test('several are several still when one of them stops a moment before the others; a talk the camera has just come to is given its time though it falls silent', () => {
  const souls: Town['souls'] = { ann: [0, 0], bob: [1, 0], cid: [80, 0], dee: [160, 0], eve: [161, 0], fay: [162, 0], gus: [240, 0] };
  for (let seed = 1; seed <= 10; seed++) {
    const end = watch({ souls, facts: [works('ann', 0, 44, 'oven'), works('bob', 0, 40, 'sink'), works('cid', -100, 200, 'easel'), works('gus', -100, 200, 'drum')] }, seed, 60, { mine: ['ann'] }), left = end.find((s, i) => i > 0 && end[i - 1].who.includes('ann'));
    assert.ok(left && left.at >= 44, `seed ${seed}: ${list(end)}`);
    const on = stays(watch({ souls, facts: [...talk(['ann', 'bob'], every(4, 0, 60)), activity(['dee', 'eve', 'fay'], 8)] }, seed, 90));
    on.forEach((s, i) => { if (s.who === 'ann+bob' && on[i + 1]?.at > 60) assert.ok(on[i + 1].at >= Math.max(68, s.at + 13.4), `seed ${seed}: ${list(on)}`); });
  }
});

test('a page opened in the middle of a drive: the two in the car are one scene, and stayed with for about a minute while others walk or work alone', () => {
  const town: Town = { souls: { ann: [0, 0], bob: [.8, 0], cid: [80, 0], dee: [160, 0] }, in: { ann: 'car', bob: 'car' }, views: 3, facts: [{ what: 'walk', who: ['cid'], from: -20, end: 200 }, works('dee', -100, 300, 'easel')] };
  for (let seed = 1; seed <= 10; seed++) { const on = watch(town, seed, 200); assert.equal(on[0].who, 'ann+bob'); assert.ok(on[1].at >= 46 && on[1].at <= 61, `seed ${seed}: ${list(on)}`); assert.equal(on[2].who, 'ann+bob'); }
});

test('#10948: a ride is left after about a minute too where the others only stand there, and come back to; with nobody else it goes on from another side', () => {
  const souls: Town['souls'] = { ann: [0, 0], cid: [80, 0], dee: [160, 0] };
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls, in: { ann: 'car' }, facts: [], views: 2 }, seed, 400), rides = on.flatMap((s, i) => s.who === 'ann' && on[i + 1] ? [on[i + 1].at - s.at] : []);
    assert.ok(rides.length >= 3 && Math.max(...rides) <= 61, `seed ${seed}: ${list(on)}`); for (const id of ['cid', 'dee']) assert.ok(on.some((s) => s.who === id), `${id}, seed ${seed}: ${list(on)}`);
    assert.ok(on.every((s, i) => !i || s.who !== on[i - 1].who), `nor the ride twice running, seed ${seed}: ${list(on)}`);
    const alone = watch({ souls: { ann: [0, 0] }, in: { ann: 'car' }, facts: [], views: 2 }, seed, 200); assert.ok(alone.length >= 3 && alone.slice(1).every((s) => (s.choice as SubjectChoice).side), list(alone));
  }
});

test('nor does the list of what was left grow in a quiet world, where nobody does anything for hours', () => {
  let n = 0; watch({ souls: { ann: [0, 0], cid: [60, 0], dee: [120, 0] }, facts: [], views: 3 }, 1, 6 * 3600, { fps: 2, each: (_t, _c, d) => { n = Math.max(n, (d as unknown as { left: unknown[] }).left.length); } });
  assert.ok(n > 5 && n < 250, `${n}`);
});
test('a page that stays open for a day keeps nothing of Souls who have long gone', () => {
  let bodies: { id: string; p: number[]; activity: string }[] = [], now: Happening[] = [];
  const facts = { version: 1, of: () => ({ soul: 'some', ride: { id: 'boat', moving: true } }), at: () => null, happenings: { to: 0, now: () => now, over: () => [] } } as unknown as WorldFacts, nodeOf = new Map<string, string>();
  const d = new Newsroom(1, () => ({ facts, nodeOf }), new WorldDirector(1));
  const kept = () => { let n = 0; const count = (o: object) => { for (const v of Object.values(o)) if (v instanceof Map || v instanceof Set || Array.isArray(v)) n += v instanceof Map || v instanceof Set ? v.size : v.length; else if (v?.constructor?.name === 'Scenes') count(v); }; count(d); return n; };
  let early = 0;
  for (let m = 0; m < 1440; m++) {
    const ids = Array.from({ length: 6 }, (_, i) => `s${m}-${i}`); nodeOf.clear(); for (const id of ids) nodeOf.set(id, id); bodies = ids.map((id, i) => ({ id, p: [i % 2 + 30 * (i >> 1), 0, 0], activity: 'idle' }));
    now = [0, 2, 4].map((i): Happening => ({ id: `t${m}-${i}`, what: 'talk', name: null, who: [ids[i], ids[i + 1]], target: null, since: m * 60 * S, begun: null, ends: { sure: 'open', at: null, by: null }, ended: null }));
    for (let t = m * 60; t < m * 60 + 60; t += 2) d.choose({ bodies, landmarks: [], speaking: new Map(), now: t, us: t * S } as unknown as DirectorInput);
    if (m === 20) early = kept();
  }
  assert.ok(kept() <= 1.5 * early, `${early} after 20 minutes, ${kept()} after a day`);
});

/** The pictures a scene gets when each is kept on screen for `keeps` s, as the hold does. */
function pictures(o: { stays: boolean; keeps?: number; acts?: (t: number) => string[] | undefined; speaks?: (t: number) => string[]; people?: string[]; /** Told of each picture as it comes on screen. */ shows?: (x: string) => void; /** No picture from near shows a face. */ blank?: boolean }, to = 240): string[] {
  const people = o.people ?? ['ann', 'bob'], group = { id: 'g', age: 0, cast: people, members: people }, s = new Sequences(3), out: string[] = []; let on: unknown = null, since = 0, cut = 0;
  for (let t = 0; t < to; t += .1) {
    const choice = { key: 'k', focus: 'ann', members: people, tier: 1, ...(o.stays ? { stays: true as const, held: t - since, acts: [...o.speaks?.(t) ?? [], ...o.acts?.(t) ?? []] } : {}) };
    const next = () => s.next(t, choice, { ...group, age: t }, cut, 0, () => true, [], { speaking: new Map(people.map((id) => [id, t])) }); let b = next(); if ('kind' in b && b.kind === 'member' && o.blank) { s.faceless(); b = next(); } if (!('kind' in b)) continue;
    if (on === null || t - since >= (o.keeps ?? 15) + (out.at(-1)?.startsWith('scene') ? 15 : 0)) { if (b !== on) cut = t; const x = `${b.kind} ${b.scale}${b.kind === 'member' ? ' ' + b.lead : ''}`; if (b !== on) { out.push(x); o.shows?.(x); } on = b; since = t; }
  }
  return out;
}
test('a scene its director stays with: all of them, near on who speaks or acts, all of them again; every picture made is seen', () => {
  for (const keeps of [14.1, 15]) {
    const on = pictures({ stays: true, keeps, people: ['ann', 'bob', 'cid'], speaks: (t) => [['ann', 'bob', 'cid'][Math.floor(t / 25) % 3]] });
    assert.ok(on.length >= 5, on.join()); assert.equal(on[0], 'scene W'); assert.ok(on.some((x) => x.startsWith('member C')), on.join());
    on.forEach((x, i) => { if (i) assert.ok(x.startsWith('scene') || on[i - 1].startsWith('scene'), `all of them every second time at least: ${on.join()}`); });
    const near = on.filter((x) => x.startsWith('member')); assert.equal(new Set(near.slice(0, 2)).size, Math.min(2, near.length), near.join());
  }
  // (kept on screen for longer than somebody speaks: who has fallen silent meanwhile is not gone near to any more)
  let said = ''; const turns = (t: number) => said = ['ann', 'bob', 'cid'][Math.floor(t / 20) % 3], late: string[] = [];
  pictures({ stays: true, keeps: 30, people: ['ann', 'bob', 'cid'], speaks: (t) => [turns(t)], shows: (x) => late.push(`${x}|${said}`) });
  assert.ok(late.length >= 5 && late.every((x) => { const [shown, says] = x.split('|'); return !shown.startsWith('member') || shown.endsWith(says); }), late.join());
  assert.ok(pictures({ stays: true, speaks: (t) => t > 28 && t < 30 ? ['ann'] : [], keeps: 17 }).every((x) => x.startsWith('scene')), 'her last word is over before the picture comes');
  assert.ok(pictures({ stays: true, speaks: () => ['ann'], blank: true }).every((x) => x.startsWith('scene')), 'no face, no picture from near');
  assert.ok(pictures({ stays: true, acts: (t) => t > 10 ? ['bob'] : undefined }).includes('member C bob'), 'who moved just now');
  assert.ok(pictures({ stays: true }).every((x) => x.startsWith('scene')), 'nobody speaks or acts: nobody is gone near to');
  assert.equal(pictures({ stays: false })[0], 'soul M', 'automatic waits until they have stood together');
});

test('another turn within a group is not filmed from the side it was filmed from', () => {
  const souls = [[10, 0, 5], [12, 0, 5]], places = sideOf([11, 1.6, 11], souls), kept = (deg: number, far: number) => { const a = deg / 180 * Math.PI, p = [11 + far * Math.cos(a), 1.6, 5 + far * Math.sin(a)]; return !places.some((q) => Math.hypot(p[0] - q[0], p[1] - q[1], p[2] - q[2]) < 1.5); };
  for (const far of [3, 5, 8, 11]) { for (const by of [-40, -20, 0, 20, 40]) assert.equal(kept(90 + by, far), false, `${by} at ${far}`); for (const by of [90, 135, 180, 225, 270]) assert.equal(kept(90 + by, far), true, `${by} at ${far}`); }
});

/** A page whose Souls come and go (never the first), sleep and wake, and are known to the facts a second after they are drawn; the camera refuses a shot
 *  now and then. `awake`: those awake who have been there for two seconds. */
function restless(seed: number, each: (t: number, c: DirectorChoice | null, there: string[], awake: string[], refused: Map<string, number>) => void, refuse = 0): void {
  let x = seed * 7919 + 1; const rnd = () => { x = (x * 48271) % 2147483647; return x / 2147483647; }, n = 5, ids = Array.from({ length: n }, (_, i) => `s${i}`), spot = new Map(ids.map((id, i) => [id, [(i >> 1) * 60 + (i % 2), rnd()] as const]));
  const spells = new Map(ids.map((id, i) => { const l: number[][] = []; if (i === 0) return [id, [[0, 1e9]]]; for (let t = rnd() * 40; t < 300; t += 5 + rnd() * 60) { const e = t + 2 + rnd() * 80; l.push([t, e]); t = e; } return [id, l]; })), naps = new Map(ids.map((id, i) => [id, i === 0 ? [1e9, 1e9] : [rnd() * 300, rnd() * 300]]));
  const facts: Fact[] = []; for (let t = 0; t < 300; t += 15 + rnd() * 30) { const i = Math.floor(rnd() * n), who = rnd() < .5 && i % 2 === 0 && i + 1 < n ? [ids[i], ids[i + 1]] : [ids[i]]; facts.push(...(who.length > 1 ? rnd() < .5 ? talk(who, every(5, t, t + 20)) : [activity(who, t, t + 10 + rnd() * 60)] : [rnd() < .5 ? works(who[0], t, t + 5 + rnd() * 50, 'easel') : { what: 'walk', who, from: t, end: t + 20 } as Fact])); }
  // (who sleeps does nothing)
  const does = facts.filter((f) => !f.who.some((id) => f.from - 30 < naps.get(id)![1] && (f.end ?? 300) + 30 > naps.get(id)![0]));
  let t = 0; const w = world({ souls: Object.fromEntries(spot), facts: does }), since = (id: string) => spells.get(id)!.find(([a, b]) => a <= t && t < b)?.[0], known = w.facts.of.bind(w.facts);
  Object.assign(w.facts, { of: (id: string) => t - (since(id) ?? t) >= (since(id) === 0 ? 0 : 1) ? known(id) : null });
  const d = new Newsroom(seed, () => w, new WorldDirector(seed)), refused = new Map<string, number>();
  for (let i = 0; i < 300 * 10; i++) {
    t = i / 10; const asleep = (id: string) => { const [a, b] = naps.get(id)!; return t >= a && t < b; }, there = ids.filter((id) => since(id) !== undefined), met = there.filter((id) => since(id) === 0 || t - since(id)! >= 2);
    const bodies = there.map((id) => ({ id, p: [spot.get(id)![0], 0, spot.get(id)![1]] as const, activity: asleep(id) ? 'sleeping' : 'idle' }));
    const c = d.choose({ bodies, landmarks: [], speaking: new Map(), now: 1000 + t, us: t * S } as unknown as DirectorInput);
    each(t, c, there, met.filter((id) => !asleep(id)), refused);
    if (c?.kind === 'subjects' && rnd() < refuse) { d.reject(c.key, 1000 + t, rnd() < .5); refused.set(c.focus, t); }
  }
}

test('restless pages: something is on screen at every moment, never a Soul who has left, and one who sleeps for 6 s at most while another is awake', () => {
  for (let seed = 1; seed <= 40; seed++) for (const refuse of [0, .01]) {
    let since: number | null = null;
    restless(seed, (t, c, there, awake) => {
      assert.ok(c, `nothing: ${seed} at ${t}`); if (c?.kind !== 'subjects') return;
      assert.ok(there.includes(c.focus), `${c.focus} has left: ${seed} at ${t}, ${c.why}`);
      since = awake.length && !awake.includes(c.focus) ? since ?? t : null; assert.ok(since === null || t - since <= 6.5, `${c.focus} sleeps, ${awake} are awake: ${seed} at ${t}, ${c.why}`);
    }, refuse);
  }
});

test('whose shot the camera has just refused is not asked for again while anybody else is there; where all have been refused, the one refused longest ago comes', () => {
  let asked = 0;
  for (let seed = 1; seed <= 60; seed++) {
    let was = '', by = '';
    restless(seed, (t, c, _there, awake, refused) => {
      if (!c || c.key === was) return; was = c.key; const before = by; by = c.kind === 'subjects' ? c.focus : '';
      if (c.kind !== 'subjects' || c.why === undefined || !before) return; const at = refused.get(c.focus) ?? -Infinity; asked++;
      if (t - at < 5) assert.ok(!awake.some((id) => id !== c.focus && t - (refused.get(id) ?? -Infinity) > 39), `${seed} at ${t}: ${c.focus} again ${(t - at).toFixed(1)} s after, ${c.why}; there were ${awake}`);
    }, .01);
  }
  assert.ok(asked > 1000, `${asked}`);
  for (let seed = 1; seed <= 10; seed++) {
    const on = watch({ souls: { ann: [0, 0], bob: [80, 0], cid: [160, 0] }, facts: [] }, seed, 20, { each: (t, c, d) => { if (t > 0 && t <= 5 && t % 1 === 0) d.reject(c!.key, 1000 + t); } }), who = on.map((s) => s.who);
    assert.equal(new Set(who.slice(0, 3)).size, 3, list(on)); assert.deepEqual(who.slice(3, 6), who.slice(0, 3), list(on));
  }
});

test('half an hour among many groups: one who works alone, a pair and every group are shown in every round of a minute each; a pause of a minute does not end the wait', () => {
  for (const [n, size] of [[4, 3], [5, 2], [7, 2]]) for (const pauses of [false, true]) for (const still of [false, true]) {
    const souls: Town['souls'] = { pat: [900, 0], uma: [960, 0], vic: [961, 0] }, facts: Fact[] = [{ ...works('pat', 0, 2000, 'easel'), still }], spells = pauses ? every(180, 0, 1800).map((t) => [t, t + 120]) : [[0, 2000]];
    const groups = Array.from({ length: n }, (_, g) => Array.from({ length: size }, (_, i) => { const id = `g${g}${i}`; souls[id] = [g * 60 + i, 0]; return id; }));
    for (const [a, b] of spells) {
      groups.forEach((who, g) => { facts.push(activity(who, a, b)); for (const id of who) for (const t of every(12 + g, a + g, b)) facts.push({ what: 'move', who: [id], from: t, end: t + 6 }); });
      facts.push(...talk(['uma', 'vic'], every(5, a + 1, b - 4)));
    }
    for (let seed = 1; seed <= 3; seed++) {
      const last = new Map(Object.keys(souls).map((id) => [id, 0])), most = new Map<string, number>();
      watch({ souls, facts }, seed, 1800, { fps: 4, each: (t, c) => { for (const [id, at] of last) { if (c?.kind === 'subjects' && c.members.includes(id)) last.set(id, t); most.set(id, Math.max(most.get(id) ?? 0, t - at)); } } });
      const round = (n + 2) * 68 + (pauses ? 190 : 60), said = `${n} groups of ${size}${pauses ? ' with pauses' : ''}, seed ${seed}: `;
      assert.ok(most.get('pat')! < round, `${said}the one alone waits ${most.get('pat')} s`); assert.ok(most.get('uma')! < round, `${said}the pair waits ${most.get('uma')} s`);
      for (const g of groups) assert.ok(most.get(g[0])! < round, `${said}${g} wait ${most.get(g[0])} s`);
    }
  }
});
