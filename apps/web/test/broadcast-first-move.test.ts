import assert from 'node:assert/strict';
import { afterEach, beforeEach, test } from 'node:test';
import * as THREE from 'three';
import { WorldBroadcast } from '../src/camera/WorldBroadcast.ts';
import { arrivalMark } from '../src/start/arrival-marks.ts';
import { BOWS, FIRST_MOVE, FirstMove, measure, Opener, OPENS, Search, wayBy, type Look, type Drawn } from '../src/camera/first-move.ts';
import { Lens, NEAR, Sequences, SEQUENCES, type Beat } from '../src/camera/broadcast-sequences.ts';
import { onScreen, SHARES, type MoveIn } from '../src/camera/broadcast-moves.ts';
import { fakeStage, loaded } from './broadcast-stage-fake.ts';
import { loadIndoors } from '../src/camera/interior-load.ts';

// (as on a page whose indoor camera has come)
await loadIndoors();

// #11377: once an opening the camera travels from the overview to the first scene, then only cuts.
// The page looks for a way for a few milliseconds a picture. Here each look at the clock is 0.05 ms later, so every picture does the same share of the search on a fast machine and on a busy one.
const machine = performance.now; let ms = 0;
beforeEach(() => { ms = 0; performance.now = () => ms += .05; }); afterEach(() => { performance.now = machine; });
type V3 = [number, number, number];
const apart = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);
const turned = (a: Look, b: Look) => { const d = (p: Look) => { const v = p.target.map((x, i) => x - p.position[i]), l = Math.hypot(...v); return v.map(x => x / l); }, [u, v] = [d(a), d(b)]; return Math.acos(Math.min(1, u[0] * v[0] + u[1] * v[1] + u[2] * v[2])) * 180 / Math.PI; };
const air: Drawn = { clear: () => true, open: () => true };
/** Boxes `[x0, y0, z0, x1, y1, z1]`, sampled every 20 cm. */
const boxes = (list: readonly (readonly number[])[]): Drawn => {
  const inside = (p: readonly number[], r = 0) => list.some(b => [0, 1, 2].every(i => p[i] > b[i] - r && p[i] < b[i + 3] + r));
  return { clear: (p, r) => !inside(p, r), open: (a, b) => { const n = Math.ceil(apart(a, b) / .2); for (let i = 0; i <= n; i++) if (inside(a.map((x, k) => x + (b[k] - x) * i / n))) return false; return true; } };
};
const OVER = 'tour:push:world:first';
const over: Look = { position: [80, 60, 80], target: [0, 3, 0], fov: 45 };
const scene = (at: readonly number[], from: readonly number[]): Look => ({ position: [at[0] + from[0], at[1] + 2, at[2] + from[1]], target: [at[0], at[1] + 1, at[2]], fov: 45 });
const found = (a: Look, b: Look, drawn = air, bodies: V3[] = []) => { const s = new Search(a, b, bodies); s.go(drawn, () => false); return s.found; };

test('a move sets off and arrives softly, within its speed and turn, in 8 to 15 s by the distance, at the scene\'s own picture and with the overview\'s lens', () => {
  let short = 0, long = 0;
  for (const [a, b] of [[over, scene([0, 0, 0], [6, 5])], [over, scene([30, 0, -20], [5, 6])], [{ position: [30, 18, 5], target: [0, 2, 0], fov: 45 } as Look, scene([4, 0, 0], [6, 0])], [{ position: [200, 110, 60], target: [0, 0, 0], fov: 45 } as Look, scene([-20, 0, 10], [6, 3])]] as const) {
    const f = found(a, b)!; assert.ok(f, 'a way'); const m = new FirstMove(f), seen: Look[] = [m.picture(0, a, b)];
    while (!m.arrived) seen.push(m.picture(1 / 30, a, b));
    assert.ok(apart(seen[0].position, a.position) < 1e-6 && turned(seen[0], a) < 1e-4, 'from the overview as it stands'); const end = seen.at(-1)!;
    assert.ok(apart(end.position, b.position) < 1e-6 && apart(end.target, b.target) < 1e-6, 'to the scene as it stands');
    assert.ok(f.m.seconds >= 8 && f.m.seconds <= 15); short = short || f.m.seconds; long = f.m.seconds;
    const speeds = seen.slice(1).map((q, i) => apart(q.position, seen[i].position) * 30), top = Math.max(...speeds);
    assert.ok(speeds[3] < top * .1 && speeds.at(-3)! < top * .1, 'softly');
    for (let i = 1; i < speeds.length; i++) assert.ok(Math.abs(speeds[i] - speeds[i - 1]) < top * .06, 'no hop in its speed');
    assert.ok(seen.every(q => q.fov === 45)); for (let i = 1; i < seen.length; i++) assert.ok(turned(seen[i], seen[i - 1]) * 30 <= FIRST_MOVE.turn * FIRST_MOVE.most + .1);
  }
  assert.ok(long > short || long === 15);
});

test('the goal is in the picture before half way and stays there, near the middle; the horizon goes for a moment at most', () => {
  let n = 0;
  for (const [dist, high] of [[45, 28], [70, 35], [110, 45]]) for (const off of [0, 30, 60]) for (const side of [0, 60, 120, 180]) for (const hand of [1, -1]) {
    const o = off * hand * Math.PI / 180, e = side * Math.PI / 180, a: Look = { position: [0, high, dist], target: [Math.sin(o) * dist * 1.6, 0, dist - Math.cos(o) * dist * 1.6], fov: 45 }, b: Look = { position: [Math.sin(e) * 7, 2.4, Math.cos(e) * 7], target: [0, 1, 0], fov: 45 }, what = `${dist} m, ${off * hand} to the side, seen from ${side}`;
    const s = new Search(a, b); s.go(air, () => false); assert.ok(s.found, what); const m = new FirstMove(s.found), many = Math.round(m.way.seconds * 30); let gone = 0;
    for (let i = 1; i <= many; i++) { const q = m.picture(1 / 30, a, b), v = q.target.map((x, k) => x - q.position[k]); if (-Math.atan2(v[1], Math.hypot(v[0], v[2])) > 23 * Math.PI / 180) gone += 1 / 30;
      const inside = (margin: number) => onScreen(q.position, q.target, 45, 16 / 9, b.target, margin); if (i >= many * .47) assert.ok(inside(.95), `${what}: out of the picture at ${(i / 30).toFixed(1)} s`); for (const [from, near] of [[.55, .7], [.7, .5]]) if (i >= many * from) assert.ok(inside(near), `${what}: far from the middle at ${(i / 30).toFixed(1)} s`); }
    assert.ok(gone <= 3.5, `${what}: no horizon for ${gone.toFixed(1)} s`); n++;
  }
  assert.equal(n, 72);
});

test('it goes round what stands in the way, and there is none where no bow is free', () => {
  const b = scene([0, 0, 0], [6, 5]), plain = found(over, b)!.way, half = plain.eye(.5), wall = [half[0] - 6, 0, half[2] - 6, half[0] + 6, half[1] + 4, half[2] + 6], w = boxes([wall]);
  const f = found(over, b, w)!; assert.ok(f, 'another bow');
  for (let x = 0; x <= 1; x += .005) assert.ok(w.clear(f.way.eye(x), .5), `${x}`);
  assert.equal(found(over, b, { clear: p => p[1] > 8 && p[1] < 50, open: () => false }), null);
  const body: V3 = [plain.eye(.7)[0], plain.eye(.7)[1] - 1, plain.eye(.7)[2]], g = found(over, b, air, [body]); assert.ok(!g || g.way !== plain); if (g) for (let x = 0; x <= 1; x += .005) assert.ok(apart(g.way.eye(x), [body[0], body[1] + 1, body[2]]) > 1.5);
  assert.ok(BOWS.every(o => { const r = wayBy(over, scene([78, 0, 78], [-3, -3]), o); return !r || measure(r.way).turn <= FIRST_MOVE.turn * FIRST_MOVE.most; }), 'none that turns in a hurry');
});

test('the end goes with Souls who walk on; the scene taken from elsewhere is faded over to, or waits until after the arrival when little is left', () => {
  const at = (x: number): Look => scene([x, 0, 0], [6, 5]);
  const f = found(over, at(0))!, m = new FirstMove(f); let last = m.picture(0, over, at(0)), t = 0, q = last;
  while (!m.arrived) { t += 1 / 30; q = m.picture(1 / 30, over, at(t * 1.2)); assert.ok(apart(q.position, last.position) * 30 < f.m.speed + 3); last = q; }
  assert.ok(apart(q.position, at(t * 1.2).position) < 1e-6);
  for (const [when, waits] of [[.4, false], [.85, true]] as const) {
    const n = new FirstMove(f), other = scene([0, 0, 0], [-5, 6]); last = n.picture(0, over, at(0)); let top = 0, turn = 0;
    while (!n.arrived) { const b = n.t < when * f.m.seconds ? at(0) : other; q = n.picture(1 / 30, over, b); top = Math.max(top, apart(q.position, last.position) * 30); turn = Math.max(turn, turned(q, last) * 30); last = q; }
    assert.ok(top < f.m.speed * 1.3 + 2 && turn < 40, `no jump: ${top.toFixed(1)} m/s, ${turn.toFixed(1)} degrees/s`); assert.equal(n.waits, waits);
    assert.ok(apart(q.position, (waits ? at(0) : other).position) < .01);
  }
});

test('its Soul comes toward the camera and past it: a cut, never a swing round after it', () => {
  let swung = 0;
  for (const side of [0, 90, 180, 270]) for (const when of [.6, .75, .85]) {
    const a = side * Math.PI / 180, b = scene([0, 0, 0], [Math.cos(a) * 6, Math.sin(a) * 6]), f = found(over, b); if (!f) continue; const o = new Opener(); let last: Look | null = null, top = 0, on = '', gone = 0;
    for (let t = 0; t < 22 && on !== 'cut' && on !== 'scene'; t += 1 / 30) {
      const m = o.move; if (m && m.t > when * f.m.seconds) gone += 1 / 30; const e = m && last ? last.position : b.position, k = Math.min(1.6, gone * .9), aim: V3 = [b.target[0] + (e[0] - b.target[0]) * k, b.target[1], b.target[2] + (e[2] - b.target[2]) * k + (gone ? 1.6 * Math.min(1, gone) : 0)];
      const r = o.step({ now: t, over, since: 0, scene: { key: 'a', pose: { ...b, target: aim } }, still: false, bodies: [], rays: (_, run) => run(air) }); on = r.on; if (on === 'move') { if (last) top = Math.max(top, turned(r.pose, last) * 30); last = r.pose; }
    }
    assert.ok(top <= 2 * FIRST_MOVE.turn + .5, `${side} ${when}: ${top.toFixed(0)} degrees a second`); if (o.why === 'it would swing round') swung++;
  }
  assert.ok(swung >= 6, `${swung}`);
});

test('what is drawn only from near and stands in the way is gone round, softly and with no cut; the end stays the scene\'s picture', () => {
  let round = 0, cut = 0, n = 0; const why: string[] = [];
  for (const side of [0, 60, 120, 180, 240, 300]) for (const part of [.55, .7, .82]) for (const when of [4.5, 6]) {
    const s = side * Math.PI / 180, b = scene([0, 0, 0], [Math.cos(s) * 5.5, Math.sin(s) * 5.5]), f = found(over, b); if (!f) continue; n++;
    // (a post 4 m high or as high as the way there, and a line of lights 6 m long on it)
    const p = f.way.eye(part), top = Math.max(4, p[1] + .3), post: Box[] = [[p[0] - .15, 0, p[2] - .15, p[0] + .15, top, p[2] + .15], [p[0] - 3, top - .3, p[2] - .1, p[0] + 3, top, p[2] + .1]], world = boxes(post);
    const o = new Opener(), seen: Look[] = []; let on = '', at = 0;
    for (let t = 0; t < 22 && on !== 'cut' && on !== 'scene'; t += 1 / 30) { const r = o.step({ now: t, over, since: 0, scene: { key: 'a', pose: b }, still: false, bodies: [], rays: (_, run) => run(t > when ? world : air) }); on = r.on; if (on === 'move') seen.push(r.pose); at = t; }
    if (on === 'cut') { cut++; why.push(`${side} ${part} ${when}: at ${at.toFixed(1)}`); continue; }
    if (o.move!.rounds.length) round++;
    const speed = seen.slice(1).map((q, i) => apart(q.position, seen[i].position) * 30); for (let i = 1; i < speed.length; i++) assert.ok(Math.abs(speed[i] - speed[i - 1]) < f.m.speed * .08, `${side} ${part} ${when}: a hop at ${(i / 30).toFixed(1)} s`);
    for (let i = 1; i < seen.length; i++) assert.ok(turned(seen[i], seen[i - 1]) * 30 < 25, `${side} ${part} ${when}: turns ${(turned(seen[i], seen[i - 1]) * 30).toFixed(0)} degrees a second`);
    for (const q of seen) assert.ok(world.clear(q.position, .4), `${side} ${part} ${when}: too close to it`); assert.ok(apart(seen.at(-1)!.position, b.position) < .05);
  }
  assert.ok(n >= 30 && round >= n * .7 && cut <= n * .15, `${n} ways: ${round} gone round, ${cut} cut: ${why.join('; ')}`);
});

test('a page that stood still for a second goes on from where it was; something built into the way ends the move with a cut', () => {
  const b = scene([0, 0, 0], [6, 5]), f = found(over, b)!, m = new FirstMove(f); let q = m.picture(0, over, b); for (let i = 0; i < 120; i++) q = m.picture(1 / 30, over, b);
  const on = m.picture(1, over, b); assert.ok(apart(on.position, q.position) < f.m.speed * FIRST_MOVE.step + .1);
  const o = new Opener(), half = f.way.eye(.6), wall = boxes([[half[0] - 9, 0, half[2] - 9, half[0] + 9, half[1] + 9, half[2] + 9]]); let built = false, r; const said: string[] = [];
  for (let t = 0; t < 14; t += 1 / 30) { if (t > 4) built = true; r = o.step({ now: t, over, since: 0, scene: { key: 'a', pose: b }, still: false, bodies: [], rays: (_, run) => run(built ? wall : air) }); if (said.at(-1) !== r.on) said.push(r.on); if (r.on === 'cut') break; }
  assert.deepEqual(said, ['over', 'move', 'cut']); assert.equal(r!.kept, true); assert.equal(o.why, 'something stands in the way');
});

/** A page: Souls, a place or two, and the opening on the first of them. */
async function page(souls: Record<string, { p: V3; activity?: string }>, more: { sleep?: string[]; card?: number; stage?: ReturnType<typeof fakeStage>; open?: boolean } = {}) {
  if (more.card === undefined) arrivalMark('card-done' as never);
  const views = [{ id: 'god:heart', label: 'The heart', p: [80, 60, 80] as V3, target: [0, 3, 0] as V3, radius: 8 }, { id: 'god:hall', label: 'The hall', p: [-30, 12, 30] as V3, target: [-50, 2, 10] as V3, radius: 8 }];
  const b = new WorldBroadcast({ ...(more.stage ?? fakeStage()), views: () => new Promise(() => {}), first: async () => ({ Opener }) }, 7), inner = b as unknown as { choice: { key: string } | null; overview: unknown };
  b.hints = () => ({ soulEntity: () => null, eden: false, daylight: .8, views, ...(more.sleep ? { sleep: () => new Map(Object.keys(souls).map(id => [id, more.sleep!.includes(id)])) } : {}) });
  if (more.open !== false) b.opening = views[0]; await loaded(); let tick = 100;
  const ground = { bounds: [-200, -200, 200, 200], levels: [], surfaces: [], obstacles: [], links: [] } as never;
  const at = async (t: number) => { const frame = Object.fromEntries(Object.entries(souls).map(([id, s]) => [id, { p: s.p, yaw: 0, activity: s.activity ?? 'idle', state: {} }])) as never; const s = b.sample(frame, Object.fromEntries(Object.keys(souls).map(id => [id, { kind: 'human' }])) as never, ground, tick++, .05, 16 / 9, t, 1 / 30); if (t < .5) await loaded(); return s; };
  return { b, inner, at };
}
const film = async (p: Awaited<ReturnType<typeof page>>, from: number, to: number, each: (t: number) => void = () => {}) => { const out: { t: number; pose: Look; shot: string }[] = []; for (let t = from; t < to; t += 1 / 30) { each(t); const s = await p.at(t); if (s?.pose) out.push({ t, pose: { position: [...s.pose.position], target: [...s.pose.target], fov: s.pose.fov }, shot: s.shot }); } return out; };
/** Where a film jumps. */
const cuts = (f: { t: number; pose: Look }[]) => f.flatMap((q, i) => i && (apart(q.pose.position, f[i - 1].pose.position) > 2 || turned(q.pose, f[i - 1].pose) > 3) ? [+q.t.toFixed(2)] : []);

test('behind the card only the overview is filmed, however long it is up; the standing and the move count from its end', async () => {
  const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }, { card: 25 }), inner = p.inner as unknown as { choice: unknown; cardAt: number; search: unknown };
  for (const q of await film(p, 0, 25, () => assert.equal(inner.choice, null, 'nobody is chosen, so no second picture is made ready'))) { assert.equal(q.shot, OVER); assert.ok(apart(q.pose.position, [80, 60, 80]) < 2); }
  arrivalMark('card-done' as never); await loaded(); inner.cardAt = 25;
  const f = await film(p, 25, 45), off = f.find(q => q.shot === 'first-move')!.t - 25; assert.ok(off >= OPENS.stands && off < OPENS.stands + .8, `it stands ${off} s after the card`); assert.deepEqual(cuts(f), []);
});

test('the standing counts from when the arrival\'s light is off the world, not from when it begins to go; a light that never goes is not waited for', async () => {
  const g = globalThis as { document?: unknown }, was = g.document; let lit = true; g.document = { querySelector: () => lit ? {} : null };
  try {
    for (const goes of [3, Infinity]) {
      const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }), choice = () => (p.inner as unknown as { choice: unknown }).choice; lit = true;
      const f = await film(p, 0, 26, t => { lit = t < goes; if (t < Math.min(goes, 8) - .1) assert.equal(choice(), null, 'nothing is filmed behind the light'); }), off = f.find(q => q.shot === 'first-move')!.t - Math.min(goes, 8);
      assert.ok(off >= OPENS.stands && off < OPENS.stands + .8, `it stands ${off} s after the light`); assert.deepEqual(cuts(f), []);
    }
  } finally { if (was === undefined) delete g.document; else g.document = was; }
});

test('a page opens on its overview, travels once to the first scene and stays there; after that only cuts', async () => {
  const p = await page({ a: { p: [0, 0, 0], activity: 'dance' }, b: { p: [120, 0, 90] } }); assert.equal(p.b.opensOnOverview, true, 'said before its first picture'); const f = await film(p, 0, 70); assert.equal(p.b.opensOnOverview, false);
  assert.ok(apart(f[0].pose.position, [80, 60, 80]) < 1e-6); const off = f.find(q => q.shot === 'first-move')!.t, first = f.find(q => q.shot !== OVER && q.shot !== 'first-move')!;
  assert.ok(off >= OPENS.stands && off < OPENS.stands + .5, `it stands ${off} s`); assert.ok(first.t - off >= 8 && first.t - off <= 15.2);
  assert.ok(apart(first.pose.position, [6, 2, 6]) < 1e-6, 'the scene\'s own picture'); assert.ok(f.filter(q => q.t <= first.t).every(q => q.pose.fov === 45));
  const c = cuts(f); assert.ok(!c.length || c[0] >= first.t + 6, `no cut before it, nor for a while: ${c}`); assert.ok(f.filter(q => q.t > first.t).every(q => q.shot !== 'first-move' && q.shot !== OVER), 'no second time');
  p.b.reset(); assert.ok((await film(p, 70, 90)).every(q => q.shot !== 'first-move' && q.shot !== OVER), 'nor after the camera was elsewhere');
});

test('input ends it at once and for good; a page that was given no overview is as before', async () => {
  const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }); assert.equal((await film(p, 0, 6)).at(-1)!.shot, 'first-move'); p.b.reset();
  assert.ok((await film(p, 6, 30)).every(q => q.shot !== 'first-move' && q.shot !== OVER));
  assert.ok((await film(await page({ a: { p: [0, 0, 0] } }, { open: false }), 0, 20)).every(q => q.shot !== 'first-move' && q.shot !== OVER));
});

test('less motion: the overview, then a cut', async () => {
  const g = globalThis as { matchMedia?: unknown }; g.matchMedia = () => ({ matches: true });
  try { const f = await film(await page({ a: { p: [0, 0, 0], activity: 'dance' } }), 0, 12); assert.ok(f.every(q => q.shot !== 'first-move')); assert.equal(cuts(f).length, 1); assert.ok(Math.abs(cuts(f)[0] - OPENS.still) < .3); }
  finally { delete g.matchMedia; }
});

test('not to a sleeper while somebody is awake; where nobody is, or nobody is there, the overview stands 15 s and nothing is travelled to', async () => {
  const p = await page({ a: { p: [0, 0, 0], activity: 'sleep' }, b: { p: [30, 0, 10] } }, { sleep: ['a'] }); const f = await film(p, 0, 20); assert.ok(apart(f.at(-1)!.pose.position, [36, 2, 16]) < 1e-6);
  for (const souls of [{ a: { p: [0, 0, 0] as V3, activity: 'sleep' } }, {}] as Record<string, { p: V3; activity?: string }>[]) {
    const g = await film(await page(souls, { sleep: ['a'] }), 0, 25), left = g.find(q => q.shot !== OVER)!; assert.ok(left.t >= OPENS.alone && left.t < OPENS.alone + 1, `left at ${left.t}`); assert.ok(!g.some(q => q.shot === 'first-move'));
    const over = g.filter(q => q.shot === OVER); assert.ok(over.every((q, i) => !i || apart(q.pose.position, over[i - 1].pose.position) * 30 <= 1 && q.pose.fov === over[0].pose.fov), 'at most a slow push, the lens as it was');
  }
});

test('somebody who walks is no first scene while somebody stays; where all walk, one of them is gone to', async () => {
  const walk = (p: V3, t: number): V3 => [p[0] + 1.4 * t, 0, p[2]];
  const souls: Record<string, { p: V3; activity?: string }> = { a: { p: [0, 0, 0], activity: 'talk' }, b: { p: [30, 0, 10] } }, page1 = await page(souls), f = await film(page1, 0, 20, t => { souls.a.p = walk([0, 0, 0], t); });
  assert.ok(f.some(q => q.shot === 'first-move')); assert.deepEqual(cuts(f), []); assert.ok(apart(f.at(-1)!.pose.position, [36, 2, 16]) < 1e-6, 'at the one who stays');
  // (the one it is about to go to sets off: the other one)
  const later: Record<string, { p: V3; activity?: string }> = { a: { p: [0, 0, 0], activity: 'dance' }, b: { p: [30, 0, 10] } }, g = await film(await page(later), 0, 20, t => { if (t > 1.2) later.a.p = walk([0, 0, 0], t - 1.2); });
  assert.deepEqual(cuts(g), []); assert.ok(apart(g.at(-1)!.pose.position, [36, 2, 16]) < 1e-6, 'at the one who stayed');
  const alone: Record<string, { p: V3; activity?: string }> = { a: { p: [0, 0, 0] } }, h = await film(await page(alone), 0, 12, t => { alone.a.p = walk([0, 0, 0], t); }); assert.ok(h.some(q => q.shot === 'first-move'), 'better than nobody');
});

test('the page says whom it shows once that Soul can be recognised: not over the overview, and before the camera is there', async () => {
  const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }), said: { t: number; who: string | null; far: number; shot: string }[] = [];
  for (let t = 0; t < 22; t += 1 / 30) { const s = await p.at(t); if (s?.pose) said.push({ t, who: p.b.subject, far: apart(s.pose.position, [0, 1, 0]), shot: s.shot }); }
  assert.ok(said.filter(q => q.shot === OVER).every(q => q.who === null)); const way = said.filter(q => q.shot === 'first-move'); assert.ok(way.length > 200);
  for (const q of way) assert.equal(q.who, 1.7 / (2 * q.far * Math.tan(Math.PI / 8)) >= .08 ? 'a' : null, `${q.far.toFixed(1)} m off`); assert.equal(said.at(-1)!.who, 'a');
});

test('a move that breaks off is a cut in the rundown too, though the planner went on filming behind it', async () => {
  // (the real planner, given a picture near its own, goes on from there and marks no cut)
  const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }), stage = (p.b as unknown as { stage: { shot(...a: unknown[]): { pose?: object } | null } }).stage, film0 = stage.shot.bind(stage); stage.shot = (...a) => { const s = film0(...a); return s?.pose ? { ...s, pose: { ...s.pose, cut: false } } : s; };
  let t = 0, was = '', first: { shot: string; planned?: { cut?: boolean } } | null = null;
  // (from the seventh second on the page is too slow for it)
  while (t < 14 && !first) { const s = await p.at(t); if (s?.pose) { if (was === 'first-move' && s.shot !== was && s.shot !== OVER) first = s as never; if (s.shot === 'first-move') was = s.shot; } t += t < 7 ? 1 / 30 : .2; }
  assert.ok(first, 'it broke off'); assert.ok(t > 7 && t < 12, `${t}`); assert.equal(first.planned?.cut, true);
});

test('nobody there, and a Soul comes in while the overview stands: the usual opening begins from there, a travel or, too far off, a cut', async () => {
  for (const [at, how] of [[[0, 0, 0], 'first-move'], [[-150, 0, -150], 'cut']] as [V3, string][]) {
    const souls: Record<string, { p: V3; activity?: string }> = {}, p = await page(souls), f = await film(p, 0, 34, t => { if (t > 12) souls.a ??= { p: at, activity: 'dance' }; });
    const left = f.find(q => q.shot !== OVER)!; assert.ok(left.t > 12 && left.t < 14.9, `${how}: left at ${left.t}`); assert.equal(left.shot === 'first-move', how === 'first-move'); assert.equal(cuts(f.filter(q => q.t < 22)).length, how === 'cut' ? 1 : 0);
    assert.ok(apart(f.find(q => q.t > 30)!.pose.position, at) < 12, 'the one who came is on screen');
  }
});

test('the Souls gone on the way, or a scene that can\'t be filmed: a cut, never a move to nobody', async () => {
  const souls: Record<string, { p: V3; activity?: string }> = { a: { p: [0, 0, 0], activity: 'dance' }, b: { p: [30, 0, 0] } }, p = await page(souls);
  const f = await film(p, 0, 15, t => { if (t > 6) delete souls.a; }); assert.equal(cuts(f).length, 1); assert.ok(f.at(-1)!.shot !== 'first-move'); assert.ok(apart(f.at(-1)!.pose.target, [30, 1, 0]) < 1e-6);
  const none = await film(await page({ a: { p: [0, 0, 0] } }, { stage: fakeStage({ answer: null, calls: 0 }) }), 0, OPENS.most - .5); assert.ok(none.every(q => q.shot === OVER));
});

test('it is on its way to all who are together, not to one of them; the beat runs its length from the arrival', () => {
  const p = new Sequences(1), c = { key: 'conversation:a', focus: 'a', members: ['a', 'b'], tier: 1 as const }, g = { id: 'group:1', age: Infinity, members: ['a', 'b'], cast: ['a', 'b'] };
  const at = (t: number, there = true) => { const b = p.next(t, c, there ? g : null, t, 0); assert.ok('kind' in b); if (b.move === 'round') p.refuse(); return p.beat!; };
  p.hold = 'choosing'; assert.equal(at(0, false).kind, 'soul', 'nobody is known to be together yet'); at(.1); at(.2); assert.equal(at(.3).kind, 'scene');
  p.hold = 'going'; for (let t = .4; t < 15; t += .1) assert.equal(at(t).kind, 'scene');
  p.hold = false; const first = at(15), n = SEQUENCES.sequence[0].len[0]; assert.equal(first.kind, 'scene'); assert.ok(first.wide);
  for (let t = 15; t < 14.9 + n; t += .1) assert.equal((p.next(t, c, g, 15, 0) as Beat).why, first.why, `${t}`);
});

test('a group that is known only when the camera has set off waits: the shot it goes to stays the same one, and has its length after the arrival', () => {
  const p = new Sequences(1), c = { key: 'conversation:a', focus: 'a', members: ['a', 'b'], tier: 1 as const }, g = { id: 'group:1', age: Infinity, members: ['a', 'b'], cast: ['a', 'b'] };
  p.hold = 'choosing'; p.next(0, c, null, -9, 0); p.hold = 'going'; const b = p.beat!; assert.equal(b.kind, 'soul');
  for (let t = .1; t < 14; t += .1) { p.next(t, c, g, t, 0); assert.equal(p.beat!.kind, 'soul'); } assert.ok((p.beat as unknown as { until: number }).until > 14 + 2, 'its length is still before it');
});

/** How tall a Soul is that sits (m), as at a fire. */
const SITS = 1.25;
test('it arrives at the whole group: every head well inside the picture, with the overview\'s lens, on a computer and on a phone', () => {
  // (#11412: a wide of something going on asks for a narrower lens: the camera comes nearer for that too)
  const going = (scale: string, k: number) => scale === 'W' && k % 2 ? { least: SHARES.going } : {};
  const fire: V3[] = [[-1.6, 0, 0], [1.6, 0, .4], [.2, 0, 1.7]]; let nearer = 0, back = 0, all = 0, most = 0;
  for (const aspect of [16 / 9, 390 / 844]) for (const scale of ['W', 'M', 'C'] as const) for (let k = 0; k < 24; k++) for (const [far, up, aim] of [[7, 2.2, 0], [9, 3, .5], [5, 1.8, -.6], [12, 4, 0]]) {
    const wide = aspect < 1 ? 2 : 1, a = k * Math.PI / 12, eye: V3 = [Math.cos(a) * far * wide, up, Math.sin(a) * far * wide], look: V3 = [aim, 1, aim], m: MoveIn = { t: 0, pose: { eye, look, fov: 45, cut: false }, aspect, beat: {}, kind: 'scene', wide: scale === 'W', souls: fire, shown: 45, ask: { scale, move: 'still', ...going(scale, k) } } as MoveIn;
    const l = new Lens(), n = l.nearer(m, m.ask!); if (n < 1) nearer++; if (n > 1) back++;
    let d = l.apply(m); for (let t = 0; t < 5; t += 1 / 30) d = l.apply({ ...m, t, pose: { ...m.pose, eye: l.stand(m, n) } });
    const off = Math.max(...[.3, .4, .5, .6, .7, .75, .8, .85, .9, .95, 1].filter(x => !fire.every(p => onScreen(d.eye, d.look, d.fov, aspect, [p[0], p[1] + 1.7, p[2]], x))), 0);
    all++; if (n < NEAR.back) assert.ok(off < .85, `${aspect} ${scale} ${k} ${far}: ${n}, ${off}, lens ${d.fov}`); else most++;
  }
  // (a wide from 22 m off, as a real page had it: nobody is a few pixels tall)
  for (const aspect of [16 / 9, 390 / 844]) for (const scale of ['W', 'M'] as const) for (let k = 0; k < 24; k++) {
    const b = k * Math.PI / 12, m = { t: 0, pose: { eye: [Math.cos(b) * 21, 7.7, Math.sin(b) * 21], look: [0, 1, 0], fov: 45, cut: false }, aspect, beat: {}, kind: 'scene', wide: scale === 'W', souls: fire, shown: 45, ask: { scale, move: 'still', ...going(scale, k) } } as unknown as MoveIn;
    const l = new Lens(), n = l.nearer(m, m.ask!), e = l.stand(m, n); let d = l.apply(m); for (let t = 0; t < 5; t += 1 / 30) d = l.apply({ ...m, t, pose: { ...m.pose, eye: e } });
    const tall = SITS / (2 * apart(e, [fire[0][0], .7, fire[0][2]]) * Math.tan(22.5 * Math.PI / 180));
    if (aspect > 1) assert.ok(tall >= .2, `${scale} ${k}: a sitting Soul fills ${tall.toFixed(2)} of the height`);
    else { // (upright: as large as every head allows: a little nearer, and one is out)
      let q = l.apply(m); const at = l.stand(m, n - .06); for (let t = 5; t < 10; t += 1 / 30) q = l.apply({ ...m, t, pose: { ...m.pose, eye: at } }); assert.ok(tall >= .2 || !fire.every(p => onScreen(q.eye, q.look, q.fov, aspect, [p[0], p[1] + 1.7, p[2]], NEAR.inside)), `phone ${scale} ${k}: ${tall.toFixed(2)}, and there is room`); }
     assert.ok(fire.every(p => onScreen(d.eye, d.look, d.fov, aspect, [p[0], p[1] + 1.7, p[2]], .85)), `${aspect} ${scale} ${k}: heads`); assert.ok(Math.abs(d.fov - 45) < .01);
  }
  assert.ok(nearer > 20 && most < all / 10, `${all}: ${nearer} nearer, ${back} further back, ${most} as far as it goes`);
});

test('where something goes on the picture it came to stands 15 s or more, whatever happens elsewhere; the programme keeps its beat as long', async () => {
  const souls: Record<string, { p: V3; activity?: string }> = { a: { p: [0, 0, 0], activity: 'dance' }, b: { p: [120, 0, 90] }, c: { p: [118, 0, 90] } }, p = await page(souls); let there: number | null = null;
  const f = await film(p, 0, 60, t => { if (t > 5 && there === null && p.inner.overview === null) there = t; if (there !== null && t > there + 3) { souls.a.activity = 'idle'; souls.b.activity = souls.c.activity = 'dance'; } });
  const first = f.find(q => q.shot !== OVER && q.shot !== 'first-move')!; assert.ok(first && cuts(f).every(t => t >= first.t + 15 - .05), `${first?.t}: ${cuts(f)}`); assert.ok(cuts(f).length, 'and then it goes on');
  const s = new Sequences(1), c = { key: 'conversation:a', focus: 'a', members: ['a', 'b'], tier: 1 as const }, g = { id: 'group:1', age: Infinity, members: ['a', 'b'], cast: ['a', 'b'] }, other = [{ id: 'group:2', age: 60, members: ['x', 'y', 'z'], cast: ['x', 'y', 'z'] }];
  const at = (t: number) => { const b = s.next(t, c, g, 12, 0, () => true, other); if ('kind' in b && b.move === 'round') s.refuse(); return s.beat!; };
  s.hold = 'going'; for (let t = 0; t < 12; t += .1) at(t); s.hold = false; s.stays = 27; const b = at(12);
  for (let t = 12; t < 26.95; t += .1) { const n = at(t); assert.equal(n.lead, b.lead, `${t}`); assert.equal(n.why, b.why, `${t}`); } let after = b; for (let t = 27; t < 40; t += .1) after = at(t); assert.notEqual(after.why, b.why);
});

test('the real planner: on the way it cuts nowhere and keeps the lens; it arrives at all three at the fire and stays there', async () => {
  const g = globalThis as unknown as Record<string, unknown>; g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} }; g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' }; g.window ??= globalThis;
  const { BroadcastStage, sequences } = await import('../src/camera/broadcast-page.ts'), { SpaceMap } = await import('../src/camera/space-map/space-map.ts');
  for (const aspect of [16 / 9, 390 / 844]) for (const seed of [1, 2, 3, 4, 5, 6]) {
    const stage = new BroadcastStage(seed, await sequences(seed)), map = new SpaceMap(), what = `${aspect.toFixed(2)}, seed ${seed}`; stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
    const at: Record<string, V3> = { a: [0, 0, 1.7], b: [-1.6, 0, -.6], c: [1.6, 0, -.6] }, entities = Object.fromEntries(Object.entries(at).map(([id, p]) => [id, { p, yaw: Math.atan2(-p[0], -p[2]), activity: 'talk' }]));
    // (no world is published here: the group finder is given the drawn bodies)
    const finder = (stage as unknown as { finder: { update(t: number, dt: number, input: unknown): unknown } }).finder, found = finder.update.bind(finder); finder.update = (t, dt) => found(t, dt, { bodies: Object.entries(entities).map(([id, e]) => ({ id, p: e.p, facing: e.yaw, active: 1 })), activities: [] });
    let eye: V3 = [80, 60, 80], look: V3 = [0, 3, 0], cutAt = -Infinity, last: { eye: V3; look: V3 } | null = null, beat = '';
    for (let i = 0; i < 30 * 30; i++) {
      const t = i / 30, going = t >= 2.7 && t < 15; stage.arriving = t < 2.7 ? 'choosing' : going ? 'going' : false; if (i === 15 * 30) { stage.stays = t + 15; cutAt = t; }
      const f = { id: 'a', entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, shown: 45, aspect, roots: [] }, ask = () => stage.shot({ key: 'conversation:x', focus: 'a', members: ['a', 'b', 'c'], tier: 1 }, f as never, eye as never, look as never, t, going ? t : cutAt, () => true, new Map());
      let out = ask(); if (out && out !== 'reject' && 'round' in out) { stage.refuse(); out = ask(); } assert.ok(out && out !== 'reject' && !('round' in out), `${what}: nothing at ${t}`);
      const p = out.pose; if (t > 3 && t < 29.9) { assert.ok(!p.cut, `${what}: a cut at ${t.toFixed(1)}`); assert.ok(Math.abs(p.fov - 45) < .01, `${what}: lens ${p.fov} at ${t.toFixed(1)}`); assert.equal(out.beat.kind, 'scene', what); beat ||= String((out.beat as unknown as Beat).why); assert.equal((out.beat as unknown as Beat).why, beat, `${what} at ${t.toFixed(1)}`);
        assert.ok(apart(p.eye, last!.eye) < .2, `${what}: a jump at ${t.toFixed(1)}`); }
      if (t > 14.9 && t < 29.9 && aspect > 1) for (const [id, q] of Object.entries(at)) assert.ok(onScreen(p.eye, p.look, p.fov, aspect, [q[0], q[1] + 1.7, q[2]], .85), `${what}: ${id} at the edge at ${t.toFixed(1)}`);
      if (t > 14.9 && t < 29.9 && aspect > 1) { const tall = SITS / (2 * apart(p.eye, [at.a[0], .7, at.a[2]]) * Math.tan(p.fov * Math.PI / 360)); assert.ok(tall >= .2 && tall < .5, `${what}: a Soul fills ${tall.toFixed(2)} of the height at ${t.toFixed(1)}`); }
      last = { eye: [...p.eye] as unknown as V3, look: [...p.look] as unknown as V3 }; if (p.cut) cutAt = t; eye = p.eye as V3; look = p.look as V3;
    }
  }
});

/** The real stage and planner, the camera on its way from 2.7 to 15 s: its pictures. `change` may move Souls, and say who is filmed. */
async function staged(aspect: number, seed: number, at: Record<string, V3>, change: (t: number) => string[]): Promise<{ t: number; eye: V3; look: V3; fov: number; cut: boolean }[]> {
  const g = globalThis as unknown as Record<string, unknown>; g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} }; g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' }; g.window ??= globalThis;
  const { BroadcastStage, sequences } = await import('../src/camera/broadcast-page.ts'), { SpaceMap } = await import('../src/camera/space-map/space-map.ts');
  const stage = new BroadcastStage(seed, await sequences(seed)), map = new SpaceMap(); stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
  const all = () => Object.fromEntries(Object.entries(at).map(([id, p]) => [id, { p, yaw: 0, activity: 'talk' }]));
  const finder = (stage as unknown as { finder: { update(t: number, dt: number, input: unknown): unknown } }).finder, found = finder.update.bind(finder); finder.update = (t, dt) => found(t, dt, { bodies: Object.entries(at).map(([id, p]) => ({ id, p, facing: 0, active: 1 })), activities: [] });
  let eye: V3 = [80, 60, 80], look: V3 = [0, 3, 0], cutAt = -Infinity; const out: { t: number; eye: V3; look: V3; fov: number; cut: boolean }[] = [];
  for (let i = 0; i < 28 * 30; i++) {
    const t = i / 30, who = change(t); stage.arriving = t < 2.7 ? 'choosing' : t < 15 ? 'going' : false; if (i === 15 * 30) { stage.stays = t + 15; cutAt = t; }
    const f = { id: who[0], entities: all(), chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, shown: 45, aspect, roots: [] }, ask = () => stage.shot({ key: 'conversation:' + who[0], focus: who[0], members: who, tier: 1 }, f as never, eye as never, look as never, t, t < 15 ? t : cutAt, () => true, new Map());
    let r = ask(); if (r && r !== 'reject' && 'round' in r) { stage.refuse(); r = ask(); } if (!r || r === 'reject' || 'round' in r) continue;
    eye = r.pose.eye as V3; look = r.pose.look as V3; if (r.pose.cut) cutAt = t; out.push({ t, eye: [...eye], look: [...look], fov: r.pose.fov, cut: !!r.pose.cut });
  }
  return out;
}

test('several at work far off, near together or not: the overview\'s lens until the next cut, and on a computer every head in as the camera arrives', async () => {
  for (const aspect of [16 / 9, 390 / 844]) for (const seed of [1, 2]) for (const wide of [1, 2.5, 3.5]) {
    const at: Record<string, V3> = { a: [100, 0, wide], b: [100 - wide, 0, -wide * .4], c: [100 + wide, 0, -wide * .4] }, f = await staged(aspect, seed, at, () => ['a', 'b', 'c']), what = `${aspect.toFixed(2)}, seed ${seed}, ${wide} m`, next = f.find(q => q.t > 15.1 && q.cut)?.t ?? Infinity;
    for (const q of f.filter(q => q.t > .5 && q.t < next)) assert.ok(Math.abs(q.fov - 45) < .01, `${what}: lens ${q.fov.toFixed(1)} at ${q.t.toFixed(1)}`);
    const there = f.find(q => q.t >= 15)!; if (aspect > 1) for (const p of Object.values(at)) assert.ok(onScreen(there.eye, there.look, there.fov, aspect, [p[0], p[1] + 1.7, p[2]], .95), `${what}: a head is out`);
  }
});

test('another first scene is chosen while the overview stands, off to another side: the lens is still the overview\'s when the camera arrives', async () => {
  for (const aspect of [16 / 9, 390 / 844]) for (const seed of [1, 2]) for (const [x, z] of [[60, -40], [-60, 40], [0, 60], [-50, -50], [20, 5], [-8, -20]]) {
    const f = await staged(aspect, seed, { a: [0, 0, 1.7], b: [-1.6, 0, -.6], c: [1.6, 0, -.6], d: [x, 0, z], e: [x + 2, 0, z] }, t => t < 1 ? ['a', 'b', 'c'] : ['d', 'e']);
    assert.ok(f.filter(q => q.t >= 15 && q.t < 25).length > 200); for (const q of f.filter(q => q.t > .5 && q.t < 25)) assert.ok(Math.abs(q.fov - 45) < .01, `${aspect.toFixed(2)}, seed ${seed}, to ${x},${z}: lens ${q.fov} at ${q.t.toFixed(1)}`);
  }
});

test('one of the Souls it arrived at leaves: the camera, which stands nearer than the planner has it, does not hop', async () => {
  let eased = 0;
  for (const aspect of [16 / 9, 390 / 844]) for (const seed of [1, 2, 3]) {
    const at: Record<string, V3> = { a: [0, 0, 1.7], b: [-1.6, 0, -.6], d: [60, 0, -40], e: [62, 0, -40], g: [65, 0, -41] }, f = await staged(aspect, seed, at, t => { if (t > 18) delete at.g; return t < 1 ? ['a', 'b'] : t > 18 ? ['d', 'e'] : ['d', 'e', 'g']; });
    const after = f.filter(q => q.t > 17.8 && q.t < 19.8); for (let i = 1; i < after.length; i++) if (!after[i].cut) { const d = apart(after[i].eye, after[i - 1].eye); assert.ok(d < .06, `${aspect.toFixed(2)}, seed ${seed}: ${d.toFixed(2)} m in a picture at ${after[i].t.toFixed(2)}`); if (after[i].t > 18.1 && d > .002) eased++; }
  }
  assert.ok(eased > 20, `it goes there softly (${eased})`);
});

test('a first scene too far from the overview: no travel over the land, a cut to that scene; near enough, it travels', async () => {
  // (the overview looks at 0, 3, 0 from 80, 60, 80; the stand-in stage films a Soul from 6 m beside it)
  for (const [x, goes] of [[1800, false], [-215, false], [-185, true], [-60, true]] as const) {
    const f = await film(await page({ a: { p: [x, 0, 0], activity: 'dance' } }), 0, 24), c = cuts(f);
    assert.ok(apart(f.at(-1)!.pose.target, [x, 1, 0]) < 3, `${x}: it is filmed`);
    assert.equal(f.some(q => q.shot === 'first-move'), goes, `${x} m`);
    if (goes) assert.deepEqual(c, []); else { assert.equal(c.length, 1, `${x}: ${c}`); assert.ok(c[0] >= OPENS.far && c[0] < OPENS.far + 1, `${x}: cut at ${c[0]}`); }
  }
  // (carried off while the camera is on its way)
  const souls: Record<string, { p: V3; activity?: string }> = { a: { p: [0, 0, 0], activity: 'dance' } }, f = await film(await page(souls), 0, 16, t => { if (t > 6) souls.a.p = [900, 0, 0]; });
  assert.ok(f.some(q => q.shot === 'first-move')); assert.equal(cuts(f).length, 1); assert.ok(apart(f.at(-1)!.pose.target, [900, 1, 0]) < 3);
});

test('whoever is awake dances under a roof, where no move goes: the overview stands three seconds, then one cut to them', async () => {
  const p = await page({ a: { p: [120, 0, 20], activity: 'dance' }, b: { p: [122, 0, 20], activity: 'dance' }, c: { p: [-20, 0, 5] } }, { sleep: ['c'] }), b = p.b as unknown as { unfit(b: { id: string }, asleep?: ReadonlySet<string>): boolean }; b.unfit = () => true;
  const f = await film(p, 0, 12), c = cuts(f.filter(q => q.t < 9)); assert.equal(c.length, 1, `${c}`); assert.ok(c[0] >= OPENS.far && c[0] < OPENS.far + .5, `cut at ${c[0]}`);
  assert.ok(!f.some(q => q.shot === 'first-move')); assert.ok(apart(f.find(q => q.t > c[0] + .1)!.pose.target, [121, 1, 20]) < 4, 'to the dancers');
});

test('the planner is told that it only prepares an arrival from the first picture it films, and until the camera is there', async () => {
  const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }), stage = (p.b as unknown as { stage: { arriving?: unknown; shot(...a: unknown[]): unknown } }).stage, film0 = stage.shot.bind(stage), told: unknown[] = [];
  stage.shot = (...a) => { if (told.at(-1) !== (stage.arriving || false)) told.push(stage.arriving || false); return film0(...a); };
  await film(p, 0, 20); assert.deepEqual(told, ['choosing', 'going', false]);
});

test('the way is looked for against what the world says stands there, drawn yet or not: it is round it from the start', async () => {
  const film1 = async (known: boolean) => {
    const p = await page({ a: { p: [0, 0, 0], activity: 'dance' } }), stage = (p.b as unknown as { stage: { follow?: unknown } }).stage;
    // (posts with lights on the straight way to the scene, over 5 m from its end; nothing of them is drawn)
    const posts = boxes([[14, 0, 8, 20, 16, 22]]), asked = { n: 0 };
    if (known) stage.follow = { world: { space: { map: { sight: (ax: number, ay: number, az: number, bx: number, by: number, bz: number) => { asked.n++; return posts.open([ax, ay, az], [bx, by, bz]) ? 0 : 1; } } } } };
    const f = await film(p, 0, 24), way = f.filter(q => q.shot === 'first-move'); return { f, way, through: way.some((q, i) => i > 0 && !posts.open(way[i - 1].pose.position, q.pose.position)), asked: asked.n };
  };
  const blind = await film1(false), knows = await film1(true);
  assert.ok(blind.way.length > 200 && blind.through, 'the posts stand in the way that is taken without the world\'s word');
  assert.ok(knows.asked > 0 && knows.way.length > 200 && !knows.through, 'round them'); assert.deepEqual(cuts(knows.f), []);
  assert.equal((globalThis as unknown as { __soulsFirstMove: { rounds: number } }).__soulsFirstMove.rounds, 0, 'known from the start, so not gone round late');
});

// #12235: the director's own row passed while on the page, which runs it without stories and with its memory filled, one view stood 56 s.
test('#12235: by day with nobody awake the page goes round all views, none for more than 20 s, none back within 60 s', async () => {
  const mat = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });
  for (const n of [5, 9]) {
    const stage = fakeStage(), page = new WorldBroadcast(stage, 9), ground = new THREE.Mesh(new THREE.BoxGeometry(1200, .2, 400), mat), root = new THREE.Group(); ground.position.y = -.1; root.add(ground); root.updateMatrixWorld(true);
    const views = Array.from({ length: n }, (_, k) => ({ id: 'n' + k, label: 'N' + k, type: 'panorama', p: [k * 80, 6, 30] as const, target: [k * 80, 1, 0] as const }));
    const frame = { a: { p: [400, 0, 60], yaw: 0, pitch: 0, roll: 0, activity: 'sleep', state: {} } } as never, records = { a: { kind: 'human' } } as never;
    page.hints = () => ({ soulEntity: () => null, views, daylight: .8, sleep: () => new Map([['a', true]]) }) as never; await loaded();
    const left = new Map<string, number>(), seen = new Set<string>(); let was = '', at = 0;
    for (let t = 0; t < 400; t += .25) {
      const shot = page.sample(frame, records, { bounds: [-22, -22, 600, 60], levels: [], surfaces: [], obstacles: [], links: [] } as never, 100 + t * 20, .05, 16 / 9, t, .25, [root])?.shot ?? '';
      const now = shot.startsWith('tour') ? shot.split(':').pop()! : ''; if (now === was) continue;
      if (was) { assert.ok(t - at <= 20, `${n} views: ${was} for ${t - at} s`); left.set(was, t); }
      if (now) { seen.add(now); const l = left.get(now); assert.ok(l === undefined || t - l >= 60, `${n} views: ${now} back after ${t - l!} s`); }
      was = now; at = t;
    }
    assert.equal(seen.size, n);
  }
});
