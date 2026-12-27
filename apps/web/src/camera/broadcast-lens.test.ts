// Broadcast's lens belongs to the shot: chosen on the cut, it stands until the next one (broadcast-sequences.ts `Lens`). It
// used to follow the Soul's distance, so the world bent round a Soul the camera came near to.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SpaceMap } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { MapNode } from './space-map/inputs.ts';
import type { Vec3 } from './planner/subject.ts';
import { headInView, onScreen, type MoveIn } from './broadcast-moves.ts';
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

test('a scene on a phone, in a room: the lens opens past the indoor limit of a wide screen where the Souls do not fit else, and only there', () => {
  const film = (aspect: number, most: number, souls: Vec3[]) => new Lens().apply({ t: 0, pose: { eye: [0, 1.5, 5], look: [0, 1, 0], fov: 50, cut: true }, aspect, beat: {}, kind: souls.length > 1 ? 'scene' : 'soul', wide: false, souls, cue: false, ask: { scale: 'M', move: 'still' }, most, tall: 0.2 });
  const far: Vec3[] = [[0, 0, 0], [-1.4, 0, 0], [1.4, 0, 0]], phone = film(0.46, INTERIOR.direct.upright, far);
  assert.ok(phone.fov > INTERIOR.direct.fov && phone.fov <= INTERIOR.direct.upright, `${phone.fov}`);
  for (const p of far) assert.ok(onScreen(phone.eye, phone.look, phone.fov, 0.46, [p[0], 1.55, p[2]], 1));
  assert.ok(film(0.46, INTERIOR.direct.upright, [far[0]]).fov < INTERIOR.direct.fov);
});

test('a Soul of a scene with a shoulder out of the picture is not in it', async () => {
  const { BroadcastStage, sequences } = await page(), seen: number[] = [];
  // (the picture ends 1.5 m to the side of the first Soul, from 6 m; the other one's middle is 0.1 m inside, or 0.4 m)
  for (const x of [1.4, 1.1]) {
    const stage = new BroadcastStage(1, await sequences(1)), planner = stage.follow.planner, update = planner.update.bind(planner); let bad = 0, scenes = 0, cutAt = -Infinity, eye: Vec3 = [0, 1.6, 6], look: Vec3 = [0, 1.3, 0];
    planner.update = (t, dt, input, view) => { if (input.kind === 'group') { scenes++; if (input.first?.out) bad++; } return update(t, dt, input, view); };
    for (let i = 0; i < 60 * 30; i++) {
      (stage as unknown as { moved: unknown }).moved = { eye: [0, 1.4, 6], look: [0, 1.4, 0], fov: (2 * Math.atan(1.5 / 6 / (16 / 9)) * 180) / Math.PI };
      const o = stage.shot({ key: 'scene:a,b', focus: 'a', members: ['a', 'b'] }, { id: 'a', entities: { a: { p: [0, 0, 0], yaw: Math.PI / 2, activity: 'talk' }, b: { p: [x, 0, 0], yaw: -Math.PI / 2, activity: 'talk' } }, chunks: [], tick: i / 1.5, dt: 1 / 30, step: 1 / 30, fov: 45, shown: 45, aspect: 16 / 9, roots: [] }, eye, look, i / 30, cutAt, () => true);
      if (!o || o === 'reject' || 'round' in o) continue;
      if (o.pose.cut) cutAt = i / 30;
      eye = o.pose.eye; look = o.pose.look;
    }
    assert.ok(scenes > 30, `${scenes} pictures of both`); seen.push(bad / scenes);
  }
  assert.ok(seen[0] > 0.9 && seen[1] < 0.1, JSON.stringify(seen));
});
