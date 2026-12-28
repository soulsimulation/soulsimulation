// #10945: the new director in Broadcast itself, beside the opening (#11377) and the channels (#10946); the planner is the stand-in.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Group } from 'three';
import { WorldBroadcast } from '../src/WorldBroadcast.ts';
import { arrivalMark } from '../src/arrival-marks.ts';
import { Opener } from '../src/camera/first-move.ts';
import { channels } from '../src/scene-channels.ts';
import { SceneStay } from '../src/scene-stay.ts';
import { loadScenes } from '../src/scenes-load.ts';
import { fakeStage, loaded, type FakeStage } from './broadcast-stage-fake.ts';
import { activity, world, type Fact } from './broadcast-town-fake.ts';

(globalThis as { location?: unknown }).location = { search: '?director=newsroom', pathname: '/', hash: '' };
let clock = 0; performance.now = () => clock * 1000; Date.now = () => 1.7e12 + clock * 1000;
const ground = { bounds: [-200, -200, 200, 200], levels: [], surfaces: [], obstacles: [], links: [] } as never, drawn = [new Group()], STEP = 1 / 30; // (a slower page is shown no travelling)
await loadScenes(async () => ({ SceneStay, channels, SceneLine: null as never })); arrivalMark('card-done' as never);
type Row = { t: number; key: string; souls: string[]; eye: number[]; fov: number; shot: string; cut: boolean; held: boolean };
/** Souls at their places, what the page's facts say of them, and the planner: a new Soul is a cut, and every `every` s it cuts to their other side with another lens. */
async function open(at: Record<string, [number, number]>, facts: Fact[], more: { director?: () => Promise<unknown>; /** A named view of the town. */ views?: boolean; opening?: boolean; every?: number; seed?: number; /** Whether something drawn hides them from an eye `side` of them. */ hides?: (id: string, side: number) => boolean } = {}) {
  const w = world({ souls: at, facts }), stage: FakeStage = { answer: 'shot', calls: 0, world: w }, over = { id: 'god:heart', label: 'The heart', p: [80, 60, 80], target: [0, 3, 0], radius: 8 };
  const b = new WorldBroadcast({ ...fakeStage(stage), views: () => new Promise(() => {}), first: async () => ({ Opener }), ...(more.director ? { director: more.director, retryMs: 0 } : {}) } as never, more.seed ?? 7), inner = b as unknown as { framing: { souls: string[]; cut: boolean } | null; choice: { key: string } | null; rendered: { reach(): number; clear(): boolean; seen(pose: { position: readonly number[] }, ids: string[]): number }; stage: { follow: { world: unknown }; shot(...a: unknown[]): { pose: { eye: number[]; look: number[]; fov: number; cut: boolean } } } };
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views: more.opening || more.views ? [over] : [] }) as never; if (more.opening) b.opening = over as never;
  clock = 0; const off = channels.subscribe(() => {}); await loaded(); await loaded();
  // (nothing hides anybody; a way round them is free only for the opening)
  if (!more.opening) { inner.rendered.reach = () => 1e9; inner.rendered.clear = () => false; }
  if (more.hides) inner.rendered.seen = (pose, [id]) => more.hides!(id!, Math.sign(pose.position[0]! - at[id!]![0])) ? 0 : 1;
  let t = 0, was = '', cutAt = 0, side = 1; const shot = inner.stage.shot.bind(inner.stage), gone = new Set<string>();
  inner.stage.shot = (...a) => { const s = shot(...a), who = (a[0] as { key: string; focus: string }).focus; if (who !== was || t - cutAt >= (more.every ?? Infinity)) { s.pose.cut = true; cutAt = t; side = who === was ? -side : more.hides && stage.given?.some((g) => g.subject === who) ? -1 : 1; was = who; } s.pose.eye[0] = s.pose.look[0]! + 6 * side; if (more.every) s.pose.fov = side > 0 ? 45 : 32; return s; };
  const play = async (seconds: number) => { const rows: Row[] = [];
    for (let i = 0; i < seconds / STEP; i++) { t += STEP; clock = t; const ids = Object.keys(at).filter((id) => !gone.has(id));
      const s = b.sample(Object.fromEntries(ids.map((id) => [id, { p: [at[id]![0], 0, at[id]![1]], yaw: Math.PI / 2, pitch: 0, roll: 0, activity: 'dance', state: {} }])) as never, Object.fromEntries(ids.map((id) => [id, { kind: 'human', human: { soul: 's_' + id } }])) as never, ground, t / STEP, STEP, 16 / 9, t, STEP, drawn);
      if (s?.pose) rows.push({ t, key: inner.choice?.key ?? '', souls: [...inner.framing?.souls ?? []], eye: [...s.pose.position], fov: s.pose.fov, shot: s.shot, cut: !!inner.framing?.cut, held: 'held' in s }); if (t < .5) await loaded(); } // (what it asks for first loads by itself)
    return rows; };
  return { play, gone, broadcast: b, follow: inner.stage.follow, now: () => t, close: () => { off(); channels.automatic(); } };
}
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!);
/** Where the picture jumps, by itself or in its lens. */
const jumps = (rows: Row[]) => rows.filter((r, i) => i && (apart(r.eye, rows[i - 1]!.eye) > 2 || Math.abs(r.fov - rows[i - 1]!.fov) > .01));
const TOWN: Record<string, [number, number]> = { ada: [0, 0], bo: [1.5, 0], cass: [60, 45], dov: [61.5, 45] }, WORK = [activity(['ada', 'bo'], 0), activity(['cass', 'dov'], 0)];

test('the opening travels to the new director\'s first scene and stays there, also where the page learns its facts late or only after the arrival', async () => {
  for (const seed of [1, 2, 3, 4]) for (const from of [0, 9, 14, 18, 25]) {
    const p = await open(TOWN, WORK, { opening: true, seed }), known = p.follow.world; if (from) p.follow.world = null;
    const rows = [...await p.play(from), ...(p.follow.world = known, await p.play(34 - from))], move = rows.findIndex((r) => r.shot === 'first-move'), there = rows.findIndex((r, i) => i > move && r.shot !== 'first-move'); p.close();
    assert.ok(move > 0 && there > move, `facts from ${from} s: it travels`); assert.deepEqual(jumps(rows.slice(0, rows.findIndex((r) => r.t > rows[there]!.t + 14.9))).map((r) => r.t.toFixed(1)), [], `facts from ${from} s`);
    assert.equal(new Set(rows.slice(there).filter((r) => r.t < rows[there]!.t + 14.9).map((r) => r.souls[0]! < 'c')).size, 1, 'the same scene');
  }
});
test('the time that the first scene stood after the arrival counts: once it is over there, it is left', async () => {
  const p = await open({ ada: [0, 0], cass: [120, 90], dov: [121.5, 90] }, [activity(['ada'], 0, 24), activity(['cass', 'dov'], 24)], { opening: true }), rows = await p.play(60); p.close();
  const there = rows.find((r, i) => i && rows[i - 1]!.shot === 'first-move' && r.shot !== 'first-move')!, left = rows.find((r) => r.t > there.t && r.souls[0] !== 'ada')!;
  assert.equal(there.souls[0], 'ada'); assert.ok(left.t - there.t >= 14.9 && left.t - there.t < 17, `${(left.t - there.t).toFixed(1)} s`);
});
test('a channel is on screen in the next picture and stays; then it goes on elsewhere at once, and every jump on screen is told as a cut', async () => {
  const p = await open(TOWN, WORK, { every: 9 }); await p.play(12); const before = channels.on; channels.step(1); const on = await p.play(90), name = 'scene:' + channels.on;
  assert.equal(before, null); assert.ok(on.every((r) => r.key === name)); const them = [...new Set(on.slice(1).flatMap((r) => r.souls))]; assert.ok(them.length <= 2, them.join());
  channels.automatic(); const after = await p.play(40); assert.ok(after.slice(1).every((r) => !r.key.startsWith('scene:')), 'its own scenes have names of their own'); assert.ok( !after.slice(10, 300).some((r) => r.souls.some((s) => them.includes(s))), 'not back to them, a third of a second later at the latest');
  const all = [...on, ...after], told = new Set(all.filter((r) => r.cut).map((r) => r.t)); for (const r of jumps(all)) assert.ok(told.has(r.t), `${r.t.toFixed(2)} s: a jump nobody was told of`); p.close();
});
test('one lens from cut to cut: by itself, on a channel, and by itself again', async () => {
  const p = await open(TOWN, WORK, { every: 9 }), rows = await p.play(60); channels.step(1); rows.push(...await p.play(60)); channels.automatic(); rows.push(...await p.play(60)); p.close();
  assert.ok(rows.some((r, i) => i && r.fov !== rows[i - 1]!.fov && r.key === rows[i - 1]!.key)); for (let i = 1; i < rows.length; i++) assert.ok(rows[i]!.cut || rows[i]!.fov === rows[i - 1]!.fov, `${rows[i]!.t.toFixed(2)} s: ${rows[i - 1]!.fov} > ${rows[i]!.fov}`);
});
test('a scene is cut to where nothing hides them; one with nothing going on that is hidden from everywhere is not cut to', async () => {
  const at: typeof TOWN = { ada: [0, 0], cass: [60, 45], eve: [-60, 45], finn: [0, 90] }, from = (rows: Row[], id: string) => new Set(rows.filter((r) => r.souls[0] === id).map((r) => Math.sign(r.eye[0]! - at[id]![0])));
  const p = await open(at, [], { hides: (id, side) => id === 'cass' && side > 0 || id === 'eve' }), rows = await p.play(120); p.close(); const later = rows.slice(rows.findIndex((r) => r.key !== rows[0]!.key)); // (the page's first picture has none before it to stand while it is looked at)
  assert.deepEqual([...from(later, 'cass')], [-1]); assert.equal(from(later, 'eve').size, 0); assert.ok(from(later, 'ada').size && from(later, 'finn').size);
  const cuts = later.filter((r) => r.cut).map((r) => r.t); assert.ok(cuts.slice(1).every((t, i) => t - cuts[i]! >= 5.95), cuts.map((t) => t.toFixed(1)).join());
});
test('the look at a first picture is over with the cut to it: none while the scene runs, and somebody who passes before it for a moment ends no shot', async () => {
  let passes = false; const p = await open({ ada: [0, 0], cass: [60, 45], finn: [0, 90] }, [], { hides: () => passes }), b = p.broadcast as unknown as { rendered: { seen(...a: unknown[]): number }; watchEmpty(...a: unknown[]): void; stage: { screen(...a: unknown[]): void } };
  let other = false, looks: number[] = [], left: number[] = []; const seen = b.rendered.seen, watch = b.watchEmpty.bind(b), screen = b.stage.screen.bind(b.stage);
  b.watchEmpty = (...a) => { other = true; try { watch(...a); } finally { other = false; } }; b.rendered.seen = (...a) => { if (!other) looks.push(p.now()); return seen(...a); }; b.stage.screen = (...a) => { left.push(p.now()); screen(...a); };
  const rows = await p.play(20), cuts: number[] = [], jumped = () => rows.filter((r, i) => i && apart(r.eye, rows[i - 1]!.eye) > 2).map((r) => r.t);
  for (let i = 0; i < 12; i++) { const n = jumped().length; while (jumped().length === n) rows.push(...await p.play(STEP)); cuts.push(rows.at(-1)!.t); rows.push(...await p.play(2)); passes = true; rows.push(...await p.play(.1)); passes = false; }
  p.close(); assert.ok(looks.length, 'the first pictures are looked at'); assert.deepEqual(left, []);
  for (const t of looks.filter((t) => t > 20)) assert.ok(cuts.some((c) => c - t >= -1e-6 && c - t <= .34), `${t.toFixed(2)} s: a look with no cut`);
  assert.ok(jumped().slice(1).every((t, i) => t - jumped()[i]! >= 5.95));
});
test('the old picture stands still for a third of a second at most while the next ones are looked at, whichever they are, also where every place is hidden', async () => {
  const three: Record<string, [number, number]> = { ada: [0, 0], cass: [60, 45], finn: [0, 90] };
  for (const at of [three, { ada: three.ada! }]) for (const views of [false, true]) for (const hidden of [() => false, () => true, (id: string) => id !== 'finn']) { const p = await open(at, [], { hides: hidden, views }), rows = await p.play(90); p.close();
    let from = 0, looks = 0; for (let i = 1; i < rows.length; i++) { if (!rows[i]!.held) { from = i; continue; } if (rows[i]!.shot.endsWith(':look')) looks++;
      assert.ok(rows[i]!.t - rows[from]!.t <= 1 / 3 + 1e-6, `${Object.keys(at)} ${views}: from ${rows[from]!.t.toFixed(2)} s it stands until ${rows[i]!.t.toFixed(2)} s`); assert.ok(apart(rows[i]!.eye, rows[from]!.eye) < 1e-6); }
    if (at === three && hidden('ada')) assert.ok(looks > 0, 'something was looked at'); }
});
test('a director whose code does not come leaves the one before it in charge, and the planner films on; one that comes at the second try directs', async () => {
  for (const fails of [1, 2]) { let asked = 0; const director = async () => { if (++asked <= fails) throw Error('offline'); return import('../src/camera/directors/newsroom.ts'); };
    const p = await open(TOWN, WORK, { director }), rows = await p.play(20), who = (p.broadcast as unknown as { picker: { name?: string } }).picker; p.close();
    assert.equal(asked, 2); assert.equal(who.name === 'newsroom', fails === 1); assert.ok(rows.some((r) => r.souls.length > 0 && !r.held), 'Souls are filmed'); }
});
