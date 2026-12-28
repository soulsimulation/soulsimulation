// Broadcast's lens belongs to the shot: chosen on the cut, it stands until the next one (broadcast-sequences.ts `Lens`). It
// used to follow the Soul's distance, so the world bent round a Soul the camera came near to.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { bodyPoints } from '../broadcast-empty.ts';
import { SpaceMap } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { MapNode } from './space-map/inputs.ts';
import type { Vec3 } from './planner/subject.ts';
import { bustInView, headInView, onScreen, type MoveIn } from './broadcast-moves.ts';
import { Lens, ZOOM } from './broadcast-sequences.ts';
import { INTERIOR } from './interior.ts';

/** The page's stage, in a test. */
const page = () => {
  const g = globalThis as unknown as Record<string, unknown>;
  g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} };
  g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
  g.window ??= globalThis;
  return import('./broadcast-page.ts');
};
const FPS = 60, Q = 2 ** 30, node = (id: string, kind: string, at: Vec3, extra: Partial<MapNode> = {}): MapNode =>
  ({ id, kind, parent: null, slot: null, pos: [at[0] * 1e6, at[1] * 1e6, at[2] * 1e6], rot: [Q, 0, 0, 0], ...extra });
/** Degrees between two looks from `eye`. */
const angle = (eye: Vec3, a: Vec3, b: Vec3) => { const u = a.map((x, k) => x - eye[k]), v = b.map((x, k) => x - eye[k]); return (Math.acos(Math.min(1, u.reduce((n, x, k) => n + x * v[k], 0) / (Math.hypot(...u) * Math.hypot(...v)))) * 180) / Math.PI; };
/** Fails when a lens changed faster than a zoom may with no cut. */
const steady = (what: string) => { let last: number | null = null; return (t: number, fov: number, cut: boolean) => {
  if (last !== null && !cut) assert.ok(Math.abs(fov - last) * FPS <= ZOOM.soft + 1e-6, `${what}, ${t.toFixed(2)} s: the lens goes from ${last.toFixed(2)} to ${fov.toFixed(2)} degrees with no cut`);
  last = fov;
}; };

test('no picture changes the lens faster than a slow zoom without a cut, whatever is asked, whoever moves, in a room and out', () => {
  let s = 7; const any = () => (s = (s * 16807) % 2147483647) / 2147483647, of = <T>(l: readonly T[]) => l[Math.floor(any() * l.length)];
  for (let run = 0; run < 60; run++) {
    const lens = new Lens(), see = steady(`run ${run}`); let shown = 45 + any() * 10; see(0, shown, false);
    let eye: Vec3 = [6, 1.6, 0], last: Vec3 | null = null, v = [0, 0], fov = 45, most: number | undefined, beat = {}, ask: MoveIn['ask'], souls: Vec3[] = [[0, 0, 0]], walk = [0, 0];
    for (let i = 0; i < 1200; i++) {
      const t = i / FPS, cut = i > 0 && any() < 0.004;
      if (cut) { const a = any() * 6.3, d = 1.5 + any() * 14; eye = [Math.cos(a) * d, 1 + any() * 3, Math.sin(a) * d]; fov = of([45, 45, 58, 70]); }
      if (i === 0 || any() < 0.01) { beat = {}; ask = { scale: of(['W', 'M', 'C'] as const), move: of(['still', 'pan', 'push-in', 'pull-out'] as const) }; }
      if (any() < 0.01) v = [(any() - 0.5) * 8, (any() - 0.5) * 8];
      if (any() < 0.01) walk = [(any() - 0.5) * 4, (any() - 0.5) * 4];
      if (any() < 0.005) souls = [souls[0], ...(any() < 0.5 ? [[any() * 6 - 3, 0, any() * 6 - 3] as Vec3] : [])];
      if (any() < 0.005) most = most ? undefined : INTERIOR.direct.fov;
      if (any() < 0.002) { lens.reset(); last = null; }
      eye = [eye[0] + v[0] / FPS, eye[1], eye[2] + v[1] / FPS]; souls = souls.map((p) => [p[0] + walk[0] / FPS, 0, p[2] + walk[1] / FPS]);
      const out = lens.apply({ t, pose: { eye, look: [souls[0][0], 1, souls[0][2]], fov: fov + (cut ? 0 : Math.sin(t) * 5), cut }, aspect: 16 / 9, beat, kind: souls.length > 1 ? 'scene' : 'soul', wide: false, souls, cue: false, ask, shown, ...(most ? { most, tall: 0.4 } : {}) });
      // (a turn to another Soul within one picture is marked as a cut, and nothing less is)
      const turn: number = last ? angle(eye, last, out.look) : 0;
      if (!cut) assert.ok(out.cut ? turn > 5 : turn <= 20.01, `run ${run}, ${t.toFixed(2)} s: turned by ${turn.toFixed(1)} degrees, ${out.cut ? 'a' : 'no'} cut`);
      see(t, out.fov, cut || !!out.cut); shown = out.fov; last = out.look;
    }
  }
});

test('the whole stage: a Soul walks round a point by a wall, acts, goes into a room and is left for a moment: no lens change without a cut but a slow zoom', async () => {
  const { BroadcastStage, sequences } = await page(), map = new SpaceMap();
  map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', [0, 0, 0]), node('w', 'eden:wall', [0, 0, -5], { solids: [[0, 0, 8000, 150, 0, 0, 3000, 1, 0]] }),
    node('r', 'eden:room', [10, 0, 0], { outline: [[0, 0], [8000, 0], [8000, 6000], [0, 6000]], fields: { 9: 2600 } })], removed: [] } })!);
  for (let seed = 1; seed <= 6; seed++) {
    const stage = new BroadcastStage(seed, await sequences(seed)), see = steady(`seed ${seed}`), r = 1.5 + (seed % 3) / 2;
    stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
    let eye: Vec3 = [4, 2, 4], look: Vec3 = [0, 1, -2], shown = 45, cutAt = -Infinity, filmed = 0;
    for (let i = 0; i < 40 * FPS; i++) {
      const t = i / FPS, at = (u: number): Vec3 => u < 25 ? [Math.cos(u * 0.7) * r, 0, Math.sin(u * 0.7) * r - 2.2] : [Math.min(14, at0[0] + (u - 25) * 1.4), 0, Math.min(3, at0[2] + (u - 25) * 0.6)], at0: Vec3 = [Math.cos(17.5) * r, 0, Math.sin(17.5) * r - 2.2];
      const p = at(t), q = at(t + 0.1);
      if (i % 700 === 699) stage.leave(); // (another picture is chosen, and at once this Soul again)
      const out = stage.shot({ key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities: { a: { p, yaw: Math.atan2(q[0] - p[0], q[2] - p[2]), activity: t > 12 && t < 16 ? 'wave' : 'walk' } }, chunks: [], tick: i / 3, dt: 1 / FPS, step: 1 / FPS, fov: 45, shown, aspect: 16 / 9, roots: [] }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) continue;
      see(t, out.pose.fov, !!out.pose.cut); filmed++;
      if (out.pose.cut) cutAt = t;
      eye = out.pose.eye; look = out.pose.look; shown = out.pose.fov;
    }
    assert.ok(filmed > 30 * FPS, `filmed for ${filmed / FPS} s`);
  }
});

test('the lens stands while the camera comes nearer and the Soul walks off, and the camera turns to keep its head', () => {
  const lens = new Lens(), beat = {}, near = (t: number, cut: boolean) => lens.apply({ t, pose: { eye: [0, 1.5, 6 - Math.min(4.5, t * 1.5)], look: [0, 1, 0], fov: 45, cut }, aspect: 16 / 9, beat, kind: 'soul', wide: false, souls: [[Math.max(0, t - 3), 0, 0]], cue: false, ask: { scale: 'M', move: 'still' } });
  const first = near(0, true).fov;
  for (let i = 1; i < 300; i++) {
    const out = near(i / FPS, false); assert.equal(out.fov, first);
    assert.ok(headInView(out.eye, out.look, out.fov, 16 / 9, [Math.max(0, i / FPS - 3), 0, 0]), `the head at ${(i / FPS).toFixed(2)} s`);
  }
  // the next cut chooses again
  assert.ok(near(5, true).fov > first + 5);
});

test('two Souls talk, and one walks past another: the camera itself never leaves the distance its lens was chosen for nor swings round them, and a picture gone bad is cut away from', async () => {
  const { BroadcastStage, sequences } = await page(), map = new SpaceMap(), fps = 30;
  map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', [0, 0, 0]), node('r', 'eden:room', [80, 0, 80], { outline: [[0, 0], [4000, 0], [4000, 4000], [0, 4000]], fields: { 9: 2600 } })], removed: [] } })!);
  for (const [what, aspect] of [['talk', 16 / 9], ['talk', 0.46], ['walk', 16 / 9]] as const) for (let seed = 1; seed <= 6; seed++) {
    const stage = new BroadcastStage(seed, await sequences(seed)), where = `${what}, ${aspect.toFixed(2)}, seed ${seed}`;
    stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
    let eye: Vec3 = [16, 2, 4], look: Vec3 = [0, 1, 0], shown = 45, cutAt = -Infinity, wrong = 0, fast = 0, held = 0, off = 0, last: { bearing: number; eye: Vec3 } | null = null, gaps = 0, filmed = 0;
    for (let i = 0; i < 180 * fps; i++) {
      const t = i / fps, a: Vec3 = what === 'talk' ? [-0.8, 0, 0] : [Math.sin(t / 9) * 12, 0, Math.cos(t / 14) * 5], b: Vec3 = [0.8, 0, 0], u = [Math.cos(t / 9), -Math.sin(t / 14)], turn = what === 'talk' ? Math.PI / 2 : Math.atan2(u[0] * 12 / 9, u[1] * 5 / 14);
      const talk = what === 'talk', out = stage.shot(talk ? { key: 'scene:a,b', focus: 'a', members: ['a', 'b'] } : { key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities: { a: { p: a, yaw: turn, activity: talk ? 'talk' : 'walk' }, ...(talk ? { b: { p: b, yaw: -turn, activity: 'talk' } } : {}) }, chunks: [], tick: t * 20, dt: 1 / fps, step: 1 / fps, fov: 45, shown, aspect, roots: [] }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) continue;
      const p = out.pose, to = p.look.map((x, k) => x - p.eye[k]), n = Math.hypot(...to), deep = Math.max(0.3, [a[0], 0.875, a[2]].reduce((v, x, k) => v + (x - p.eye[k]) * to[k] / n, 0));
      const d = Math.hypot(p.eye[0] - a[0], p.eye[2] - a[2]), bearing = Math.atan2(p.eye[2] - a[2], p.eye[0] - a[0]), share = 1.75 / (2 * deep * Math.tan((p.fov * Math.PI) / 360));
      filmed++;
      if (p.cut || !held) { if (p.cut && t - cutAt < 5.9) gaps++; if (p.cut) cutAt = t; held = d; wrong = fast = off = 0; last = null; }
      // the picture: a Soul may walk off, or up, while it still fills a fair share; a bad size is put up with for a second,
      // and the cut away from it waits until six seconds after the last
      wrong = share > 1.3 || share < 0.11 ? wrong + 1 / fps : 0;
      assert.ok(wrong < 2.5 || t - cutAt < 7.5, `${where}, ${t.toFixed(1)} s: for ${wrong.toFixed(1)} s the Soul fills ${(100 * share).toFixed(0)} % of the height, from ${d.toFixed(1)} m; the lens was chosen at ${held.toFixed(1)} m`);
      // the camera's own way: outwards beyond the distance of the cut, inwards under it, or round the Soul
      const radial = last ? ((p.eye[0] - last.eye[0]) * Math.cos(bearing) + (p.eye[2] - last.eye[2]) * Math.sin(bearing)) * fps : 0, moves = last ? Math.hypot(p.eye[0] - last.eye[0], p.eye[2] - last.eye[2]) * fps > 0.3 : false;
      off = (d > 1.7 * held + 0.1 && radial > 0.5) || (d < 0.6 * held - 0.1 && radial < -0.5) ? off + 1 / fps : 0;
      assert.ok(off < 0.5, `${where}, ${t.toFixed(1)} s: the camera goes to ${d.toFixed(1)} m; the lens was chosen at ${held.toFixed(1)} m`);
      const round = last && moves ? Math.abs(Math.atan2(Math.sin(bearing - last.bearing), Math.cos(bearing - last.bearing))) * fps : 0; last = { bearing, eye: [p.eye[0], p.eye[1], p.eye[2]] };
      fast = round > Math.PI / 3 ? fast + 1 / fps : 0;
      assert.ok(fast < 0.5, `${where}, ${t.toFixed(1)} s: the camera swings round the Soul at ${(round * 180 / Math.PI).toFixed(0)} degrees a second`);
      eye = p.eye; look = p.look; shown = p.fov;
    }
    assert.ok(filmed > 150 * fps, `${where}: filmed for ${(filmed / fps).toFixed(0)} s`); assert.ok(gaps <= 1, `${where}: ${gaps} cuts under six seconds after another`);
  }
});

test('a scene that goes on from a close without a cut, another Soul of it out of the picture, is cut to after six seconds; not again where a cut has no room for them either', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const room of [true, false]) {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, cuts: number[] = []; let view = { eye: [6, 1.6, 3] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, held = false;
    for (let i = 0; i < 40 * 30; i++) {
      const t = i * dt, scene = t >= 10, members = (scene ? ['a', 'b'] : ['a']).map((id, k) => ({ id, p: [k * 1.6, 0, 0] as Vec3, future: [], facing: 0 }));
      // (the page's part: whether the picture as drawn has them all; the first cut of the scene does, or does not)
      const out = scene && !(room && held);
      const pose = planner.update(t, dt, { kind: scene ? 'group' : 'soul', members, direct: true, same: true, lens: 45, first: { p: [0, 0, 0], share: 0.42, ...(out ? { out } : {}) } }, view);
      if (pose.cut && t > 10) { cuts.push(t); held = true; }
      view = { ...view, eye: pose.eye, look: pose.look };
    }
    assert.ok(cuts[0] > 15.9 && cuts[0] < 16.5, `${room}: cuts at ${cuts.map((c) => c.toFixed(1))}`);
    assert.equal(cuts.filter((c) => c < cuts[0] + 14).length, 1, `${room}: cuts at ${cuts.map((c) => c.toFixed(1))}`);
  }
});

test('a cut made on another path (a town view gone, a move round a story) counts as the last cut: a bad picture waits its six seconds from there', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, cuts: number[] = []; let view = { eye: [6, 1.6, 3] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
  for (let i = 0; i < 40 * 30; i++) {
    const t = i * dt;
    if (i === 20 * 30) planner.noteCut(t);
    // (from there the Soul stands much too large in the picture)
    const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p: [0, 0, 0], future: [], facing: 0 }], direct: true, same: true, lens: t >= 20 && !cuts.length ? 12 : 45, first: { p: [0, 0, 0], share: 0.42 } }, view);
    if (pose.cut && t > 1) cuts.push(t);
    view = { ...view, eye: pose.eye, look: pose.look };
  }
  assert.ok(cuts[0] > 25.9 && cuts[0] < 27.5, `cuts at ${cuts.map((c) => c.toFixed(1))}`);
});

test('a picture wider than a close without the feet of one who dances is a bad one; of one who stands and talks it is not', async () => {
  const { BroadcastStage, sequences } = await page(), seen: Record<string, number> = {};
  for (const act of ['dance', 'yoga', 'talk', 'idle']) for (let seed = 1; seed <= 3; seed++) {
    const stage = new BroadcastStage(seed, await sequences(seed)), planner = stage.follow.planner, update = planner.update.bind(planner); let eye: Vec3 = [5, 1.6, 2], look: Vec3 = [0, 1.3, 0], shown = 20, bad = 0, asked: string | undefined;
    planner.update = (t, dt, input, view) => { if (input.first?.out) bad++; return update(t, dt, input, view); };
    for (let i = 0; i < 40 * 30; i++) {
      // (the page's own picture of the frame before: the chest up, from five metres)
      (stage as unknown as { moved: unknown }).moved = { eye: [5, 1.6, 2], look: [0, 1.5, 0], fov: 12 };
      const o = stage.shot({ key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities: { a: { p: [0, 0, 0], yaw: 0, activity: act } }, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, shown, aspect: 16 / 9, roots: [] }, eye, look, i / 30, -Infinity, () => true);
      if (!o || o === 'reject' || 'round' in o) continue;
      asked = o.scale; if (asked === 'C') { bad = 0; continue; }
      eye = o.pose.eye; look = o.pose.look; shown = o.pose.fov;
    }
    seen[act] = (seen[act] ?? 0) + bad;
  }
  assert.ok(seen.dance > 100 && seen.yoga > 100, JSON.stringify(seen)); assert.equal(seen.talk + seen.idle, 0, JSON.stringify(seen));
});

test('a beat that goes on to another Soul from the same place is a cut where the picture turns to it at once: marked, with its own lens; a small turn is none', () => {
  for (const [x, cut] of [[4, true], [1, false]] as const) {
    const lens = new Lens(), first = {}, then = {}, a: Vec3 = [0, 0, 0], b: Vec3 = [x, 0, 3], film = (t: number, beat: object, p: Vec3) => lens.apply({ t, pose: { eye: [0, 1.5, 6], look: [1, 1, 1], fov: 45, cut: t === 0 }, aspect: 16 / 9, beat, kind: 'member', wide: false, souls: [p], cue: false, ask: { scale: 'M', move: 'still' } });
    const was = film(0, first, a); for (let i = 1; i < 60; i++) film(i / FPS, first, a);
    const now = film(1, then, b), after = film(1 + 1 / FPS, then, b);
    assert.equal(!!now.cut, cut); assert.equal(now.fov > was.fov + 5, cut); assert.equal(after.fov, now.fov); assert.equal(!!after.cut, false);
  }
});

test('the stage lets go for a frame and begins again on another Soul from the same place: a small turn is gentle, a big one a marked cut', () => {
  for (const [b, cut] of [[[9, 0, 6], true], [[1.2, 0, 1], false]] as [Vec3, boolean][]) {
    const lens = new Lens(), eye: Vec3 = [0, 1.5, 6], first = {}, then = {}; let on: Vec3 = [0, 1, 0], shown = 45, most = 0, cuts = 0, all = 0;
    for (let i = 0; i < 4 * FPS; i++) {
      const p: Vec3 = i < 90 ? [0, 0, 0] : b; if (i === 90) lens.reset();
      const out = lens.apply({ t: i / FPS, pose: { eye, look: [p[0], 1, p[2]], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat: i < 90 ? first : then, kind: 'member', wide: false, souls: [p], cue: false, ...(i ? { shown, on } : {}), ask: { scale: 'M', move: 'still' } });
      if (i >= 90) { const a = angle(eye, on, out.look); if (out.cut) cuts++; else most = Math.max(most, a); all += a; }
      on = out.look; shown = out.fov;
    }
    assert.equal(cuts, cut ? 1 : 0); assert.ok(all > 5 && most < 0.6, `turned by ${all.toFixed(1)}, at most ${most.toFixed(1)} degrees in one picture`);
  }
});

test('in a room a beat that goes on to another Soul from the same place: up to 45 degrees the picture turns gently, further it is a marked cut', () => {
  for (const [off, cut] of [[130, true], [60, true], [35, false]] as const) {
    const lens = new Lens(), eye: Vec3 = [0, 1.7, 0], a = (off * Math.PI) / 180, first = {}, then = {}; let on: Vec3 = [0, 1, 0], shown = 45, most = 0, cuts = 0, all = 0;
    for (let i = 0; i < 5 * FPS; i++) {
      const p: Vec3 = i < 60 ? [3, 0, 0] : [4 * Math.cos(a), 0, 4 * Math.sin(a)];
      const out = lens.apply({ t: i / FPS, pose: { eye, look: [p[0], 1, p[2]], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat: i < 60 ? first : then, kind: 'member', wide: false, souls: [p], cue: false, most: 58, ...(i ? { shown, on } : {}), ask: { scale: 'M', move: 'still' } });
      if (i >= 60) { const d = angle(eye, on, out.look); if (out.cut) cuts++; else most = Math.max(most, d); all += d; }
      on = out.look; shown = out.fov;
    }
    assert.equal(cuts, cut ? 1 : 0, `${off}`); assert.ok(all > off - 8 && most < 2.5, `${off}: turned by ${all.toFixed(1)}, at most ${most.toFixed(1)} degrees in one picture`);
  }
});

test('a wide turn that comes while the picture still turns from the one before: a marked cut, never a jump that is not marked', () => {
  let marked = 0;
  for (const most of [58, 0]) for (const gap of [2, 3, 5, 8, 12]) for (const more of [10, 14, 18]) {
    const lens = new Lens(), eye: Vec3 = [0, 1.7, 0], beats = [{}, {}, {}], turn = most ? 43 : 18; let on: Vec3 = [0, 1, 0], shown = 45;
    for (let i = 0; i < 4 * FPS; i++) {
      const n = i < 60 ? 0 : i < 60 + gap ? 1 : 2, a = ([0, turn, turn + more][n] * Math.PI) / 180, p: Vec3 = [4 * Math.cos(a), 0, 4 * Math.sin(a)];
      const out = lens.apply({ t: i / FPS, pose: { eye, look: [p[0], 1, p[2]], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat: beats[n], kind: 'member', wide: false, souls: [p], cue: false, ...(most ? { most } : {}), ...(i ? { shown, on } : {}), ask: { scale: 'M', move: 'still' } });
      if (i) { const d = angle(eye, on, out.look); if (out.cut) marked++; else assert.ok(d < 4, `${most ? 'indoors' : 'outdoors'}, ${gap} pictures later, ${more} degrees further: ${d.toFixed(1)} degrees in one picture, not marked`); }
      on = out.look; shown = out.fov;
    }
  }
  assert.ok(marked > 15, `${marked} cuts`);
});

test('outdoors a Soul that passes close to the camera, with no new beat: no cut comes of it', () => {
  for (const [fps, speed] of [[60, 1.4], [60, 4], [30, 1.4], [30, 4], [10, 1.4]]) for (const near of [.8, 1.5]) {
    const lens = new Lens(), eye: Vec3 = [0, 1.7, 0], beat = {}; let on: Vec3 = [0, 1, 0], shown = 45, cuts = 0;
    for (let i = 0; i < 8 * fps; i++) {
      const p: Vec3 = [-6 + Math.max(0, i / fps - 2) * speed, 0, near], out = lens.apply({ t: i / fps, pose: { eye, look: [p[0], 1, p[2]], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat, kind: 'member', wide: false, souls: [p], cue: false, ...(i ? { shown, on } : {}), ask: { scale: 'M', move: 'still' } });
      if (i && out.cut) cuts++; on = out.look; shown = out.fov;
    }
    assert.equal(cuts, 0, `${fps} pictures a second, ${near} m off, ${speed} m/s`);
  }
});

test('a new beat on the same Soul, begun just as it passes close to the camera: no cut to it from the same place', () => {
  // (one who runs by at ten pictures a second is a cut whatever the beat does)
  for (const most of [0, 58]) for (const fps of [60, 30, 10]) for (const speed of [1.4, 4]) for (const near of [.8, 1.5]) if (fps > 10 || speed < 4) for (const lag of [-.4, -.1, .1, .2, .4, .8]) {
    const lens = new Lens(), eye: Vec3 = [0, 1.7, 0], first = {}, then = {}, pass = 2 + 6 / speed; let on: Vec3 = [0, 1, 0], shown = 45, cuts = 0;
    for (let i = 0; i < (pass + 3) * fps; i++) {
      const p: Vec3 = [-6 + Math.max(0, i / fps - 2) * speed, 0, near], out = lens.apply({ t: i / fps, pose: { eye, look: [p[0], 1, p[2]], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat: i / fps < pass + lag ? first : then, kind: 'member', wide: false, souls: [p], cue: false, ...(most ? { most } : {}), ...(i ? { shown, on } : {}), ask: { scale: 'M', move: 'still' } });
      if (i && out.cut) cuts++; on = out.look; shown = out.fov;
    }
    assert.equal(cuts, 0, `${most ? 'indoors' : 'outdoors'}, ${fps} pictures a second, ${speed} m/s, ${near} m off, ${lag} s after`);
  }
});

test('in a room a Soul that runs past close to the camera, with no new beat: the picture does not swing after it', () => {
  const lens = new Lens(), eye: Vec3 = [0, 1.7, 0], beat = {}; let on: Vec3 = [0.9, 1, -2.4], shown = 45, most = 0, wish = 0, was: Vec3 | null = null;
  // (it stands for three seconds, and runs; once it is past, the picture turns to it gently)
  for (let i = 0; i < 6 * FPS; i++) {
    const p: Vec3 = [0.9, 0, -2.4 + (4 * Math.max(0, i - 3 * FPS)) / FPS], look: Vec3 = [p[0], 1, p[2]]; if (p[2] > 1.2) break;
    const out = lens.apply({ t: i / FPS, pose: { eye, look, fov: 45, cut: i === 0 }, aspect: 16 / 9, beat, kind: 'member', wide: false, souls: [p], cue: false, most: 58, ...(i ? { shown, on } : {}), ask: { scale: 'M', move: 'still' } });
    if (i) { most = Math.max(most, angle(eye, on, out.look)); wish += angle(eye, was!, look); }
    was = look; on = out.look; shown = out.fov;
  }
  assert.ok(wish > 90, `it ran through ${wish.toFixed(0)} degrees`); assert.ok(most < 2.5, `at most ${most.toFixed(1)} degrees in one picture`);
});

test('a scene cut to from the same place, another Soul of it out of the picture, is cut to from a real place eight seconds later; not again where that has no room either', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const room of [true, false]) {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, cuts: number[] = []; let view = { eye: [6, 1.6, 3] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    for (let i = 0; i < 45 * 30; i++) {
      const t = i * dt, scene = t >= 20, members = (scene ? ['a', 'b'] : ['a']).map((id, k) => ({ id, p: [k * 1.6, 0, 0] as Vec3, future: [], facing: 0 })), out = scene && !(room && cuts.length);
      if (i === 20 * 30 + 1) planner.noteCut(t - dt); // (the picture turned to the scene at once: the stage marked it)
      const pose = planner.update(t, dt, { kind: scene ? 'group' : 'soul', members, direct: true, same: true, lens: 45, first: { p: [0, 0, 0], share: 0.42, ...(out ? { out } : {}) } }, view);
      if (pose.cut && t > 1) cuts.push(t);
      view = { ...view, eye: pose.eye, look: pose.look };
    }
    assert.ok(cuts[0] > 27.9 && cuts[0] < 28.6 && cuts.filter((c) => c < cuts[0] + 14).length === 1, `${room}: cuts at ${cuts.map((c) => c.toFixed(1))}`);
  }
});

test('a beat that goes on to another Soul near the first with no cut: the picture turns to it gently, and all the way', () => {
  for (const scale of ['M', 'C', 'W'] as const) {
    const lens = new Lens(), first = {}, then = {}, eye: Vec3 = [0, 1.5, 6], b: Vec3 = [1.2, 0, 1], film = (t: number, beat: object, p: Vec3) => lens.apply({ t, pose: { eye, look: [beat === first ? 0 : 1, 1, 1], fov: 45, cut: t === 0 }, aspect: 16 / 9, beat, kind: 'member', wide: false, souls: [p], cue: false, ask: { scale, move: 'still' } });
    let last = film(0, first, [0, 0, 0]).look, most = 0, all = 0;
    for (let i = 1; i < 4 * FPS; i++) {
      const out = film(i / FPS, i < FPS ? first : then, i < FPS ? [0, 0, 0] : b); assert.ok(!out.cut);
      const a = angle(eye, last, out.look); most = Math.max(most, a); all += a; last = out.look;
    }
    assert.ok(all > 5, `${scale}: turned by ${all.toFixed(1)} degrees`); assert.ok(most < 0.6, `${scale}: ${most.toFixed(1)} degrees in one picture`);
    assert.ok(headInView(eye, last, 45, 16 / 9, b));
  }
});

test('somebody joins or leaves a scene in the middle of a beat, or the new first Soul has its head out: the picture turns there, it does not hop', () => {
  const a: Vec3 = [0, 0, 0], b: Vec3 = [1, 0, 0], c: Vec3 = [2.2, 0, 0.6], far: Vec3 = [1.5, 0, 4];
  for (const [was, now, anew] of [[[a, b], [a, b, c], false], [[a, b, c], [a, b], false], [[a], [far], true]] as const) {
    const lens = new Lens(), beats = [{}, {}], eye: Vec3 = [0, 1.5, 9]; let last: Vec3 | null = null, most = 0, all = 0;
    for (let i = 0; i < 4 * FPS; i++) {
      const later = i >= FPS, souls = [...(later ? now : was)] as Vec3[];
      const out = lens.apply({ t: i / FPS, pose: { eye, look: [0, 1, 0], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat: beats[+(later && anew)], kind: souls.length > 1 ? 'scene' : 'member', wide: false, souls, cue: false, ask: { scale: anew ? 'C' : 'M', move: 'still' } });
      if (last && !out.cut) { const turn = angle(eye, last, out.look); most = Math.max(most, turn); all += turn; }
      last = out.look;
    }
    assert.ok(all > 1.5 && most < 0.5, `${was.length} to ${now.length}: ${most.toFixed(1)} of ${all.toFixed(1)} degrees in one picture`);
  }
});

test('a beat that asks another size of the same Soul with no cut, on a phone: the picture stays with it while it walks across', () => {
  const lens = new Lens(), beats = [{}, {}], eye: Vec3 = [0, 1.5, 5], D = Math.PI / 180; let most = 0;
  for (let i = 0; i <= 90; i++) {
    const t = i / 30, x = 1.4 * t, second = t >= 1;
    const out = lens.apply({ t, pose: { eye: [eye[0] + x, eye[1], eye[2]], look: [x, 1, 0], fov: 45, cut: i === 0 }, aspect: 0.46, beat: beats[+second], kind: 'soul', wide: false, souls: [[x, 0, 0]], cue: false, ask: { scale: second ? 'M' : 'C', move: 'still' } });
    const a = Math.atan2(out.look[0] - out.eye[0], out.eye[2] - out.look[2]) - Math.atan2(x - out.eye[0], out.eye[2]);
    if (second) most = Math.max(most, Math.abs(Math.tan(a)) / (Math.tan((out.fov * D) / 2) * 0.46));
  }
  assert.ok(most < 0.2, `${most.toFixed(2)} of half the picture off its middle`);
});

test('round a Soul that stands the camera stands, beat after beat, while the picture is good; from behind him it goes round once and slowly, or cuts', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const [facing, from] of [[0, 'before'], [Math.PI, 'behind']] as const) {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30; let view = { eye: [4.6, 1.6, 2] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, last: Vec3 | null = null, way = 0, most = 0, cuts = 0;
    for (let i = 0; i < 50 * 30; i++) {
      // (he turns his back after 5 s, or does not; a beat every 4 s, that asks another shot)
      const t = i * dt, pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p: [0, 0, 0], future: [], facing: t < 5 ? 0 : facing }], direct: true, same: true, ...(i % 120 === 0 ? { fresh: true } : {}), lens: 45, first: { p: [0, 0, 0], share: 0.42 } }, view);
      const v = last && !pose.cut ? Math.hypot(...pose.eye.map((x, k) => x - last![k])) : 0; if (t > 1) { way += v; most = Math.max(most, v / dt); if (pose.cut) cuts++; }
      last = [...pose.eye]; view = { ...view, eye: pose.eye, look: pose.look };
    }
    if (from === 'before') assert.ok(way < 1, `the camera went ${way.toFixed(1)} m round a Soul in a good picture`);
    else assert.ok(cuts + way > 1, 'nothing shows his face');
    assert.ok(most < 0.6, `${from}: at ${most.toFixed(2)} m/s`);
  }
});

test('an arc asked with the cut that opens a beat is made round a Soul that stands, one way and slowly, though the stage no longer asks', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const asks of [true, false]) {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30; let view = { eye: [4.6, 1.6, 2] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, last: number | null = null, round = 0, back = 0, most = 0, at: Vec3 = view.eye;
    for (let i = 0; i < 28 * 30; i++) {
      // (after eight seconds another Soul, far off: a cut, and the arc is asked on that frame only)
      const t = i * dt, on = i >= 240, c: Vec3 = on ? [60, 0, 0] : [0, 0, 0], pose = planner.update(t, dt, { kind: 'soul', members: [{ id: on ? 'b' : 'a', p: c, future: [], facing: 0 }], direct: true, ...(on && i > 240 ? { same: true } : {}), ...(asks && i === 240 ? { prefer: { move: 'arc' as const } } : {}), lens: 45, first: { p: c, share: 0.42 } }, view), b = Math.atan2(pose.eye[2] - c[2], pose.eye[0] - c[0]);
      if (i === 240) assert.ok(pose.cut);
      if (i > 240) { const d = b - last!; assert.ok(!pose.cut); if (d * round < -1e-9) back += Math.abs(d); round += d; most = Math.max(most, Math.hypot(...pose.eye.map((x, k) => x - at[k])) / dt); }
      last = b; at = [...pose.eye]; view = { ...view, eye: pose.eye, look: pose.look };
    }
    const said = `${((round * 180) / Math.PI).toFixed(0)} degrees round, ${((back * 180) / Math.PI).toFixed(1)} back, at ${most.toFixed(2)} m/s`;
    if (asks) assert.ok(Math.abs(round) > 0.3 && back < 0.02 && most > 0.1 && most <= 0.5, said); else assert.ok(Math.abs(round) < 0.05, said);
  }
});

test('two seconds after a cut a beat goes on to a close shot of a Soul standing further off: the camera waits for its cut or goes there at half a metre a second at most', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const off of [9, 5, 2.5]) {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30; let view = { eye: [4.6, 1.6, 2] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, most = 0, d = 0, cuts = 0;
    for (let i = 0; i < 50 * 30; i++) {
      const t = i * dt, on = t >= 12; if (i === 300) planner.noteCut(t);
      const p: Vec3 = on ? [-off, 0, 0] : [0, 0, 0], pose = planner.update(t, dt, { kind: 'soul', members: [{ id: on ? 'b' : 'a', p, future: [], facing: 0 }], scene: { id: 's', line: null } as never, direct: true, ...(on ? { close: true } : { same: true }), lens: 45, first: { p, share: on ? 0.62 : 0.42 } }, view);
      if (t > 11) { if (pose.cut) cuts++; else most = Math.max(most, Math.hypot(...pose.eye.map((x, k) => x - view.eye[k])) / dt); }
      d = Math.hypot(pose.eye[0] - p[0], pose.eye[2]); view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
    assert.ok(most <= 0.5 && d < 5.5, `${off} m on: ${most.toFixed(2)} m/s, ${cuts} cuts, ends ${d.toFixed(1)} m off`);
  }
});

test('a still scene: twenty seconds after the last cut a beat that asks another shot is cut to, the minute\'s cuts used up or not; ten seconds later where something goes on', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  const first = (busy: boolean) => {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, cuts: number[] = []; let view = { eye: [4.6, 1.6, 2] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    for (let i = 0; i < 80 * 30; i++) {
      const t = i * dt; if (t < 32 && i % 240 === 0) planner.noteCut(t); // (cuts of other paths, every eight seconds)
      const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p: [0, 0, 0], future: [], facing: 0 }], direct: true, same: true, ...(i % 120 === 60 ? { fresh: true } : {}), lens: 45, first: { p: [0, 0, 0], share: 0.42, ...(busy ? { busy: true as const } : {}) } }, view);
      if (pose.cut && t > 1) cuts.push(t); view = { ...view, eye: pose.eye, look: pose.look };
    }
    return cuts;
  };
  const still = first(false), busy = first(true), say = (x: number[]) => x.map((c) => c.toFixed(1)).join(' ');
  assert.ok(still.length >= 2 && still[0] < 24 + 20 + 4.1 && still.every((x, k) => x - (still[k - 1] ?? 24) >= 6), `still: cuts at ${say(still)}`);
  assert.ok(busy.length && busy[0] >= 24 + 30 && busy[0] < 24 + 30 + 4.1, `busy: cuts at ${say(busy)}`);
});

test('a beat that goes on to a Soul right at the camera is cut to from another place; two cuts that leave the camera where it is are a second apart', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, a: Vec3 = [0, 0, 0], b: Vec3 = [3.4, 0, 0.6]; let view = { eye: [3, 1.5, 0] as Vec3, look: [0, 1.3, 0] as Vec3, fov: 45, aspect: 16 / 9 }, near = 0;
  for (let i = 0; i < 20 * 30; i++) {
    const t = i * dt, to = t >= 10, p = to ? b : a;
    if (i === 300) view = { ...view, eye: [3, 1.5, 0], look: [0, 1.3, 0] };
    const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: to ? 'b' : 'a', p, future: [], facing: Math.PI }], scene: { id: 's', line: null } as never, direct: true, ...(i === 300 ? { fresh: true } : {}), lens: 45, first: { p, share: 0.42 } }, view);
    if (to && Math.hypot(pose.eye[0] - b[0], pose.eye[2] - b[2]) < 1.3) near += dt; view = { ...view, eye: pose.eye, look: pose.look };
  }
  assert.ok(near < 0.1, `right at the camera for ${near.toFixed(1)} s`);
  // (and where beats go from one Soul to another within half a second, the picture is cut once and turns the second time)
  const lens = new Lens(), beats = [{}, {}, {}], cuts: number[] = []; let last: Vec3 = [0, 1, 0], most = 0;
  for (let i = 0; i < 120; i++) {
    const t = i / 30, n = t < 2 ? 0 : t < 2.5 ? 1 : 2, eye: Vec3 = [0, 1.5, 6], out = lens.apply({ t, pose: { eye, look: [0, 1, 0], fov: 45, cut: i === 0 }, aspect: 16 / 9, beat: beats[n], kind: 'member', wide: false, souls: [([[0, 0, 0], [4, 0, 1], [-4, 0, 1]] as Vec3[])[n]], cue: false, ask: { scale: 'M', move: 'still' } });
    if (out.cut) cuts.push(t); else if (i) most = Math.max(most, angle(eye, last, out.look)); last = out.look;
  }
  assert.equal(cuts.length, 1, `cuts at ${cuts.map((x) => x.toFixed(2))}`); assert.ok(most < 5, `${most.toFixed(1)} degrees in one picture`);
});

test('a talk that shows two faces stands for forty-five seconds before a beat that asks another shot is cut to; one that shows one, for thirty', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const [two, from] of [[true, 45], [false, 30]] as const) {
    // (three in a circle; or two of them with their backs to wherever the camera is)
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, cuts: number[] = []; let view = { eye: [4.6, 1.6, 2] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    const p: Vec3 = [0, 0, 0], q: Vec3 = [-0.4, 0, 1.4];
    for (let i = 0; i < 90 * 30; i++) {
      const t = i * dt, to = (x: Vec3) => Math.atan2(view.eye[2] - x[2], view.eye[0] - x[0]); if (t < 32 && i % 240 === 0) planner.noteCut(t);
      const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p, future: [], facing: to(p) }], scene: { id: 's', line: null, at: [0, 0], faces: [p[0], p[2], to(p), 1, q[0], q[2], to(q) + (two ? 0 : Math.PI), 1] }, direct: true, same: true, ...(i % 120 === 60 ? { fresh: true as const } : {}), lens: 45, first: { p, share: 0.42, busy: true } }, view);
      if (pose.cut && t > 1) cuts.push(t); view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
    assert.ok(cuts.length && cuts[0] >= 24 + from && cuts[0] < 24 + from + 4.1, `${two}: cuts at ${cuts.map((c) => c.toFixed(1))}`);
  }
});

test('one Soul of a talk of three, close or not: nobody stands in front of it and its face is seen; if somebody steps in between, the camera cuts to another place', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts'), bad: string[] = [];
  const at = [0, 120, 240].map((d) => { const a = (d * Math.PI) / 180; return [Math.cos(a) * 0.7, Math.sin(a) * 0.7, a + Math.PI]; });
  /** Whether one of `others` is nearer to the camera and within 0.35 m of the line from it to `p`. */
  const between = (e: Vec3, p: number[], others: number[][]) => others.some((o) => { const dx = p[0] - e[0], dz = p[1] - e[2], l = Math.hypot(dx, dz), z = ((o[0] - e[0]) * dx + (o[1] - e[2]) * dz) / l; return z > 0 && z < l - 0.2 && Math.abs((o[0] - e[0]) * dz - (o[1] - e[2]) * dx) / l < 0.35; });
  for (const close of [true, false]) for (let k = 0; k < 24; k++) {
    const a = (k * 15 * Math.PI) / 180, planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, share = close ? 0.8 : 0.42; let view = { eye: [Math.cos(a) * 6, 1.6, Math.sin(a) * 6] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, hid = 0, back = 0; const souls = at.map((q) => [...q]);
    for (let i = 0; i < 45 * 30; i++) {
      const on = i >= 20 * 30 ? 1 : 0;
      // (after 32 s the third steps between the camera and the one the shot is about)
      if (i === 32 * 30) { const p = souls[on], l = Math.hypot(view.eye[0] - p[0], view.eye[2] - p[1]); souls[2] = [p[0] + ((view.eye[0] - p[0]) / l) * 0.9, p[1] + ((view.eye[2] - p[1]) / l) * 0.9, souls[2][2]]; }
      const p: Vec3 = [souls[on][0], 0, souls[on][1]], order = [on, ...[0, 1, 2].filter((n) => n !== on)];
      const pose = planner.update(i * dt, dt, { kind: 'soul', members: [{ id: `s${on}`, p, future: [], facing: souls[on][2] }], scene: { id: 's', line: null, at: [0, 0], faces: order.flatMap((n) => [...souls[n], 1]) }, direct: true, same: true, ...(close ? { close: true } : {}), ...(i === 20 * 30 ? { fresh: true as const } : {}), lens: 45, first: { p, share } }, view);
      if (between(pose.eye, souls[on], souls.filter((_, n) => n !== on))) hid += dt; if (!facesTo(pose.eye, [souls[on]])) back += dt;
      view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
    if (hid > 8 || back > 8) bad.push(`${close ? 'close' : 'medium'} from ${k * 15}: ${hid.toFixed(1)} s behind another, ${back.toFixed(1)} s with no face`);
  }
  assert.deepEqual(bad, []);
});

test('two who talk: a beat that goes on from one to the other is not cut to from across the line between them', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts'), bad: string[] = []; let cuts = 0;
  const souls = [[-0.7, 0, 0], [0.7, 0, Math.PI]];
  for (const close of [true, false]) for (const off of [22, 30, 42, 60, 90, 120, 138, 150, 158]) for (const up of [1, -1]) {
    const a = (off * up * Math.PI) / 180, planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30; let view = { eye: [Math.cos(a) * 5, 1.6, Math.sin(a) * 5] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    for (let i = 0; i < 40 * 30; i++) {
      const on = Math.floor(i / 300) % 2, p: Vec3 = [souls[on][0], 0, souls[on][1]];
      const pose = planner.update(i * dt, dt, { kind: 'soul', members: [{ id: `s${on}`, p, future: [], facing: souls[on][2] }], scene: { id: 's', line: null, at: [0, 0], faces: [on, 1 - on].flatMap((n) => [...souls[n], 1]) }, direct: true, same: true, ...(close ? { close: true } : {}), ...(i % 300 === 0 && i ? { fresh: true as const } : {}), lens: 45, first: { p, share: close ? 0.8 : 0.42 } }, view);
      const was = Math.atan2(view.eye[2], view.eye[0]), now = Math.atan2(pose.eye[2], pose.eye[0]);
      if (pose.cut && i) { cuts++; if (Math.abs(Math.sin(was)) > 0.2 && Math.sin(was) * Math.sin(now) < 0) bad.push(`${close ? 'close' : 'medium'} from ${off * up}, ${(i * dt).toFixed(1)} s`); }
      view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
  }
  assert.ok(cuts > 20, `only ${cuts} cuts`); assert.deepEqual(bad, []);
});

/** How many of `souls` (`[x, z, facing]`) turn their face to within 75 degrees of `eye`. */
const facesTo = (eye: readonly number[], souls: readonly number[][]) => souls.filter(([x, z, f]) => { const d = Math.atan2(eye[2] - z, eye[0] - x) - f; return Math.abs(Math.atan2(Math.sin(d), Math.cos(d))) <= (75 * Math.PI) / 180; }).length;

test('a talk is cut to from where two faces or more are seen, from whichever side the camera comes', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  // (the first Soul looks one way, the two it talks to stand before it and look at it)
  const at = [[-0.9, 0, 0], [0.9, -0.6, Math.PI - 0.3], [0.9, 0.6, Math.PI + 0.3]], few: string[] = [];
  // (the page puts the group's middle first, which is no Soul, whichever way it faces)
  for (let k = 0; k < 24; k++) for (const middle of [0, Math.PI / 2, Math.PI]) {
    const a = (k * 15 * Math.PI) / 180, planner = new FollowPlanner(new SpaceMap()), p: Vec3 = [at[0][0], 0, at[0][1]], view = { eye: [Math.cos(a) * 30, 1.6, Math.sin(a) * 30] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    const pose = planner.update(0, 1 / 30, { kind: 'group', members: [{ id: 'group:1', p: [0, 0, 0] as Vec3, future: [], facing: middle }, ...at.map(([x, z, f], i) => ({ id: `s${i}`, p: [x, 0, z] as Vec3, future: [], facing: f }))], scene: { id: 's', line: null, at: [0, 0], faces: at.flatMap((q) => [...q, 1]) }, direct: true, lens: 45, first: { p, share: 0.35 } }, view);
    assert.ok(pose.cut); if (facesTo(pose.eye, at) < 2) few.push(`${k * 15}, ${middle.toFixed(1)}: ${facesTo(pose.eye, at)}`);
  }
  assert.deepEqual(few, []);
});

test('a talk is not cut to from the same side again, nearer or further off, for its faces: the lens makes that the same picture', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  const at = [0, 120, 240].map((d) => { const a = (d * Math.PI) / 180; return [Math.cos(a) * 0.9, Math.sin(a) * 0.9, a + Math.PI]; }), same: string[] = []; let cuts = 0;
  for (let k = 0; k < 24; k++) {
    const a = (k * 15 * Math.PI) / 180, planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30; let view = { eye: [Math.cos(a) * 9, 1.6, Math.sin(a) * 9] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    for (let i = 0; i < 60 * 30; i++) {
      const pose = planner.update(i * dt, dt, { kind: 'group', members: [{ id: 'group:1', p: [0, 0, 0] as Vec3, future: [], facing: 0 }, ...at.map(([x, z, f], n) => ({ id: `s${n}`, p: [x, 0, z] as Vec3, future: [], facing: f }))], scene: { id: 's', line: null, at: [0, 0], faces: at.flatMap((q) => [...q, 1]) }, direct: true, same: true, ...(i && i % (25 * 30) === 0 ? { fresh: true as const } : {}), lens: 45, first: { p: [at[0][0], 0, at[0][1]], share: 0.35 } }, view);
      if (i && pose.cut) { cuts++; const turn = angle([0, 0, 0], [view.eye[0], 0, view.eye[2]], [pose.eye[0], 0, pose.eye[2]]); if (turn < 25) same.push(`${k * 15}: ${turn.toFixed(0)} degrees round`); }
      view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
  }
  assert.ok(cuts >= 24, `${cuts}`); assert.deepEqual(same, []);
});

test('a talk with a line: the place with the most faces sets the side of it, and the cuts after it may stand on that side', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  // (the line runs along x; two look across it to the one side, the third, and the group's middle, which is no Soul, to the other)
  const at = [[-0.9, 0, Math.PI / 2], [0.9, 0, Math.PI / 2], [0, 0.7, -Math.PI / 2]], shut: string[] = []; let clear = 0;
  for (let k = 0; k < 24; k++) for (const side of [1, -1]) {
    const a = (k * 15 * Math.PI) / 180, souls = at.map(([x, z, f]) => [x, z * side, f * side]), planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30; let view = { eye: [Math.cos(a) * 9, 1.6, Math.sin(a) * 9] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }; const cuts: number[] = []; // (how far off the line the camera stands, degrees, to the one side or the other)
    for (let i = 0; i < 130 * 30; i++) {
      const pose = planner.update(i * dt, dt, { kind: 'group', members: [{ id: 'group:1', p: [0, 0, 0] as Vec3, future: [], facing: (-side * Math.PI) / 2 }, ...souls.map(([x, z, f], n) => ({ id: `s${n}`, p: [x, 0, z] as Vec3, future: [], facing: f }))], scene: { id: 's', line: 0, at: [0, 0], faces: souls.flatMap((q) => [...q, 1]) }, direct: true, same: true, ...(i && i % (25 * 30) === 0 ? { fresh: true as const } : {}), lens: 45, first: { p: [souls[0][0], 0, souls[0][1]], share: 0.35 } }, view);
      if (pose.cut && (cuts.length || i % (25 * 30) < 60)) cuts.push((Math.asin(pose.eye[2] / Math.hypot(pose.eye[0], pose.eye[2])) * 180) / Math.PI); // (from the first that a beat asks for: that one sets the side)
      view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
    if (Math.abs(cuts[0]) > 40) { clear++; const to = Math.sign(cuts[0]); if (cuts.some((x) => x * to < -25) || !cuts.slice(1).some((x) => x * to > 25)) shut.push(`${k * 15}/${side}: ${cuts.map((x) => x.toFixed(0))}`); }
  }
  assert.ok(clear >= 12, `${clear}`); assert.deepEqual(shut, []);
});

test('a Soul that turns its back to the camera is cut to from where its face is seen, eleven seconds after the last cut at the soonest; one that turns a little is not', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const [turn, cut] of [[Math.PI, true], [Math.PI / 4, false]] as const) {
    const planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, cuts: number[] = []; let view = { eye: [30, 1.6, 0] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, off = 0, front = 0;
    for (let i = 0; i < 34 * 30; i++) {
      const t = i * dt; if (i === 8 * 30) front = Math.atan2(view.eye[2], view.eye[0]) + turn;
      const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p: [0, 0, 0], future: [], facing: front }], direct: true, same: true, lens: 45, first: { p: [0, 0, 0], share: 0.42 } }, view);
      if (pose.cut && t > 1) cuts.push(t); view = { ...view, eye: [...pose.eye], look: [...pose.look] }; off = facesTo(pose.eye, [[0, 0, front]]);
    }
    const say = cuts.map((c) => c.toFixed(1)).join(' '); assert.equal(cuts.length, cut ? 1 : 0, say); assert.equal(off, 1); if (cut) assert.ok(cuts[0] >= 12 && cuts[0] < 16, say);
  }
});

test('a beat that goes on to one Soul of a talk and is cut to: another face is seen too where one can be, and the picture is another one', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  const at = [0, 120, 240].map((d) => { const a = (d * Math.PI) / 180; return [Math.cos(a) * 0.9, Math.sin(a) * 0.9, a + Math.PI]; }); let cuts = 0, both = 0;
  for (let k = 0; k < 24; k++) {
    const a = (k * 15 * Math.PI) / 180, planner = new FollowPlanner(new SpaceMap()), dt = 1 / 30, first = (i: number) => ({ p: [at[i][0], 0, at[i][1]] as Vec3, share: 0.45 }), scene = { id: 's', line: null, at: [0, 0] as [number, number] };
    let view = { eye: [Math.cos(a) * 5, 1.6, Math.sin(a) * 5] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
    for (let i = 0; i < 30 * 30; i++) {
      const on = i >= 25 * 30 ? 1 : 0, one = (n: number) => ({ id: `s${n}`, p: [at[n][0], 0, at[n][1]] as Vec3, future: [], facing: at[n][2] }), was = view.eye;
      const pose = planner.update(i * dt, dt, { kind: 'soul', members: [one(on)], scene: { ...scene, faces: [on, ...[0, 1, 2].filter((n) => n !== on)].flatMap((n) => [at[n][0], at[n][1], at[n][2], 1]) }, direct: true, ...(i === 25 * 30 ? { fresh: true as const } : {}), lens: 45, first: first(on) }, view);
      if (i > 24 * 30 && pose.cut) { cuts++; if (facesTo(pose.eye, at) >= 2 && facesTo(pose.eye, [at[1]]) === 1) both++; assert.ok(angle([at[1][0], 1, at[1][1]], was, pose.eye) >= 15 || Math.abs(Math.hypot(...was) / Math.hypot(...pose.eye) - 1) > 0.2); }
      view = { ...view, eye: [...pose.eye], look: [...pose.look] };
    }
  }
  assert.ok(cuts >= 12 && both === cuts, `${both} of ${cuts} cuts`);
});

test('a shot the drawn scene does not confirm is cut away from six seconds after the last cut, not sooner, while the map has its Soul in sight', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  let shut = false; const planner = new FollowPlanner(new SpaceMap(), () => !shut), dt = 1 / 30, cuts: number[] = []; let view = { eye: [5, 1.6, 3] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 };
  for (let i = 0; i < 30 * 30; i++) {
    const t = i * dt, x = t * 1.2, p: Vec3 = [x, 0, 0]; shut = t >= 12; if (i === 12 * 30) planner.noteCut(t);
    const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p, future: [0.5, x + 0.6, 0, 0, 1, x + 1.2, 0, 0], facing: 0 }], direct: true, same: true, lens: 45, first: { p, share: 0.42 } }, view);
    if (pose.cut && t > 12) cuts.push(t);
    view = { ...view, eye: pose.eye, look: pose.look };
  }
  assert.ok(planner.stats.changes.recover > 0, JSON.stringify(planner.stats.changes)); assert.ok(cuts[0] >= 17.9, `cuts at ${cuts.map((c) => c.toFixed(1))}`);
});

test('a Soul with a shoulder out of the picture is not in it', () => {
  // (the picture ends 1.5 m to the side, from 6 m)
  const fov = (2 * Math.atan(1.5 / 6 / (16 / 9)) * 180) / Math.PI, sees = (x: number) => bustInView([0, 1.4, 6], [0, 1.4, 0], fov, 16 / 9, [x, 0, 0]);
  assert.deepEqual([0, 1.2, 1.4, 1.6, -1.2, -1.4].map(sees), [true, true, false, false, true, false]);
});

test('a picture the drawn scene stands before is cut away from after a second, six seconds after the last cut; where no better place is found, the camera stays', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const other of [true, false]) {
    // (leaves over one half of the ground, in the drawn scene alone; or everywhere)
    let grown = false; const planner = new FollowPlanner(new SpaceMap(), (x, _y, z) => !grown || (other && z < -1)), dt = 1 / 30, cuts: number[] = []; let view = { eye: [4, 1.6, 4] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, eye = view.eye;
    for (let i = 0; i < 24 * 30; i++) {
      const t = i * dt; if (i === 10 * 30) { planner.noteCut(t); eye = view.eye; } grown = t >= 14;
      const bad = grown && view.eye[2] > -1;
      const pose = planner.update(t, dt, { kind: 'soul', members: [{ id: 'a', p: [0, 0, 0], future: [], facing: 0 }], direct: true, same: true, lens: 45, first: { p: [0, 0, 0], share: 0.42, ...(bad ? { bad } : {}) } }, view);
      if (pose.cut && t > 10) cuts.push(t);
      view = { ...view, eye: pose.eye, look: pose.look };
    }
    if (other) assert.ok(cuts[0] >= 15.9 && cuts[0] < 17 && view.eye[2] < -1, `cuts at ${cuts.map((c) => c.toFixed(1))}, at the end ${view.eye.map((x) => x.toFixed(1))}`);
    else assert.deepEqual([view.eye.map((x) => +x.toFixed(1)), cuts], [eye.map((x) => +x.toFixed(1)), []]);
  }
});

test('Broadcast\'s place has nothing drawn close before the lens and shows every Soul filmed, where there is one; Follow asks for the head alone, as ever', async () => {
  const { FollowPlanner, OPEN } = await import('./planner/planner.ts');
  const near = (e: number[], b: number[]) => Math.hypot(b[0] - e[0], b[1] - e[1], b[2] - e[2]) <= OPEN.near + 1e-6;
  for (const direct of [true, false]) {
    let short = 0; const seen = new Set<string>(), planner = new FollowPlanner(new SpaceMap(), (ax, ay, az, bx, by, bz) => { if (near([ax, ay, az], [bx, by, bz])) { short++; return az < 0; } seen.add(bx.toFixed(1)); return true; });
    const pose = planner.update(0, 1 / 30, { kind: 'group', members: [{ id: 'a', p: [-0.8, 0, 0], future: [], facing: 0 }, { id: 'b', p: [0.8, 0, 0], future: [], facing: 0 }], ...(direct ? { direct: true, lens: 45 } : {}) }, { eye: [40, 1.6, 40], look: [0, 1, 0], fov: 45, aspect: 16 / 9 });
    if (direct) { assert.ok(pose.eye[2] < 0, `from ${pose.eye.map((x) => x.toFixed(1))}`); assert.ok(seen.has('-0.8') && seen.has('0.8')); } else assert.equal(short, 0);
  }
});

test('Broadcast\'s choice of a place goes through the drawn scene once, and on a slow device stops asking more than the head after a few milliseconds', async () => {
  const { FollowPlanner, OPEN } = await import('./planner/planner.ts');
  for (const slow of [0, OPEN.ms + 1]) {
    let gone = 0, inside = false, out = 0, short = 0;
    const probe = Object.assign((ax: number, ay: number, az: number, bx: number, by: number, bz: number) => {
      if (!inside) out++;
      if (Math.hypot(bx - ax, by - ay, bz - az) > OPEN.near + 1e-6) return true;
      short++; for (const end = performance.now() + slow; performance.now() < end;); return false;
    }, { together: <T>(run: () => T): T => { gone++; inside = true; try { return run(); } finally { inside = false; } } });
    const pose = new FollowPlanner(new SpaceMap(), probe).update(0, 1 / 30, { kind: 'soul', members: [{ id: 'a', p: [0, 0, 0], future: [], facing: 0 }], direct: true, lens: 45 }, { eye: [40, 1.6, 40], look: [0, 1, 0], fov: 45, aspect: 16 / 9 });
    assert.deepEqual([gone, out], [1, 0], 'one pass, every look in it');
    if (slow) { assert.equal(short, 1, `${short} looks close to the lens`); assert.ok(Math.hypot(pose.eye[0], pose.eye[2]) < 30, `it films from ${pose.eye}`); } else assert.ok(short > 1);
  }
});

/** How near a line passes to the head of a Soul standing at `p` (m). */
const past = (l: readonly number[], p: Vec3): number => { const d = [l[3] - l[0], l[4] - l[1], l[5] - l[2]], q = [p[0] - l[0], p[1] + 1.5 - l[1], p[2] - l[2]], u = Math.max(0, Math.min(1, (d[0] * q[0] + d[1] * q[1] + d[2] * q[2]) / (d[0] ** 2 + d[1] ** 2 + d[2] ** 2 || 1))); return Math.hypot(q[0] - d[0] * u, q[1] - d[1] * u, q[2] - d[2] * u); };

test('a Soul that no place shows is no reason to cut or to set off again; a picture still covered after such a cut asks the next one twenty seconds later', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  for (const hidden of [true, false]) for (const n of [2, 3]) {
    // (`hidden`: the last Soul is seen from nowhere; else each place looks good and none is)
    const souls = ([[-1.2, 0, 0], [1.2, 0, 0], [0, 0, 1.8]] as Vec3[]).slice(0, n), last = souls[n - 1], cuts: number[] = [], dt = 1 / 30; let view = { eye: [4, 1.6, 4] as Vec3, look: [0, 1, 0] as Vec3, fov: 45, aspect: 16 / 9 }, fast = 0;
    const planner = new FollowPlanner(new SpaceMap(), (_ax, _ay, _az, x, y, z) => !hidden || Math.hypot(x - last[0], y - 1.5, z - last[2]) > 0.6);
    for (let i = 0; i < 60 * 30; i++) {
      const t = i * dt, bad = t > 1, pose = planner.update(t, dt, { kind: 'group', members: souls.map((p, k) => ({ id: `${k}`, p, future: [], facing: 0 })), direct: true, same: true, lens: 45, first: { p: souls[0], share: 0.42, ...(bad ? { bad } : {}) } }, view);
      if (pose.cut && i) cuts.push(t); else if (i > 5 * 30 && Math.hypot(pose.eye[0] - view.eye[0], pose.eye[2] - view.eye[2]) > 0.6 * dt) fast += dt;
      view = { ...view, eye: pose.eye, look: pose.look };
    }
    assert.ok(fast < 0.1, `${n} Souls: over 0.6 m/s for ${fast.toFixed(1)} s`);
    if (hidden) assert.deepEqual(cuts, [], `${n} Souls`); else assert.ok(cuts.length > 0 && cuts.every((c, i) => !i || c - cuts[i - 1] >= 20), `${n} Souls: cuts at ${cuts.map((c) => c.toFixed(1))}`);
  }
});

test('a Soul whose head is hidden from everywhere by what is right about it is filmed from where nothing else hides it', async () => {
  const { FollowPlanner } = await import('./planner/planner.ts');
  // (the second Soul's head is in a crown of 0.4 m; from all but one side something farther off hides it, too; six places are looked at, so a side near the camera's)
  for (const side of [0, 1]) {
    const b: Vec3 = [0.8, 0, 0], sees = (...l: number[]) => past(l, b) > 0.4 && (past(l, b) > 0.6 || Math.cos(Math.atan2(l[2] - b[2], l[0] - b[0]) - side * Math.PI / 2) > 0.5);
    const e = new FollowPlanner(new SpaceMap(), sees).update(0, 1 / 30, { kind: 'group', members: [{ id: 'a', p: [-0.8, 0, 0], future: [], facing: 0 }, { id: 'b', p: b, future: [], facing: 0 }], direct: true, lens: 45 }, { eye: [40, 1.6, -40], look: [0, 1, 0], fov: 45, aspect: 16 / 9 }).eye, k = 1 - 0.5 / Math.hypot(b[0] - e[0], 1.5 - e[1], b[2] - e[2]);
    assert.ok(sees(...e, e[0] + (b[0] - e[0]) * k, e[1] + (1.5 - e[1]) * k, e[2] + (b[2] - e[2]) * k), `open side ${side}: from ${e.map((x) => x.toFixed(1))}`);
  }
  const [p] = bodyPoints([0, 0, 0], 1.75, [0, 1.61, 5], 0.5); assert.ok(Math.abs(Math.hypot(p[0], p[1] - 1.61, p[2] - 5) - 4.5) < 0.01, 'half a metre nearer to the lens');
});

test('a wide of something going on shows its first Soul at a quarter of the frame at least, all of them in the picture; a wide of a place keeps its size', async () => {
  const { BroadcastStage, sequences } = await page(), cast: Record<string, Vec3> = { a: [0, 0, 0], b: [1.6, 0, 0.8], c: [0.2, 0, 1.9] };
  const wides = async (seed: number, ids: string[], activity: string, more: object) => {
    const stage = new BroadcastStage(seed, await sequences(seed)), out: { why: string; share: number; whole: boolean }[] = []; let eye: Vec3 = [30, 6, 30], look: Vec3 = [0, 1, 0], shown = 45, cutAt = -Infinity;
    for (let i = 0; i < 30 * 90; i++) {
      const t = i / 30, o = stage.shot({ key: 'scene:a', focus: 'a', members: ids, tier: 1, ...more }, { id: 'a', entities: Object.fromEntries(ids.map((id) => [id, { p: cast[id], yaw: 0, activity }])), chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, shown, aspect: 16 / 9, roots: [] }, eye, look, t, cutAt, () => true);
      if (!o || o === 'reject' || !('pose' in o)) continue;
      const p = o.pose; eye = [...p.eye] as Vec3; look = [...p.look] as Vec3; shown = p.fov; if (p.cut) cutAt = t;
      if (p.cut && o.scale === 'W') { assert.equal(!!o.wide, activity === 'dance' && o.beat.why !== 'place'); const d = look.map((x, k) => x - eye[k]), n = Math.hypot(...d), z = [cast.a[0] - eye[0], .875 - eye[1], cast.a[2] - eye[2]].reduce((s, x, k) => s + x * d[k] / n, 0);
        out.push({ why: o.beat.why, share: 1.75 / (2 * z * Math.tan(shown * Math.PI / 360)), whole: ids.every((id) => onScreen(eye, look, shown, 16 / 9, cast[id]) && onScreen(eye, look, shown, 16 / 9, [cast[id][0], 1.75, cast[id][2]])) }); }
    }
    return out;
  };
  const places: { why: string; share: number }[] = [];
  for (let seed = 1; seed <= 5; seed++) {
    const all = await wides(seed, ['a', 'b', 'c'], 'dance', {});
    assert.ok(all.length > 0 && all.every((x) => x.share >= 0.25 && x.whole), `seed ${seed}: ${all.map((x) => `${x.why} ${(100 * x.share).toFixed(0)} %${x.whole ? '' : ' cropped'}`)}`);
    places.push(...(await wides(seed, ['a'], 'dance', { key: 'change:lamp', tier: 2, story: { things: ['lamp'] } })).filter((x) => x.why === 'place'));
  }
  assert.ok(places.some((x) => x.share < 0.25), `the wides of a place: ${places.map((x) => `${x.why} ${(100 * x.share).toFixed(0)} %`)}`);
  // (those who stand far apart are all in the picture first)
  const far = [[0, 0, 0], [-6, 0, 0], [6, 0, 0]] as Vec3[], o = new Lens().apply({ t: 0, pose: { eye: [0, 1.6, 10], look: [0, 1, 0], fov: 45, cut: true }, aspect: 16 / 9, beat: {}, kind: 'scene', wide: false, souls: far, cue: false, ask: { scale: 'W', move: 'still', least: 0.27 } });
  assert.ok(far.every((p) => onScreen([0, 1.6, 10], o.look, o.fov, 16 / 9, p)), `${o.fov}`);
});

test('#10945: while its director stays, a picture from near shows the face of who speaks, or all of them are shown instead', async () => {
  const { BroadcastStage, sequences } = await page(), cast: Record<string, Vec3> = { a: [0, 0, 0], b: [1.6, 0, 0.8] }, ids = Object.keys(cast);
  // (both face +x; with `wall`, one stands half a metre before their faces)
  const near = async (seed: number, wall: boolean, doing: string) => {
    const stage = new BroadcastStage(seed, await sequences(seed)), map = new SpaceMap(); let eye: Vec3 = [-6, 2, 6], look: Vec3 = [0, 1, 0], shown = 45, cutAt = -Infinity, closes = 0, blind = 0, pictures = 0;
    map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', [0, 0, 0]), ...(wall ? [node('w', 'eden:wall', [2.3, 0, 0], { solids: [[0, 0, 150, 12000, 0, 0, 4000, 1, 0]] })] : [])], removed: [] } })!);
    // (the page has one map: what the tests before this one left there goes)
    const pages = stage.follow.world.space.map; pages.apply({ tiles: [...map.tiles.values()], gone: [...pages.tiles.keys()].filter((k) => !map.tiles.has(k)), rooms: map.rooms });
    for (let i = 0; i < 30 * 90; i++) {
      const t = i / 30, o = stage.shot({ key: 'scene:a', focus: 'a', members: ids, tier: 1, stays: true, held: t - cutAt, acts: [ids[Math.floor(t / 25) % 2]] }, { id: 'a', entities: Object.fromEntries(ids.map((id) => [id, { p: cast[id], yaw: 0, activity: doing }])), chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, shown, aspect: 16 / 9, roots: [] }, eye, look, t, cutAt, () => true);
      if (!o || o === 'reject' || !('pose' in o)) continue;
      const p = o.pose; eye = [...p.eye] as Vec3; look = [...p.look] as Vec3; shown = p.fov; if (!p.cut) continue;
      cutAt = t; pictures++; if (o.scale !== 'C') continue;
      closes++; const at = cast[o.lead], x = eye[0] - at[0], z = eye[2] - at[2]; if (x < Math.cos(75.1 * Math.PI / 180) * Math.hypot(x, z)) blind++;
    }
    return { closes, blind, pictures };
  };
  let open = 0; for (let seed = 1; seed <= 6; seed++) for (const wall of [false, true]) for (const doing of ['dance', 'sit']) { const n = await near(seed, wall, doing); if (!wall) open += n.closes; assert.ok(n.blind === 0 && n.pictures > 0, `seed ${seed}, ${doing}, ${wall ? 'a wall' : 'open'}: ${JSON.stringify(n)}`); }
  assert.ok(open > 0, 'there are pictures from near');
});

test('#10948: from a picture that is held the next scene is cut to and looked at at once, also right after a cut of the stage that nobody saw', async () => {
  const { BroadcastStage, sequences } = await page(); let after = 0;
  for (const [x, z] of [[0, 8], [0, 11], [-8, 0], [14, 3]]) for (const late of [2, 5, 12]) {
    const cast: Record<string, Vec3> = { a: [0, 0, 0], b: [1.6, 0, 0.8], c: [x, 0, z], d: [x + 1.4, 0, z + 0.6] }, stage = new BroadcastStage(1, await sequences(1)); let eye: Vec3 = [-6, 2, 6], look: Vec3 = [0, 1, 0], shown = 45, cutAt = -Infinity, unseen = -1, done = false;
    const pages = stage.follow.world.space.map; pages.apply({ tiles: [], gone: [...pages.tiles.keys()], rooms: new SpaceMap().rooms });
    for (let i = 0; i < 30 * 60 && !done; i++) {
      // (the first scene's second picture is made after 29 s, while its first is held; `late` pictures on, its director goes elsewhere)
      const t = i / 30, next = unseen >= 0 && i >= unseen + late, ids = next ? ['c', 'd'] : ['a', 'b']; stage.held = unseen >= 0;
      const o = stage.shot({ key: next ? 'news:2' : 'news:1', focus: ids[0], members: ids, tier: 1, stays: true, held: next ? 0 : t }, { id: ids[0], entities: Object.fromEntries(Object.keys(cast).map((id) => [id, { p: cast[id], yaw: 0, activity: 'sit' }])), chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, shown, aspect: 16 / 9, roots: [] }, eye, look, t, cutAt, () => true);
      if (!o || o === 'reject' || !('pose' in o)) continue;
      const p = o.pose; eye = [...p.eye] as Vec3; look = [...p.look] as Vec3; shown = p.fov; if (p.cut && t > 20 && unseen < 0) unseen = i; else if (p.cut && t < 20) cutAt = t;
      if (!next) continue;
      done = true; after++; const off = angle(eye, look, [x + 0.7, look[1], z + 0.3]); assert.ok(p.cut, `${x}, ${z}, ${late}: a cut`); assert.ok(off < 20, `${x}, ${z}, ${late}: it looks ${off.toFixed(0)} degrees past them`);
    }
  }
  assert.equal(after, 12);
});
