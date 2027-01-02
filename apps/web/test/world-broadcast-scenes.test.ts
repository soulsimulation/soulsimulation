// #10946: Broadcast staying on a scene, with the page's own director, picker and framing (the planner is the stand-in).
import test from 'node:test';
import assert from 'node:assert/strict';
import { BoxGeometry, Group, Mesh, MeshBasicMaterial } from 'three';
import { inFrame, WorldBroadcast } from '../src/camera/WorldBroadcast.ts';
import { channels } from '../src/camera/scene-channels.ts';
import { HOLD } from '../src/camera/scene-hold.ts';
import { SceneStay } from '../src/camera/scene-stay.ts';
import { freeLens } from '../src/camera/free-lens.ts';
import { loadScenes } from '../src/camera/scenes-load.ts';
import { MAX_HOLD, WorldDirector, type DirectorInput } from '../src/camera/WorldDirector.ts';
import { setBuildNodes } from '../src/v2-engine/creator-build.ts';
import { speakingNow } from '../src/speech/dialogue-speaking.ts';
import { arrivalMark } from '../src/start/arrival-marks.ts';
import { fakeStage, loaded, type FakeStage } from './broadcast-stage-fake.ts';
import type { Entity } from '../src/things/catalog/types.ts';
import type { SampledEntity } from '../src/replay/take/replay.ts';

// (the page's clock runs with the frames, not with the machine)
let clock = 0; performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
const ground = { bounds: [-200, -200, 200, 200] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
const PLACE: Record<string, [number, string]> = { ada: [0, 'paint'], bo: [1.5, 'paint'], cass: [40, 'dance'], dov: [41, 'dance'], eli: [90, 'idle'] };
type Row = { t: number; key: string; souls: string[]; path: string; stay: string | null; cut: boolean; shot: string };
await loadScenes(async () => ({ SceneStay, channels, SceneLine: null as never })); // (on the page: once the line is due)
/** The scene drawn: nothing in it stands in the way, till a test says so. */
const drawn = [new Group()];
async function open(stage: FakeStage = { answer: 'shot', calls: 0 }, past = false) {
  const b = new WorldBroadcast(fakeStage(stage), 1), frame: Record<string, SampledEntity> = {}, records: Record<string, Entity> = {};
  const put = (id: string, x: number, activity: string) => { frame[id] = { p: [x, 0, 0], yaw: 0, pitch: 0, roll: 0, activity, state: {} } as SampledEntity; records[id] = { kind: 'human', human: { soul: 's_' + id } } as Entity; };
  for (const [id, [x, a]] of Object.entries(PLACE)) put(id, x, a);
  b.hints = () => ({ soulEntity: (s) => (frame[s.slice(2)] ? s.slice(2) : null), eden: false, past });
  // (these pictures are 50 ms apart; the page keeps time all the same, till a test says it does not)
  const pace = { on: true }; (b as unknown as { pace: unknown }).pace = { p95: 0, frame: () => pace.on };
  clock = 0; const off = channels.subscribe(() => {}); await loaded();
  while (!(b as unknown as { viewsModule: unknown }).viewsModule) await loaded(); // (its town views load by themselves)
  let t = 0, last: ReturnType<WorldBroadcast['sample']> = null; const rows: Row[] = [], inner = b as unknown as { framing: { souls: string[]; path: string; cut: boolean } | null; choice: { key: string } | null };
  const play = (seconds: number, each?: () => void) => { const from = rows.length; for (let i = 0; i < seconds * 20; i++) { t += .05; clock = t; each?.(); const s = last = b.sample(frame, records, ground, 100 + t * 20, .05, 16 / 9, t, .05, drawn); rows.push({ t, key: inner.choice?.key ?? '', souls: inner.framing?.souls ?? [], path: inner.framing?.path ?? '', stay: channels.on, cut: !!inner.framing?.cut, shot: s?.shot ?? '' }); } return rows.slice(from); };
  return { b, pace, frame, put, play, stage, shot: () => last, close: () => { off(); channels.automatic(); setBuildNodes(null); speakingNow.clear(); }, jump: (d: number) => { t += d; clock = t; }, now: () => t };
}
/** Broadcast's part of staying (scene-stay.ts), there from the first picture on. */
const stayOf = (w: Awaited<ReturnType<typeof open>>) => (w.b as unknown as { stay: unknown }).stay;
/** The planner's stand-in films from now on from `deg` round its Soul, 7 m away, as a cut. */
const films = (w: Awaited<ReturnType<typeof open>>) => { const inner = w.b as unknown as { stage: { shot(...a: unknown[]): { pose: { eye: number[]; look: number[]; cut: boolean } } }; rendered: { reach(a: number[], b: number[]): number; clear(): boolean } }; const shot = inner.stage.shot.bind(inner.stage); let deg = 0, asked = false;
  inner.stage.shot = (...a) => { const s = shot(...a), k = deg * Math.PI / 180; s.pose.eye = [s.pose.look[0]! + 7 * Math.cos(k), 1.6, s.pose.look[2]! + 7 * Math.sin(k)]; if (asked) s.pose.cut = true; asked = false; return s; }; return { rendered: inner.rendered, to: (d: number) => { deg = d; asked = true; } }; };
const onAda = async (first?: (w: Awaited<ReturnType<typeof open>>) => void) => { const w = await open(); w.play(5); first?.(w); while (!channels.read().on || !w.play(.1).at(-1)!.souls.some((s) => s === 'ada' || s === 'bo')) channels.step(1); return w; };
const with_ = (rows: Row[], ...ids: string[]) => rows.every((r) => r.souls.length > 0 && r.souls.every((s) => ids.includes(s)));

test('without a press Broadcast is as it was; the line only counts', async () => {
  const run = async (line: boolean) => { const w = await open(); if (!line) w.close(); const r = w.play(90).map((x) => `${x.key}|${x.souls}|${x.shot}|${x.cut}`); w.close(); return r; };
  await run(false); // (what Broadcast loads when first asked is there from now on)
  const plain = await run(false), listed = await run(true);
  assert.deepEqual(listed, plain);
});
test('the list costs no story of the director\'s: his crowds are never worked out for it, nor a name while nobody looks', async () => {
  const w = await open(); w.play(.05); const inner = { stage: (w.b as unknown as { stage: { stories(): unknown[] } }).stage, reader: (stayOf(w) as { reader: { facts(...a: unknown[]): unknown } }).reader }; let crowds = 0, names = 0;
  inner.stage.stories = () => { crowds++; return []; }; const facts = inner.reader.facts.bind(inner.reader); inner.reader.facts = (...a) => { names++; return facts(...a); };
  w.play(30); assert.equal(channels.read().count, 3); assert.equal(names, 0); channels.step(1); assert.ok(channels.read().on?.name, 'the press has its name at once'); assert.ok(names > 0); w.play(30); assert.equal(crowds, 0); w.close();
});
test('right: the next scene at once, and only that scene for minutes; right again: the one after', async () => {
  const w = await open(); w.play(20); assert.equal(channels.read().count, 3);
  const planner = (w.b as unknown as { stage: { shot(c: unknown, f: { entities: object }, ...r: unknown[]): unknown } }).stage, shot = planner.shot.bind(planner), asked = new Set<string>();
  planner.shot = (c, f, ...r) => { for (const id of Object.keys(f.entities)) asked.add(id); return shot(c, f, ...r); };
  channels.step(1); const first = channels.on, a = w.play(180);
  assert.equal(channels.on, first); assert.ok(a.slice(1).every((r) => r.key === 'scene:' + first), 'the director holds it');
  const people = [...new Set(a.flatMap((r) => r.souls))]; assert.ok(with_(a.slice(1), ...people) && people.length <= 2, people.join());
  assert.equal(a.findIndex((r) => r.key === 'scene:' + first), 0, 'on the very next frame, whatever was cut to a moment ago');
  // (the planner is told of nobody else, so it films no other group)
  assert.deepEqual([...asked].sort(), people.sort());
  w.play(1); channels.step(1); const b = w.play(1); assert.notEqual(channels.on, first); assert.equal(b[0]!.key, 'scene:' + channels.on); assert.ok(!b.some((r) => r.souls.some((s) => people.includes(s))));
  w.close();
});
test('several filmed one at a time take turns', async () => {
  const w = await open(); w.play(5); channels.step(1); const rows = w.play(MAX_HOLD * 4);
  assert.equal(new Set(rows.map((r) => r.souls[0])).size, 2); w.close();
});
test('a refused shot, or none at all, never leaves the scene: it is shown plainly', async () => {
  for (const answer of ['reject', null] as const) {
    const w = await open(); w.play(5); channels.step(1); w.play(5); const id = channels.on; w.stage.answer = answer; const rows = w.play(60);
    assert.equal(channels.on, id); assert.ok(rows.every((r) => r.key === 'scene:' + id));
    assert.ok(rows.filter((r) => r.path === 'view' && r.shot.endsWith(':plain')).length > rows.length / 2, `${answer}: shown`); assert.ok(rows.every((r) => r.shot), 'never no picture'); w.close();
  }
});
test('a third joins: the same scene, and it is filmed too', async () => {
  const w = await open(); w.play(5); while (!channels.read().on || !w.play(.1).at(-1)!.souls.some((s) => s === 'ada' || s === 'bo')) channels.step(1);
  const id = channels.on; w.put('fay', 2.5, 'paint'); const rows = w.play(MAX_HOLD * 6); assert.equal(channels.on, id); assert.ok(rows.some((r) => r.souls.includes('fay'))); assert.ok(with_(rows, 'ada', 'bo', 'fay')); w.close();
});
test('they part: the scene goes on with the one the camera has shown most', async () => {
  const w = await open(); w.play(5); while (!channels.read().on || !w.play(.1).at(-1)!.souls.some((s) => s === 'ada' || s === 'bo')) channels.step(1);
  const id = channels.on, most = w.play(8).at(-1)!.souls[0]!, other = most === 'ada' ? 'bo' : 'ada'; w.put(other, 150, 'walk'); w.put(most, -60, 'walk');
  const rows = w.play(40); assert.equal(channels.on, id); assert.equal(channels.read().on?.ended, false); assert.ok(with_(rows.slice(40), most)); w.close();
});
test('a shot of a scene stayed on lasts 15 s and more though the planner cuts every 8, indoors; hidden people are left within 2 s; automatic has the planner\'s cuts', async () => {
  const w = await open(), stage = (w.b as unknown as { stage: { shot(...a: unknown[]): { pose: { eye: number[]; look: number[]; cut: boolean } } }; rendered: { reach(a: number[], b: number[]): number; clear(): boolean } }); stage.rendered.clear = () => false; const shot = stage.stage.shot.bind(stage.stage); let last = 0, side = 1;
  stage.stage.shot = (...a) => { const s = shot(...a); if (w.now() - last >= 8) { last = w.now(); side = -side; s.pose.cut = true; } s.pose.eye[0] = s.pose.look[0]! + 5 * side; return s; };
  // (they stand side on to both: neither side is their back)
  for (const x of Object.values(w.frame)) x.yaw = Math.PI / 2;
  w.play(5); channels.step(1); w.play(1); const cuts = (rows: Row[]) => rows.filter((r) => r.cut).map((r) => r.t), of = cuts(w.play(120)); assert.ok(of.length >= 2 && of.length <= 8, `${of}`);
  for (let i = 1; i < of.length; i++) assert.ok(of[i]! - of[i - 1]! >= 14.9, `${of}`);
  // (a wall between: nothing is seen from where the camera stands; from the planner's place they are)
  const from = w.now(), reach = stage.rendered.reach.bind(stage.rendered); const eye = (stayOf(w) as { hold: { view: { position: number[] } } }).hold.view.position; stage.rendered.reach = (a, b) => (w.now() < from + 3 && Math.hypot(a[0]! - eye[0]!, a[2]! - eye[2]!) < .1 ? 0 : reach(a, b)); assert.ok(cuts(w.play(2)).length === 1); stage.rendered.reach = reach;
  channels.automatic(); const auto = cuts(w.play(60)); assert.ok(auto.length >= 5, `${auto}`); w.close();
});
test('a plain view gives way to the planner\'s shot in its first two seconds; after that it is a whole shot, never one of 8 s', async () => {
  const w = await open(), press = () => { w.stage.answer = null; w.stage.calls = 0; channels.step(1); }; w.play(5); press(); assert.equal(w.play(1.2).at(-1)!.path, 'view'); w.stage.answer = 'shot'; assert.equal(w.play(.3).at(-1)!.path, 'planner');
  press(); const at = w.now(); w.play(5); w.stage.answer = 'shot'; const rows = w.play(60), first = rows.find((r) => r.path === 'planner')!; assert.ok(first.t - at >= HOLD.least, `${first.t - at}`); w.close();
});
test('nothing new for a minute: the planner is asked for another framing of the same people, once a minute at most', async () => {
  const w = await open(), stage = (w.b as unknown as { stage: { shot(...a: unknown[]): unknown; leave(): void } }).stage, shot = stage.shot.bind(stage), leave = stage.leave.bind(stage), left: number[] = []; let back = 0;
  stage.shot = (...a) => { if ((a[0] as { returning?: true }).returning) back ||= w.now(); return shot(...a); }; stage.leave = () => { left.push(w.now()); leave(); };
  w.play(5); while (!channels.read().on || w.play(.1).at(-1)!.souls[0] !== 'eli') channels.step(1); const from = w.now(); left.length = 0; back = 0;
  w.play(HOLD.long - 2); assert.deepEqual([left.length, back], [0, 0]); w.play(HOLD.long + 3); assert.ok(back - from >= HOLD.long - 1); assert.ok(left.length >= 1 && left.length <= 2, `${left}`); w.close();
});
test('the slow move goes through nothing: a thin wall between two of its places, or somebody\'s head, and it is a cut', async () => {
  for (const what of ['free', 'wall', 'head'] as const) {
    const w = await onAda(), f = films(w); f.to(0); w.play(1); const me = w.play(.1).at(-1)!.souls[0]!, x = PLACE[me]![0];
    if (what === 'wall') { const reach = f.rendered.reach.bind(f.rendered); f.rendered.reach = (a, b) => ((a[0]! - x - 3) * (b[0]! - x - 3) < 0 && Math.hypot(a[0]! - b[0]!, a[2]! - b[2]!) < 2 ? .1 : reach(a, b)); }
    if (what === 'head') w.put('zed', 1000, 'idle');
    if (what === 'head') { w.frame.zed!.p = [x + 3, 0, 7.1]; }
    w.play(6); f.to(135); const rows = w.play(20), cuts = rows.filter((r) => r.cut).length; assert.equal(cuts, what === 'free' ? 0 : 1, what); w.close(); delete w.frame.zed;
  }
});
test('where the drawn scene is never looked at the camera does not wait for a way for ever: it cuts', async () => {
  const w = await onAda(), f = films(w); (w.b as unknown as { empty: { due(): boolean } }).empty.due = () => false; f.to(0); w.play(7); f.to(135); assert.equal(w.play(20).filter((r) => r.cut).length, 1); w.close();
});
test('staying on a ride: another side within a minute, the rider on it all along; automatic\'s ride keeps its one side', async () => {
  const w = await onAda(), hints = w.b.hints!, sides: number[] = []; w.put('bo', .4, 'paint'); w.b.hints = () => ({ ...hints()!, carriers: [{ id: 'car', p: [0, 0, 0], yaw: 0 }] as never }); const inner = w.b as unknown as { ride: { azimuth: number; near?: number } | null };
  const rows = w.play(180, () => { if (inner.ride) sides.push(inner.ride.azimuth); }), changes = rows.filter((r, i) => i && r.path === 'ride' && inner.ride && Math.abs(sides[i]! - sides[i - 1]!) > .004).length; assert.ok(rows.slice(60).every((r) => r.path === 'ride')); assert.ok(changes > 200, `${changes}`);
  assert.ok(Math.max(...sides) - Math.min(...sides) > 2); assert.ok(Math.max(...sides.slice(1).map((s, i) => Math.abs(s - sides[i]!))) < .02, 'slowly'); w.close();
});
test('somebody stayed on turns their back: the camera goes to the planner\'s view of the face within 5 s, though the shot is young', async () => {
  const w = await onAda(), f = films(w); f.to(0); w.play(1); f.to(100); w.play(1); const me = w.play(.1).at(-1)!.souls[0]!, hold = (stayOf(w) as { hold: { still: boolean } }).hold; assert.ok(hold.still); w.play(2); assert.ok(hold.still);
  w.frame[me]!.yaw = Math.PI; w.play(2.5); assert.ok(hold.still); w.play(2); assert.ok(!hold.still); w.close();
});
test('of two in the picture the one who speaks turns their back: the camera goes to their face; the back of one who only listens is no reason', async () => {
  const two = (w: Awaited<ReturnType<typeof open>>) => { const stage = (w.b as unknown as { stage: { shot(...a: unknown[]): { souls: string[] } } }).stage, shot = stage.shot.bind(stage); stage.shot = (...a) => { const s = shot(...a); s.souls = s.souls[0] === 'ada' ? ['ada', 'bo'] : s.souls[0] === 'bo' ? ['bo', 'ada'] : s.souls; return s; }; };
  const run = async (speaks: boolean) => { const w = await onAda(two), f = films(w); f.to(0); w.play(1); f.to(140); w.play(1); const both = w.play(.1).at(-1)!.souls, hold = (stayOf(w) as { hold: { still: boolean } }).hold; assert.equal(both.length, 2); assert.ok(hold.still);
    // (the other spoke too, a moment before)
    if (speaks) both.forEach((id, i) => speakingNow.set('s_' + id, { colour: '', since: clock * 1000 - (i ? 0 : 1500), thread: 't', text: 'x'.repeat(200) })); w.play(2); w.frame[both[1]!]!.yaw = Math.PI; w.play(2.5); assert.ok(hold.still); w.play(2); const still = hold.still; w.close(); return still; };
  assert.equal(await run(true), false); assert.equal(await run(false), true);
});
test('somebody else stands before them: the camera leaves after 4 to 5 s for the planner\'s view that shows them', async () => {
  const w = await onAda(), f = films(w); f.to(0); w.play(1); f.to(100); w.play(2); const me = w.play(.1).at(-1)!.souls[0]!, hold = (stayOf(w) as { hold: { still: boolean; view: { position: number[] } } }).hold; w.put('zed', 1000, 'idle'); w.play(2); assert.ok(hold.still);
  // (halfway between them and the camera)
  const at = w.frame[me]!.p, eye = hold.view.position; w.frame.zed!.p = [(at[0]! + eye[0]!) / 2, 0, (at[2]! + eye[2]!) / 2]; w.play(3.5); assert.ok(hold.still); w.play(1.5); assert.ok(!hold.still); w.close();
});
test('a speed that wavers round the limit takes the camera one way once, not back and forth; a fast one is never held', async () => {
  const run = async (speed: (t: number) => number) => { const w = await onAda(), f = films(w); w.put('bo', 150, 'idle'); f.to(0); w.play(1); const hold = (stayOf(w) as { hold: { step(x: { fast?: boolean }): unknown } }).hold, step = hold.step.bind(hold), fast: boolean[] = []; hold.step = (x) => { fast.push(!!x.fast); return step(x); };
    const own = () => (stayOf(w) as { steadied: boolean }).steadied, held: boolean[] = []; w.play(20, () => { w.frame.ada!.activity = 'sit'; w.frame.ada!.p = [w.frame.ada!.p[0]! + speed(w.now()) * .05, 0, 0]; if (Math.round(w.now() * 20) % 80 === 0) f.to((w.now() * 40) % 360); held.push(own()); }); w.close(); return { fast, held }; };
  const { fast } = await run((t) => 3.5 + .8 * Math.sin(t * 3)); assert.equal(fast.filter((x, i) => i && x !== fast[i - 1]).length, 1); assert.equal(fast.at(-1), true);
  const quick = await run(() => 9); assert.ok(quick.held.slice(40).every((x) => !x)); const slow = await run(() => 1); assert.ok(slow.fast.every((x) => !x)); assert.ok(slow.held.some((x) => x));
});
test('staying asks the drawn scene for nothing of its own: it looks along in Broadcast\'s one query, three places of a way at most; and automatic looks at nothing', async () => {
  const w = await onAda(), f = films(w), r = (w.b as unknown as { rendered: Record<'evaluate' | 'drawn' | 'prepare' | 'clear', (...a: unknown[]) => unknown> }).rendered; let queries = 0, places = 0;
  // (counted: what the part of staying asks by itself)
  for (const k of ['evaluate', 'drawn', 'prepare', 'clear'] as const) { const was = r[k].bind(r); r[k] = (...a) => { if (new Error().stack!.split('\n')[2]!.includes('scene-stay')) { if (k === 'clear') places++; else queries++; } return was(...a); }; }
  const watch = () => { const each: number[] = []; let moved = false; for (let i = 0; i < 600; i++) { places = 0; w.play(.05); each.push(places); moved ||= (stayOf(w) as { hold: { mode: string } }).hold.mode === 'move'; } return { each, moved }; };
  f.to(0); w.play(6); f.to(120); const { each, moved } = watch(); assert.ok(moved, 'a way was looked at'); assert.equal(queries, 0); assert.equal(Math.max(...each), 3); assert.equal(each.reduce((a, b) => a + b), 9);
  channels.automatic(); w.play(1); assert.ok(watch().each.every((x) => x === 0)); assert.equal(queries, 0); w.close();
});
test('staying on a ride, something passes before the rider for 2 s: the picture goes on; it stays there: after 3 s another side, at most once in 10 s', async () => {
  const w = await onAda(), hints = w.b.hints!; w.put('bo', .4, 'paint'); w.b.hints = () => ({ ...hints()!, carriers: [{ id: 'car', p: [0, 0, 0], yaw: 0 }] as never });
  const inner = w.b as unknown as { ride: { azimuth: number; move?: unknown } | null; rendered: { clear(p: readonly number[], r: number): boolean } }; w.play(14); assert.ok(inner.ride);
  let shut = false; const from = inner.ride!.azimuth, side = (p: readonly number[]) => Math.atan2(p[2]!, p[0]!), at = { is: 0 }; inner.rendered.clear = (p) => { at.is = side(p); return true; }; w.play(1.1); const there = at.is; inner.rendered.clear = (p) => !shut || Math.abs(Math.atan2(Math.sin(side(p) - there), Math.cos(side(p) - there))) > .6;
  shut = true; let rows = w.play(2); shut = false; rows = [...rows, ...w.play(6)]; assert.ok(rows.every((r) => !r.cut)); assert.ok(Math.abs(inner.ride!.azimuth - from) < .3, 'the same side');
  shut = true; rows = w.play(2.5); assert.ok(rows.every((r) => !r.cut) && !inner.ride!.move); rows = w.play(20); assert.ok(Math.abs(inner.ride!.azimuth - from) > 1, `${inner.ride!.azimuth - from}`); assert.ok(rows.filter((r) => r.cut).length <= 1);
  // (wherever it goes, that side is blocked at once: another one every 10 s at most)
  const by = there - from, near = (p: readonly number[]) => Math.abs(Math.atan2(Math.sin(side(p) - by - inner.ride!.azimuth), Math.cos(side(p) - by - inner.ride!.azimuth))) < .3; w.play(12); inner.rendered.clear = (p) => !near(p); const went: number[] = []; let last = inner.ride!.azimuth;
  w.play(60, () => { const a = inner.ride!.azimuth; if (Math.abs(a - last) > .003 && (!went.length || clock - went.at(-1)! > 1)) went.push(clock); if (Math.abs(a - last) > .003) went[went.length - 1] = clock; last = a; });
  assert.ok(went.length >= 3 && went.every((t, i) => !i || t - went[i - 1]! >= 9.9), `${went}`);
  inner.rendered.clear = () => false; w.play(20); rows = w.play(60); const later = rows.filter((r) => r.cut).length; assert.ok(later <= 1, `${later}`); w.close();
});
/** Ada on a ride by herself, stayed on. */
const onRide = async () => { const w = await onAda(), hints = w.b.hints!; for (const id of Object.keys(w.frame)) if (id !== 'ada') delete w.frame[id]; w.b.hints = () => ({ ...hints()!, carriers: [{ id: 'car', p: [0, 0, 0], yaw: 0 }] as never });
  type Ride = { azimuth: number; near?: number; move?: object | null }; return { w, inner: w.b as unknown as { ride: Ride | null; choice: unknown; picker: { choose(): unknown } } }; };
test('leaving a ride for automatic in the middle of a move round it: automatic\'s ride drifts on from there at its ordinary distance, by one cut', async () => {
  const { w, inner } = await onRide(); for (let i = 0; i < 1400 && !inner.ride?.move; i++) w.play(.05); w.play(3); assert.ok(inner.ride!.move && inner.ride!.near! < 1);
  // (automatic takes the same ride at once, with nothing in between)
  const same = inner.ride, choice = inner.choice, side = same!.azimuth; inner.picker.choose = () => choice; channels.automatic(); const rows = w.play(.05); assert.equal(rows[0]!.stay, null);
  assert.equal(rows[0]!.path, 'ride'); assert.equal(inner.ride, same, 'the same ride goes on'); assert.ok(Math.abs(inner.ride!.azimuth - side) < .05, 'from there'); assert.equal(inner.ride!.near ?? 1, 1); assert.ok(!inner.ride!.move); assert.ok(rows[0]!.cut);
  const from = inner.ride!.azimuth, later = w.play(5); assert.ok(later.every((r) => r.path === 'ride' && !r.cut)); assert.ok(inner.ride!.azimuth > from); w.close();
});
test('#12140: a page that stood still for seconds: the ride a viewer stays on goes on where it was', async () => {
  for (const gap of [1.5, 5]) { const { w, inner } = await onRide(); w.play(4.95); const before = [...w.shot()!.pose!.position], same = inner.ride; w.jump(gap); const row = w.play(.05)[0]!, now = w.shot()!.pose!.position;
    assert.ok(row.stay); assert.equal(row.path, 'ride'); assert.equal(inner.ride, same); assert.ok(!row.cut); assert.ok(Math.hypot(now[0]! - before[0]!, now[2]! - before[2]!) < 1, `${gap} s: ${before} to ${now}`); w.close(); }
});
test('leaving for another camera ends the stay though the line is gone already', async () => { const w = await onAda(); const inner = stayOf(w) as { staying: unknown }; assert.ok(inner.staying); w.close(); w.b.reset(); assert.equal(inner.staying, null); });
test('two at work stop and only stand there: the scene stayed on goes on with both', async () => {
  const w = await open(); w.play(5); while (!channels.read().on || !w.play(.1).at(-1)!.souls.some((s) => s === 'ada' || s === 'bo')) channels.step(1);
  const id = channels.on, count = channels.read().count; w.put('ada', 0, 'idle'); w.put('bo', 1.5, 'idle'); w.play(20); assert.equal(channels.on, id); assert.equal(channels.read().on?.ended, false); assert.equal(channels.read().count, count); w.close();
});
test('the scene ends: the picture stays with it while the line counts, then Broadcast goes on by itself', async () => {
  const w = await open(); w.play(5); while (!channels.read().on || !w.play(.1).at(-1)!.souls.some((s) => s === 'ada' || s === 'bo')) channels.step(1);
  const id = channels.on; w.play(5); delete w.frame.ada; delete w.frame.bo; w.play(5); assert.equal(channels.on, id); assert.equal(channels.read().on?.ended, true); assert.ok(channels.read().ended! > 0);
  const after = w.play(12); assert.equal(channels.on, null); assert.ok(after.at(-1)!.key && !after.at(-1)!.souls.some((s) => s === 'ada' || s === 'bo')); w.close();
});
test('everybody leaves, and nobody is there: no picture is lost and nothing throws', async () => {
  const w = await open(); w.play(5); channels.step(1); w.play(2); for (const id of Object.keys(w.frame)) delete w.frame[id]; w.play(15);
  assert.equal(channels.on, null); assert.equal(channels.read().count, 0); channels.step(1); assert.equal(channels.read().nobody, true); w.put('ada', 0, 'paint'); w.play(3); assert.equal(channels.read().count, 1); w.close();
});
test('a seek or another camera lets the scene go', async () => { const w = await open(); w.play(5); channels.step(1); w.play(1); const seen = (w.b as unknown as { picker: WorldDirector }).picker; assert.ok(seen.offered); w.b.reset(); assert.equal(channels.on, null); assert.equal(seen.offered, null, 'who talked before the jump is not together after it'); w.close(); });
test('a moment of the past has its scenes as well, without the present\'s names of activities', async () => { const w = await open(undefined, true); w.play(5); assert.equal(channels.read().count, 3); channels.step(1); const id = channels.on; w.play(30); assert.equal(channels.on, id); w.close(); });
test('a body without a Soul is no scene, nor one of a scene\'s people; a Soul who leaves the page\'s list ends its own', async () => {
  const w = await open(), hints = w.b.hints!, asleep = new Map(['ada', 'cass', 'dov'].map((id) => [id, false])); w.b.hints = () => ({ ...hints()!, sleep: () => asleep }); w.play(5);
  assert.equal(channels.read().count, 2, 'eli has no Soul, nor has bo beside ada'); for (let i = 0; i < 4; i++) { channels.step(1); assert.ok(w.play(5).every((r) => !r.souls.some((s) => s === 'eli' || s === 'bo'))); }
  while (!w.play(.1).at(-1)!.souls.includes('ada')) channels.step(1);
  asleep.delete('ada'); let s = 0; while (channels.read().on && !channels.read().on!.ended && s < 30) { w.play(.25); s += .25; } assert.ok(s > 3 && s < 8, `${s} s`); w.play(12); assert.equal(channels.on, null); w.close();
});
test('taken by hand from a scene with a lens of its own: the viewer\'s camera goes back to 45 degrees; Broadcast chosen again is automatic, with its own lens', async () => {
  const lens = freeLens(), w = await onAda(), planner = (w.b as unknown as { stage: { shot(...a: unknown[]): { pose: { fov: number } } } }).stage, shot = planner.shot.bind(planner); let filmed = 34; planner.shot = (...a) => { const s = shot(...a); s.pose.fov = filmed; return s; };
  w.play(20); const held = w.shot()!.pose.fov; assert.equal(held, 34); let now = lens(held, 'broadcast', .05); assert.equal(now, held);
  for (let i = 0; i < 10; i++) now = lens(now, 'manual', .05, true); assert.equal(now, held, 'not under the hand'); for (let i = 0; i < 20; i++) now = lens(now, 'manual', .05); assert.equal(now, 45);
  w.b.reset(); assert.equal(channels.on, null); filmed = 50; const back = w.play(5); assert.ok(back.every((r) => r.key)); assert.notEqual(w.shot()!.pose.fov, held); w.close();
});
test('private talk: its people\'s names and nothing more', async () => {
  const w = await open(); setBuildNodes(() => new Map(['ada', 'bo'].map((id) => [id, { id, kind: 'souls:body', name: id, soul: id }])) as never);
  for (const id of ['ada', 'bo']) speakingNow.set('s_' + id, { colour: '', since: performance.now(), thread: 'p', text: 'the secret', private: true, key: id } as never);
  w.play(3); const said = JSON.stringify(channels.read()); assert.ok(!/secret|talk|speak/i.test(said), said); w.close();
});

// The director itself: what it does after the viewer goes back to automatic.
const bodies = (...at: [string, number, string][]) => at.map(([id, x, activity]) => ({ id, p: [x, 0, 0], activity }));
test('automatic again: on to something else at once when a cut is due, and not straight back', () => {
  const d = new WorldDirector(1), all = bodies(['ada', 0, 'paint'], ['bo', 60, 'paint'], ['cass', 120, 'paint']);
  const at = (now: number, stay = false): DirectorInput => ({ bodies: all, speaking: new Map(), now, landmarks: [], ...(stay ? { stay: { kind: 'subjects', key: 'scene:1', label: 'painting', score: 3, focus: 'ada', members: ['ada'], tier: 1, why: 'stay' } as never } : {}) });
  for (let t = 0; t < 10; t += .25) d.choose(at(t));
  for (let t = 10; t < 200; t += .25) assert.equal(d.choose(at(t, true))?.key, 'scene:1');
  const seen: { t: number; focus: string }[] = [];
  for (let t = 200; t < 240; t += .25) { const c = d.choose(at(t)); const f = c?.kind === 'subjects' ? c.focus : c?.key ?? ''; assert.ok(!c?.key.startsWith('scene:')); if (seen.at(-1)?.focus !== f) seen.push({ t, focus: f }); }
  assert.notEqual(seen.at(-1)!.focus, 'ada'); assert.equal(seen.filter((s, i) => i > 0 && s.focus === 'ada').length, 0, JSON.stringify(seen)); assert.ok(seen.find((s) => s.focus !== 'ada')!.t < 208, 'soon ' + JSON.stringify(seen));
});
test('stayed on during a sleeper\'s turn: that turn is over, and automatic goes on as in any world asleep', () => {
  const d = new WorldDirector(1), all = bodies(['ada', 0, 'sleep'], ['bo', 60, 'sleep']), asleep = new Set(['ada', 'bo']);
  const at = (now: number, stay = false): DirectorInput => ({ bodies: all, asleep, speaking: new Map(), now, landmarks: [], daylight: 1, ...(stay ? { stay: { kind: 'subjects', key: 'scene:1', label: 'sleeping', score: 0, focus: 'ada', members: ['ada'], tier: 1, why: 'stay' } as never } : {}) });
  const turn = () => (d as unknown as { dozer: string | null }).dozer; for (let t = 0; t < 3; t += .25) d.choose(at(t)); assert.ok(turn());
  for (let t = 3; t < 30; t += .25) d.choose(at(t, true)); assert.equal(turn(), null);
  const after: string[] = []; for (let t = 30; t < 60; t += .25) after.push(d.choose(at(t))?.key ?? 'none'); assert.ok(after.every((k) => /^soul:/.test(k)), [...new Set(after)].join()); assert.ok(after.includes('soul:bo'));
});
test('automatic again a moment after the press: the scene is no choice of the director\'s any more', () => {
  const d = new WorldDirector(1), all = bodies(['ada', 0, 'paint'], ['bo', 60, 'paint'], ['cass', 120, 'paint']);
  const at = (now: number, stay = false): DirectorInput => ({ bodies: all, speaking: new Map(), now, landmarks: [], ...(stay ? { stay: { kind: 'subjects', key: 'scene:1', label: 'painting', score: 3, focus: 'ada', members: ['ada'], tier: 1, why: 'stay' } as never } : {}) });
  for (let t = 0; t < 10; t += .25) d.choose(at(t));
  for (let t = 10; t < 11; t += .25) d.choose(at(t, true));
  for (let t = 11; t < 40; t += .25) { const c = d.choose(at(t)); assert.ok(c && !c.key.startsWith('scene:'), `${t}: ${c?.key}`); }
});
test('#11216: while the viewer stays the lens changes on a cut only, whatever lens Broadcast\'s own next shots have', async () => { for (const leaves of [false, true]) {
  const w = await onAda(), f = films(w), planner = (w.b as unknown as { stage: { shot(...a: unknown[]): { pose: { fov: number } } } }).stage, shot = planner.shot.bind(planner); let lens = 45; planner.shot = (...a) => { const s = shot(...a); s.pose.fov = lens; return s; };
  let was: { fov: number; eye: readonly number[] } | null = null, moved = 0, cuts = 0; const watched = (seconds: number) => { for (let i = 0; i < seconds * 20; i++) { const cut = w.play(.05).at(-1)!.cut, p = w.shot()!.pose, now = { fov: p.fov, eye: [...p.position] };
    if (was) { if (cut) cuts++; else { assert.equal(now.fov, was.fov, 'the lens changed inside a shot'); moved += Math.hypot(...now.eye.map((x, k) => x - was!.eye[k]!)); } } was = now; } };
  // (a place near by with nearly the same lens: a slow move; one with a much wider lens: a cut)
  f.to(0); watched(12); lens = 38; f.to(40); watched(25); assert.ok(moved > 3, `it went there slowly: ${moved}`); assert.equal(w.shot()!.pose.fov, 45); const before = cuts;
  // (Broadcast chooses again: its own lens comes with a marked cut)
  if (leaves) { channels.automatic(); watched(2); assert.ok(cuts > before); assert.equal(w.shot()!.pose.fov, 38); w.close(); continue; }
  lens = 70; f.to(140); watched(35); assert.ok(cuts > before); assert.equal(w.shot()!.pose.fov, 70); w.close();
} });
test('#11216: a ride that starts while the viewer stays: one marked cut, with the ride\'s own lens', async () => {
  // (the picture is still Broadcast\'s own: nothing the hold itself would tell apart)
  const w = await onAda((w) => { const planner = (w.b as unknown as { stage: { shot(...a: unknown[]): { pose: { fov: number } } } }).stage, shot = planner.shot.bind(planner); planner.shot = (...a) => { const s = shot(...a); s.pose.fov = 38; return s; }; });
  w.put('bo', .4, 'paint'); w.play(1); assert.ok(!(stayOf(w) as { steadied: boolean }).steadied); const hints = w.b.hints!; w.b.hints = () => ({ ...hints()!, carriers: [{ id: 'car', p: [0, 0, 0], yaw: 0 }] as never });
  const rows: Row[] = []; for (let i = 0; i < 200; i++) rows.push(...w.play(.05)); const at = rows.findIndex((r) => r.path === 'ride'); assert.ok(at >= 0); assert.deepEqual(rows.flatMap((r, i) => (r.cut ? [i] : [])), [at]); assert.equal(w.shot()!.pose.fov, 45); w.close();
});
test('a press to another scene while the camera holds a shot, and the planner says no cut: the picture jumps, so it is a marked cut, once', async () => {
  const w = await onAda(), f = films(w); f.to(0); w.play(1); f.to(100); w.play(2); assert.ok((stayOf(w) as { hold: { still: boolean } }).hold.still); const planner = (w.b as unknown as { stage: { shot(...a: unknown[]): { pose: { cut: boolean } } } }).stage, shot = planner.shot.bind(planner);
  planner.shot = (...a) => { const s = shot(...a); s.pose.cut = false; return s; }; const from = [...w.shot()!.pose.position]; channels.step(1); const rows = w.play(3), to = w.shot()!.pose.position; assert.ok(Math.hypot(...to.map((x, i) => x - from[i]!)) > 5);
  assert.equal(rows.filter((r) => r.cut).length, 1); w.close();
});
test('a press from one ride to another is a marked cut', async () => {
  const w = await onAda(), hints = w.b.hints!; w.put('bo', .4, 'paint'); w.put('dov', 40.4, 'dance'); w.b.hints = () => ({ ...hints()!, carriers: [{ id: 'car', p: [0, 0, 0], yaw: 0 }, { id: 'van', p: [40, 0, 0], yaw: 0 }] as never });
  assert.equal(w.play(6).at(-1)!.path, 'ride'); const who = (r: Row) => (r.souls.some((x) => x === 'ada' || x === 'bo') ? 'car' : r.souls.some((x) => x === 'cass' || x === 'dov') ? 'van' : ''); let rows: Row[] = [];
  for (let i = 0; i < 4 && who(rows.at(-1) ?? w.play(.05).at(-1)!) !== 'van'; i++) { channels.step(1); rows = w.play(.05); } assert.equal(who(rows[0]!), 'van'); assert.equal(rows[0]!.path, 'ride'); assert.ok(rows[0]!.cut); assert.ok(w.play(5).every((r) => !r.cut)); w.close();
});
test('#12194: a press from one ride straight to another, nobody on foot between them, is a marked cut, once, and either way', async () => {
  const w = await onAda(), hints = w.b.hints!; for (const [id, x, does] of [['bo', .4, 'paint'], ['dov', 40.4, 'dance'], ['eli', 90, 'swim']] as const) w.put(id, x, does); delete w.frame.eli;
  w.b.hints = () => ({ ...hints()!, carriers: [{ id: 'car', p: [0, 0, 0], yaw: 0 }, { id: 'van', p: [40, 0, 0], yaw: 0 }] as never });
  assert.equal(w.play(8).at(-1)!.path, 'ride'); assert.equal(channels.read().count, 2);
  for (const step of [1, -1, 1] as const) { const was = w.shot()!.pose!.position[0]!; channels.step(step); const rows = w.play(5);
    assert.ok(rows.every((r) => r.path === 'ride')); assert.ok(Math.abs(w.shot()!.pose!.position[0]! - was) > 20, 'the other ride');
    assert.deepEqual(rows.flatMap((r, i) => (r.cut ? [i] : [])), [0], 'marked on its first picture'); }
  w.close();
});
test('#12194: the same between two bicycles, filmed from near: the picture that jumps is the one marked', async () => {
  const bike = (id: string, x: number) => { const g = new Group(), m = new Mesh(new BoxGeometry(.5, 1.1, 1.75), new MeshBasicMaterial()); m.position.y = .55; g.add(m); g.position.set(x, 0, 0); g.userData.entity = id; g.traverse((o) => { o.userData.cameraTransparent = true; }); return g; };
  const at = [bike('car', 0), bike('van', 40)], cars = [{ id: 'car', p: [0, 0, 0], yaw: 0 }, { id: 'van', p: [40, 0, 0], yaw: 0 }]; drawn[0]!.add(...at);
  const w = await onAda(), hints = w.b.hints!; for (const [id, x, does] of [['bo', .4, 'paint'], ['dov', 40.4, 'dance']] as const) w.put(id, x, does); delete w.frame.eli; w.b.hints = () => ({ ...hints()!, carriers: cars as never });
  // (they go to and fro, slowly: a thing that stands is no ride)
  const go = () => { const z = Math.sin(w.now()); for (const c of cars) c.p[2] = z; for (const g of at) g.position.z = z; for (const e of Object.values(w.frame)) (e.p as number[])[2] = z; drawn[0]!.updateMatrixWorld(true); };
  w.play(8, go);
  for (const step of [1, -1, 1] as const) { let was = w.shot()!.pose!.position; const jumps: number[] = [], cuts: number[] = []; channels.step(step);
    for (let i = 0; i < 80; i++) { const r = w.play(.05, go)[0]!, p = w.shot()!.pose!.position; if (Math.hypot(...p.map((v, k) => v - was[k]!)) > 5) jumps.push(i); if (r.cut) cuts.push(i); was = p; }
    assert.equal(jumps.length, 1); assert.deepEqual(cuts, jumps); }
  w.close(); drawn[0]!.clear();
});
test('a channel pressed while the page stands on its overview, travels from it, or has just arrived (#11377): that scene on the next picture, a marked cut, and no travel ever after', async () => {
  arrivalMark('card-done'); const OVER = 'tour:push:world:first', on = (r: Row) => r.shot === OVER ? 'over' : r.shot === 'first-move' ? 'move' : 'scene';
  for (const [at, is] of [[1.5, 'over'], [6, 'move'], [0, 'scene']] as const) {
    const w = await open(), inner = w.b as unknown as { cardAt: number; opener: unknown; overview: unknown; stage: { arriving?: unknown; stays?: number } }; inner.cardAt = 0; w.b.opening = { id: 'world:heart', p: [80, 60, 80], target: [0, 3, 0] };
    w.put('eli', 90, 'swim'); w.play(.2); while (!inner.opener) await loaded(); let rows = at ? w.play(at - .2) : []; if (!at) { while (inner.overview && w.now() < 25) rows = w.play(.05); rows = w.play(2); }
    assert.equal(on(rows.at(-1)!), is, `${w.now()}`); assert.equal(channels.read().count, 3, `${is}: every scene is in the list, also those it can\'t travel to`);
    channels.step(1);
    const after = w.play(40); assert.ok(after.every(r => r.key === 'scene:' + channels.on && on(r) === 'scene'), `${is}: ${[...new Set(after.map(r => r.key + ' ' + on(r)))]}`);
    assert.ok(after[0]!.cut, `${is}: marked`); assert.ok(!after.slice(1, 40).some(r => r.cut), 'once'); assert.ok(!inner.stage.arriving);
    channels.automatic(); assert.ok(w.play(60).every(r => on(r) === 'scene'), `${is}: automatic goes on from there`); w.close();
  }
});
test('within a scene followed: who speaks beside those who do something together has the picture for a turn, never while one of these speaks', async () => {
  const w = await open(); w.play(30); const b = w.b as unknown as { speaking: Map<string, number>; cutClock: number }, s = stayOf(w) as SceneStay, on = ['ada', 'bo'], now = w.now();
  assert.ok(s.staying?.auto, 'it follows one by itself'); b.cutClock = -Infinity; s.staying!.aside = -Infinity;
  b.speaking = new Map([['ada', now], ['bo', now]]); assert.equal(s.beside(['ada'], on, now), null, 'one of these speaks');
  b.speaking = new Map([['bo', now]]); b.cutClock = now - 1; assert.equal(s.beside(['ada'], on, now), null, 'the picture has just come');
  b.cutClock = now - 9; assert.equal(s.beside(['ada'], on, now), 'bo'); b.speaking = new Map(); assert.equal(s.beside(['ada'], on, now + 8), 'bo', 'a whole turn'); b.cutClock = now + 11; assert.equal(s.beside(['ada'], on, now + 12), 'bo', 'a new angle has just come'); assert.equal(s.beside(['ada'], on, now + 16), null);
  w.close();
});
test('#12300: one of a followed scene goes up to another floor: no picture is of people on both, and a plain view with nobody of it in sight is never taken', async () => {
  const w = await open(); w.play(30); const s = stayOf(w) as SceneStay, inner = w.b as unknown as { choice: { focus: string; members: string[] }; rendered: { reach(a: number[], b: number[]): number } };
  const on = s.staying!; assert.ok(on.auto, 'it follows one by itself');
  const [focus, other] = [on.focus, inner.choice.members.find((m) => m !== on.focus)!]; assert.ok(other, 'of two');
  w.frame[other]!.p = [w.frame[other]!.p[0], 3.2, w.frame[other]!.p[2]]; w.play(1);
  assert.deepEqual(inner.choice.members, [inner.choice.focus], 'only who is on the floor of the one it is about');
  w.frame[other]!.p = [w.frame[other]!.p[0], 0, w.frame[other]!.p[2]]; w.play(1); assert.equal(inner.choice.members.length, 2, 'both again');
  const choice = { ...inner.choice, focus } as never, plain = () => { on.view = null; on.sought = -Infinity; return s.plainShot(choice, w.frame, w.now(), drawn); };
  assert.ok(plain(), 'in the open there is one'); const open_ = (s as unknown as { open: unknown }); const was = open_.open; open_.open = () => false;
  assert.equal(plain(), null, 'everybody hidden from everywhere: none'); open_.open = was; w.close();
});
test('#12300: with its people hidden from everywhere the scene is given up, and until then a picture is cut away after 1.5 s twice at most, the others after 3 s', async () => {
  const w = await open(); w.play(30); const id = (stayOf(w) as SceneStay).staying!.id, people = (w.b as unknown as { choice: { members: string[] } }).choice.members;
  const box = new Group(); for (const m of people) { const b = new Mesh(new BoxGeometry(.9, 5, .9), new MeshBasicMaterial({ side: 2 })); b.position.set(w.frame[m]!.p[0], 2, w.frame[m]!.p[2]); box.add(b); }
  box.updateMatrixWorld(true); drawn[0]!.add(box);
  try {
    const rows = w.play(25), left = rows.findIndex((r) => r.key !== id); assert.ok(left > 0, 'given up');
    assert.ok(rows[left]!.t - rows[0]!.t < 15, `after ${(rows[left]!.t - rows[0]!.t).toFixed(1)} s`);
    const cuts = rows.slice(0, left).filter((r) => r.cut).map((r) => r.t); const gaps = cuts.slice(1).map((t, i) => t - cuts[i]!); assert.ok(gaps.every((g) => g >= 1.45) && gaps.filter((g) => g < 2.9).length <= 2, gaps.map((g) => g.toFixed(2)).join());
    assert.ok(cuts.length, 'another angle was tried');
  } finally { drawn[0]!.remove(box); w.close(); }
});
test('#12300: one of a followed scene goes up a stair: one picture that stands shows them the whole way; where no place shows most of the way there is none', async () => {
  for (const shut of [false, true]) {
    const w = await open(); w.play(30); const s = stayOf(w) as SceneStay, id = s.staying!.focus, from = [...w.frame[id]!.p] as [number, number, number], began = w.now();
    const over = new Mesh(new BoxGeometry(60, .2, 60), new MeshBasicMaterial({ side: 2 })); over.position.set(from[0], 1.95, 0); over.updateMatrixWorld(true); if (shut) drawn[0]!.add(over);
    try {
      const rows = w.play(5, () => { const t = w.now() - began; w.frame[id]!.p = [from[0] + t * .7, Math.min(3, t * .6), from[2]]; });
      const on = rows.filter((r) => r.shot.endsWith(':stair'));
      if (shut) { assert.equal(on.length, 0, 'the way goes through a ceiling'); continue; }
      assert.ok(on.length > 3 * 20, `it stood ${on.length / 20} s`); assert.equal(on.filter((r) => r.cut).length, 1, 'one cut');
      assert.ok(inFrame(w.shot()!.pose as never, 16 / 9, [w.frame[id]!.p[0], w.frame[id]!.p[1] + 1, w.frame[id]!.p[2]]), 'in the picture to the top');
      assert.ok(!w.play(8).at(-1)!.shot.endsWith(':stair'), 'and it ends');
    } finally { drawn[0]!.remove(over); w.close(); }
  }
});
test('#12300: the planner refuses its shot right after a cut: the picture that has just come stands 3 s all the same', async () => {
  const w = await open(); w.play(30); const s = stayOf(w) as SceneStay; assert.ok(s.staying?.auto);
  (w.b as unknown as { stage: { leave(): void } }).stage.leave(); while (!w.play(.05)[0]!.cut) if (w.now() > 90) assert.fail('no cut');
  w.stage.answer = 'reject'; const rows = w.play(6), next = rows.findIndex((r) => r.cut); assert.ok(next > 0 && (next + 1) * .05 >= 2.9, `the next cut after ${((next + 1) * .05).toFixed(2)} s`); w.close();
});
test('#12300: a scene whose people have left the world is over at once', async () => {
  const w = await open(); w.play(30); const s = stayOf(w) as SceneStay, id = s.staying!.id, of = [...(w.b as unknown as { choice: { members: string[] } }).choice.members];
  for (const m of of) delete w.frame[m]; const rows = w.play(6), t = rows.findIndex((r) => r.key !== id) * .05; assert.ok(t >= 0 && t < 2, `left after ${t.toFixed(1)} s`); w.close();
});
test('#12300: the plain view of a followed scene in a house stands in the house, not outdoors before its window', async () => {
  // (the house lies on either side of them, so that one of the two is not where the view would stand by itself)
  for (const to of [1, -1]) for (const axis of [0, 2]) {
    const w = await open(); w.play(30); const s = stayOf(w) as SceneStay, inner = w.b as unknown as { choice: { members: string[] } }, me = w.frame[s.staying!.focus]!.p;
    const roomAt = (...q: [number, number, number]) => ((q[axis]! - me[axis]!) * to > -2 ? 1 : 0); Object.defineProperty(w.b, 'space', { configurable: true, get: () => ({ map: { roomAt } }) });
    s.staying!.view = null; s.staying!.sought = -Infinity; const plain = s.plainShot(inner.choice as never, w.frame, w.now(), drawn); Reflect.deleteProperty(w.b, 'space');
    assert.equal(roomAt(...plain!.pose.position as [number, number, number]), 1, `${to} ${axis}: ${plain!.pose.position}`); w.close();
  }
});
