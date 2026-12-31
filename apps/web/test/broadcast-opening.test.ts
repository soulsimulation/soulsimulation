import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';
import { WorldBroadcast } from '../src/camera/WorldBroadcast.ts';
import { WorldDirector } from '../src/camera/WorldDirector.ts';
import { FIGURE_ALONE, FIGURE_WAIT, FIRST, OVERVIEW_LATE, OVERVIEW_STANDS, staysOnArrival, Waiting } from '../src/camera/broadcast-opening.ts';
import { arrivalMark } from '../src/start/arrival-marks.ts';
import { fakeStage, loaded } from './broadcast-stage-fake.ts';

// The page thinks for a few milliseconds a picture. Here each look at the clock is 0.05 ms later: every picture does the same share on a fast machine and on a busy one.
const machine = performance.now; let ms = 0;
beforeEach(() => { ms = 0; performance.now = () => ms += .05; }); afterEach(() => { performance.now = machine; });

// #10979: a Soul whose figure isn't drawn yet waits while there is something else to film; and while a phone builds the
// rest of the world, the camera is at work on the page's first picture.
const scene = { bounds: [-200, -200, 200, 200], levels: [], surfaces: [], obstacles: [], links: [] } as never;
const soul = (x: number, z: number, activity: string) => ({ p: [x, 0, z], yaw: 0, pitch: 0, roll: 0, activity, state: {} });
const human = { kind: 'human' }, hall = [{ id: 'god:hall', label: 'The hall', p: [30, 12, 30] as [number, number, number], target: [0, 2, 0] as [number, number, number], radius: 8 }];
type Hints = NonNullable<ReturnType<NonNullable<WorldBroadcast['hints']>>>;
async function page(ids: string[], hints: () => Partial<Hints>, activity = 'idle', busy: Record<string, string> = {}) {
  const b = new WorldBroadcast({ ...fakeStage(), views: () => new Promise(() => {}) }, 7), inner = b as unknown as { choice: { key: string; focus?: string } | null };
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .1, ...hints() });
  await loaded(); let tick = 0;
  const frame = Object.fromEntries(ids.map((id, i) => [id, soul(i * 50, 5, busy[id] ?? activity)])) as never, records = Object.fromEntries(ids.map(id => [id, human])) as never;
  return { b, inner, back: () => { tick = -50; }, at: (t: number) => b.sample(frame, records, scene, 100 + tick++, .05, 16 / 9, t, .016) };
}
/** Who is filmed from `from` to `to` s, each once, in order ('' a view, '-' nothing). */
function filmed(p: Awaited<ReturnType<typeof page>>, from: number, to: number) { const out: string[] = []; for (let t = from; t < to; t += .1) { const s = p.at(t), w = !s?.pose ? '-' : p.inner.choice?.focus ?? ''; if (out.at(-1) !== w) out.push(w); } return out; }

test('a Soul marked by a stand-in is not filmed while another is drawn; it is once its figure is there', async () => {
  let late = new Set(['a']); const p = await page(['a', 'b'], () => ({ undrawn: () => late }));
  assert.deepEqual(filmed(p, 0, FIGURE_WAIT - 1).filter(Boolean), ['b']);
  late = new Set(); assert.ok(filmed(p, FIGURE_WAIT, 90).includes('a'));
});

test('nor while a place can be shown; after FIGURE_WAIT s it may be, and with nothing else to film after FIGURE_ALONE s', async () => {
  const p = await page(['a'], () => ({ undrawn: () => new Set(['a']), views: hall }));
  assert.deepEqual(filmed(p, 0, FIGURE_WAIT - .5), [''], 'the hall, with no gap'); assert.ok(filmed(p, FIGURE_WAIT, 90).includes('a'));
  const q = await page(['a'], () => ({ undrawn: () => new Set(['a']) }));
  assert.deepEqual(filmed(q, 0, FIGURE_ALONE - .5), ['-']); assert.ok(filmed(q, FIGURE_ALONE, 15).includes('a'));
});

test('while only the first picture is built the camera moves on it, from where it stands, and films nobody', async () => {
  const eye = [60, 25, 0], target = [0, 3, 0]; let first: Hints['first'] = { eye, target }; const p = await page(['a', 'b'], () => ({ first, views: hall }));
  const s = p.at(0)!; assert.equal(s.shot, 'tour:push:' + FIRST); assert.deepEqual([s.pose!.position, s.pose!.target], [eye, target], 'no jump');
  assert.deepEqual(filmed(p, .1, 22), ['']); const now = p.b.sample({}, {}, scene, 900, .05, 16 / 9, 22, .016)!.pose!.position; assert.ok(Math.hypot(now[0] - eye[0], now[1] - eye[1], now[2] - eye[2]) > 3, 'it moved');
  assert.ok(now[1] > target[1] + 10, 'and is still above it');
  first = null; assert.ok(filmed(p, 22.1, 60).includes('a'), 'the world is built: the Souls');
});

test('the first picture runs on without a cut when the rest is built', async () => {
  let first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] }; const p = await page(['a'], () => ({ first, undrawn: () => new Set(['a']), views: hall }));
  let last = p.at(0)!.pose!.position; for (let t = .05; t < 12; t += .05) { if (t > 6) first = null; const q = p.at(t)!.pose!.position; assert.ok(Math.hypot(q[0] - last[0], q[1] - last[1], q[2] - last[2]) < .5, `${t}`); last = q; }
});

test('the world built, the camera goes to a Soul at once, or as soon as one has its figure; not to one asleep', async () => {
  for (const night of [.1, .8]) for (const late of [0, 6]) for (const from of [OVERVIEW_STANDS, 21.3, 40]) {
    let first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] }, undrawn = new Set(late ? ['a', 'b'] : []); const p = await page(['a', 'b'], () => ({ first, undrawn: () => undrawn, views: hall, daylight: night }));
    assert.deepEqual(filmed(p, 0, from), ['']); first = null;
    if (late) { assert.deepEqual(filmed(p, from, from + late), [''], 'no Soul without a figure'); undrawn = new Set(); }
    filmed(p, from + late, from + late + .5); assert.ok(p.inner.choice?.focus, `a Soul within half a second (${night}, ${late}, ${from})`);
    const held = p.inner.choice.focus; filmed(p, from + late + .5, from + late + 2.5); assert.equal(p.inner.choice?.focus, held, 'and it is held');
  }
  let first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] }; const p = await page(['a'], () => ({ first, views: hall }), 'sleeping');
  filmed(p, 0, 4); first = null; assert.deepEqual(filmed(p, 4, 6), ['']);
});

test('who looks at the past while a phone still builds keeps the first picture until somebody can be seen, as before', async () => {
  let first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] }, undrawn = new Set(['a']), past = false; const p = await page(['a'], () => ({ first, undrawn: () => undrawn, past, views: hall }));
  const on = (from: number, to: number) => { for (let t = from; t < to; t += .1) assert.equal(p.at(t)!.shot, 'tour:push:' + FIRST, `at ${t.toFixed(1)}`); };
  on(0, 2); past = true; on(2, 5); first = null; on(5, 6); undrawn = new Set(); assert.ok(filmed(p, 6.1, 40).includes('a'));
});
test('whose figure to fetch first: the Souls without one, the one in the busier scene first; nobody once all are drawn', async () => {
  let undrawn = new Set(['a', 'b']), first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] };
  const p = await page(['a', 'b', 'c'], () => ({ first, undrawn: () => undrawn, views: hall }), 'idle', { b: 'dance', c: 'dance' });
  p.at(0); assert.deepEqual(p.b.wanted, ['b', 'a'], 'while only the first picture is built too');
  first = null; p.at(1); assert.deepEqual(p.b.wanted, ['b', 'a']);
  undrawn = new Set(['a']); p.at(2); assert.deepEqual(p.b.wanted, ['a']);
  undrawn = new Set(); p.at(3); assert.deepEqual(p.b.wanted, []);
});

test('who joins later is an arrival, however long the figure takes; who was there at the opening is none, until they leave and come back', () => {
  const w = new Waiting(); let t = 0; const step = (people: string[], undrawn: string[], all = false) => { t += .25; return w.now(people, new Set(undrawn), true, t, all); };
  // a phone builds for 50 s, one Soul comes meanwhile: both were there as the page opened
  while (t < 30) step(['a'], ['a'], true); while (t < 50) step(['a', 'b'], ['a', 'b'], true);
  while (t < 55) step(['a', 'b'], ['a', 'b']); assert.deepEqual([...w.waited], ['a', 'b']);
  while (t < 70) step(['a', 'b'], []); while (t < 75) step(['a', 'b', 'c'], ['c']); assert.deepEqual([...w.waited], ['a', 'b'], 'c joined');
  while (t < 80) step(['b', 'c'], []); step(['a', 'b', 'c'], ['a']); assert.deepEqual([...w.waited], ['b'], 'a left and came back');
  const d = new WorldDirector(() => .5), at = (now: number, ids: string[], waited: string[]) => d.choose({ bodies: ids.map((id, i) => ({ id, p: [i * 60, 0, 0], activity: 'idle' })), speaking: new Map(), now, landmarks: hall, daylight: .8, waited: new Set(waited) });
  for (let n = 0; n < 40; n += .25) at(n, ['b'], ['b']);
  let seen = false; for (let n = 40; n < 50; n += .25) { const c = at(n, ['b', 'c'], ['b']); seen ||= c?.kind === 'subjects' && c.focus === 'c'; } assert.ok(seen, 'the newcomer is shown');
});

test('a figure that loads anew does not take the camera from its Soul', async () => {
  let undrawn = new Set<string>(); const p = await page(['a'], () => ({ undrawn: () => undrawn, views: hall })); let t = 0;
  while (t < 60 && p.inner.choice?.focus !== 'a') { p.at(t); t += .1; } assert.equal(p.inner.choice?.focus, 'a');
  for (let k = 0; k < 10; k++) { p.at(t); t += .1; } undrawn = new Set(['a']); const until = t + 5; assert.deepEqual(filmed(p, t, until), ['a']);
});

test('the first picture asks no ray of the scene that is still being built', async () => {
  arrivalMark('first-live-frame'); // (from there on a tour checks its moves)
  const p = await page(['a'], () => ({ first: { eye: [60, 25, 0], target: [0, 3, 0] }, views: hall })), seen = (p.b as unknown as { rendered: { prepare(): void } }).rendered; let asked = 0; seen.prepare = () => { asked++; };
  filmed(p, 0, 60); assert.equal(asked, 0);
});

test('the camera stays on the arrival view as long as the card is up, then moves on the first picture while the rest is built', () => {
  const p = { filling: true, picture: true, live: false, past: false, card: true };
  assert.ok(staysOnArrival(p)); assert.ok(staysOnArrival({ ...p, live: true }), 'the card is still up'); assert.ok(staysOnArrival({ ...p, live: true, filling: false }), 'also when all is built');
  assert.ok(staysOnArrival({ ...p, card: false }), 'nothing is live yet'); assert.ok(staysOnArrival({ ...p, card: false, live: true, picture: false }), 'a view of its own');
  assert.equal(staysOnArrival({ ...p, card: false, live: true }), false); assert.equal(staysOnArrival({ ...p, past: true, filling: false }), false, 'a recording');
});

test('the director is told who was there as the page opened, and not of who came later', async () => {
  const b = new WorldBroadcast({ ...fakeStage(), views: () => new Promise(() => {}) }, 7), told: string[][] = [], picker = (b as unknown as { picker: WorldDirector }).picker, choose = picker.choose.bind(picker);
  picker.choose = (input) => { told.push([...input.waited ?? []].sort()); return choose(input); };
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .1, views: hall }); await loaded(); let tick = 0;
  const film = (ids: string[], from: number, to: number) => { for (let t = from; t < to; t += .1) b.sample(Object.fromEntries(ids.map((id, i) => [id, soul(i * 50, 5, 'idle')])) as never, Object.fromEntries(ids.map(id => [id, human])) as never, scene, 100 + tick++, .05, 16 / 9, t, .016); };
  film(['a', 'b'], 0, 12); assert.deepEqual(told.at(-1), ['a', 'b']); film(['a', 'b', 'c'], 12, 14); assert.deepEqual(told.at(-1), ['a', 'b']); film(['b', 'c'], 14, 15); assert.deepEqual(told.at(-1), ['b']);
});

test('by day, nobody awake: a sleeper at once and now and then; an awake Soul whose figure still loads is somebody awake (#11099)', async () => {
  const far = [{ ...hall[0], p: [-170, 12, 30] as [number, number, number], target: [-200, 2, 0] as [number, number, number] }, { ...hall[0], id: 'god:barn', p: [-170, 12, 90] as [number, number, number], target: [-200, 2, 60] as [number, number, number] }];
  const p = await page(['a', 'b'], () => ({ views: far, daylight: .8, sleep: () => new Map([['a', true], ['b', true]]) }), 'sleep'), seen = filmed(p, 0, 120);
  assert.ok(seen[0], seen.join()); assert.ok(seen.includes('') && seen.filter(Boolean).length >= 2, seen.join());
  let late = new Set(['b']); const q = await page(['a', 'b'], () => ({ views: far, daylight: .8, undrawn: () => late, sleep: () => new Map([['a', true], ['b', false]]) }), 'sleep', { b: 'idle' });
  assert.deepEqual(filmed(q, 0, 4), [''], 'not the sleeper: b is awake'); late = new Set(); filmed(q, 4, 11); assert.equal(q.inner.choice?.focus, 'b', 'b, once its figure is there');
  // a figure no Soul plays (c: the world knows no Soul of it) keeps nobody awake and is no sleeper; the same figure with a Soul is somebody awake
  const with_ = async (sleep: [string, boolean][]) => { const r = await page(['a', 'b', 'c'], () => ({ views: far, daylight: .8, sleep: () => new Map(sleep) }), 'sleep', { c: 'idle' }); return filmed(r, 0, 120); };
  const r = await with_([['a', true], ['b', true]]); assert.match(r[0], /^[ab]$/); assert.ok(!r.includes('c'), r.join()); assert.ok(r.filter(Boolean).length >= 2, r.join());
  assert.equal((await with_([['a', true], ['b', true], ['c', false]]))[0], 'c');
  // nor is it filmed while somebody is awake, whatever it does; with no list of Souls yet, or none known, everybody is one, as before
  const busy = async (sleep: (() => ReadonlyMap<string, boolean> | null) | undefined) => filmed(await page(['a', 'c'], () => ({ views: far, daylight: .8, ...(sleep ? { sleep } : {}) }), 'idle', { c: 'dance' }), 0, 60);
  const one = await busy(() => new Map([['a', false]])); assert.ok(one.includes('a') && !one.includes('c'), one.join());
  for (const none of [undefined, () => null, () => new Map()]) assert.equal((await busy(none))[0], 'c');
});

test('a look back starts without the live list of Souls; a Soul gone from the list is filmed 3 s longer (#11099)', async () => {
  let list: Map<string, boolean> | null = new Map([['a', false]]); const p = await page(['a', 'c'], () => ({ sleep: () => list }), 'idle', { c: 'dance' });
  p.at(0); p.at(.1); assert.equal(p.inner.choice?.focus, 'a'); list = null; p.back(); p.at(.2); assert.equal(p.inner.choice?.focus, 'c', 'gone since, there in the past');
  list = new Map([['a', false], ['c', false]]); const q = await page(['a', 'c'], () => ({ sleep: () => list }), 'idle', { c: 'dance' });
  assert.deepEqual(filmed(q, 0, 1), ['c']); list = new Map([['a', false]]); const here = () => (q.b as unknown as { people: string[] }).people.join();
  filmed(q, 1, 3.7); assert.equal(here(), 'a,c'); filmed(q, 3.7, 4.3); assert.equal(here(), 'a'); filmed(q, 4.3, 10); assert.ok(!filmed(q, 10, 40).includes('c'), 'its shot has run out');
});

test('a phone\'s first picture goes nowhere: no travel is asked for, and it ends on the picture a Soul has their figure (#11376)', async () => {
  let first: Hints['first'] = { eye: [60, 25, 0], target: [0, 3, 0] }, undrawn = new Set(['a', 'b']), asked = 0; const p = await page(['a', 'b'], () => ({ first, undrawn: () => undrawn, views: hall }), 'dance');
  (p.b as unknown as { firstModule: unknown }).firstModule = async () => { asked++; throw new Error('not on a phone'); }; p.b.opening = { id: 'god:hall', tour: true };
  const shots: string[] = [], play = (from: number, to: number) => { for (let t = from; t < to - .01; t += .1) { const s = p.at(t)!.shot; if (shots.at(-1) !== s) shots.push(s); } };
  play(0, 8); first = null; play(8, 14); assert.deepEqual(shots, ['tour:push:' + FIRST], 'it stands till then, all built or not'); assert.equal((p.b as unknown as { stage: { arriving?: unknown } }).stage.arriving || false, false);
  undrawn = new Set(); p.at(14); assert.ok(p.inner.choice?.focus, 'at once'); play(14.1, 40); assert.ok(!shots.slice(1).some(x => x === 'first-move' || x === 'tour:push:' + FIRST), shots.join()); assert.equal(asked, 0);
});

// #11376: a world opens on its heart, by day and by night, whoever is about (quality-tier.ts says on which devices)
const heart = { id: 'world:heart', p: [60, 25, 0] as const, target: [0, 8, 0] as const };
const shots = (p: Awaited<ReturnType<typeof page>>, from: number, to: number) => { const out: string[] = []; for (let t = from; t < to; t += .1) { const w = p.at(t)?.shot === 'tour:push:' + FIRST ? 'heart' : p.inner.choice?.focus ?? ''; if (out.at(-1) !== w) out.push(w); } return out; };
test('the opening view comes first by night, by day with nobody near it, and on a phone; behind the card it waits; then a Soul', async () => {
  for (const daylight of [.05, .9]) for (const phone of [false, true]) for (const views of [hall, []]) {
    const p = await page(['a', 'b'], () => ({ views, daylight })); if (phone) p.b.openingShown(); p.b.opening = heart;
    assert.deepEqual(shots(p, 0, 9), ['heart'], 'the card is up: nobody sees it yet');
    const at0 = p.at(9)!.pose!; assert.deepEqual([at0.position, at0.target], [heart.p, heart.target], 'the poster\'s own pose, and it has not moved');
  }
  arrivalMark('card-done');
  for (const daylight of [.05, .9]) for (const phone of [false, true]) for (const views of [hall, []]) {
    const p = await page(['a', 'b'], () => ({ views, daylight })); if (phone) p.b.openingShown(); (p.b as unknown as { cardAt: number }).cardAt = 9; p.b.opening = heart;
    assert.deepEqual(shots(p, 9, 9 + OVERVIEW_STANDS - .2), ['heart']); assert.match(shots(p, 9 + OVERVIEW_STANDS - .2, 9 + OVERVIEW_STANDS + 1).at(-1)!, /^[ab]$/, `then a Soul (${daylight}, ${phone})`);
    assert.ok(!shots(p, 9 + OVERVIEW_STANDS + 1, 60).includes('heart'), 'once');
  }
});

test('a world with nobody in it opens on its heart too', async () => {
  const p = await page([], () => ({ views: hall })); (p.b as unknown as { cardAt: number }).cardAt = 0; p.b.opening = heart;
  assert.deepEqual(shots(p, 0, 14.8), ['heart'], 'there is nobody to go to: it stands'); assert.ok(p.at(15.1)!.shot!.startsWith('tour:')); assert.notEqual(p.at(15.2)!.shot, 'tour:push:' + FIRST);
});

test('a recording, and a viewer who comes over from another camera later, open on no heart; nor does one who comes back to it', async () => {
  const p = await page(['a'], () => ({ views: hall, past: true })); p.b.opening = heart; assert.ok(!shots(p, 0, 9).includes('heart'));
  const q = await page(['a'], () => ({ views: hall })); (q.b as unknown as { cardAt: number }).cardAt = 0; q.b.opening = heart; assert.ok(!shots(q, OVERVIEW_LATE + .5, 20).includes('heart'));
  const r = await page(['a'], () => ({ views: hall })); (r.b as unknown as { cardAt: number }).cardAt = 0; r.b.opening = heart; assert.deepEqual(shots(r, 0, 2), ['heart']); assert.ok(!shots(r, 2 + OVERVIEW_STANDS + .5, 20).includes('heart'));
});

test('the page can ask whether it opens on its overview: from the start until that has ended, and not without one', async () => {
  arrivalMark('card-done'); const p = await page(['a'], () => ({ views: hall })); assert.equal(p.b.opensOnOverview, false, 'a link to a Soul: none is set'); p.b.opening = heart; assert.equal(p.b.opensOnOverview, true, 'before the first picture');
  (p.b as unknown as { cardAt: number }).cardAt = 9; const was: boolean[] = []; for (let t = 0; t < 30; t += .1) { const says = p.b.opensOnOverview, shown = p.at(t)?.shot === 'tour:push:' + FIRST; assert.equal(says, shown, `asked before the picture at ${t.toFixed(1)} s`); if (was.at(-1) !== shown) was.push(shown); }
  assert.deepEqual(was, [true, false]);
  const q = await page(['a'], () => ({ views: hall, past: true })); q.b.opening = heart; assert.equal(q.b.opensOnOverview, false, 'a recording'); q.at(0); assert.equal(q.b.opensOnOverview, false);
  const r = await page(['a'], () => ({ first: { eye: [9, 9, 9] as const, target: [0, 0, 0] as const } })); assert.equal(r.at(0)?.shot, 'tour:push:' + FIRST); assert.equal(r.b.opensOnOverview, false, 'today\'s framing of a world without a heart');
});

test('#11868: nobody awake: the heart stands 15 s, then come two views, each for its time though nobody is in them, and only then a sleeper', async () => {
  arrivalMark('card-done'); const far = [0, 60, 120].map((z, i) => ({ ...hall[0], id: `god:v${i}`, p: [-170, 12, 30 + z] as [number, number, number], target: [-200, 2, z] as [number, number, number] }));
  for (const daylight of [.8, .05]) {
    const p = await page(['a', 'b'], () => ({ views: far, daylight, sleep: () => new Map([['a', true], ['b', true]]) }), 'sleep'); (p.b as unknown as { cardAt: number }).cardAt = 0; p.b.opening = heart;
    const keys: [number, string][] = []; for (let t = 0; t < 90; t += .1) { const k = p.at(t)?.shot === 'tour:push:' + FIRST ? 'heart' : p.inner.choice?.focus ?? (p.inner.choice as unknown as { key: string } | null)?.key ?? '-'; if (keys.at(-1)?.[1] !== k) keys.push([+t.toFixed(1), k]); }
    const say = `${daylight}: ${keys.map((k) => k.join(' ')).join(', ')}`, slept = keys.findIndex(([, k]) => /^[ab]$/.test(k)); assert.equal(keys[0][1], 'heart'); assert.ok(keys[1][0] >= 14.8 && keys[1][0] < 16, say);
    assert.ok(slept > 0 && keys[slept][0] >= 15 + 28 - .5 && keys[slept][0] < 75, say); assert.ok(keys.slice(1, slept).every(([t], i, l) => i === 0 || t - l[i - 1][0] >= 10), `no view is dropped early: ${say}`);
  }
});
