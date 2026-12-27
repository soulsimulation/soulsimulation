// Broadcast's lens belongs to the shot: chosen on the cut, it stands until the next one (broadcast-sequences.ts `Lens`). It
// used to follow the Soul's distance, so the world bent round a Soul the camera came near to.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SpaceMap } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { MapNode } from './space-map/inputs.ts';
import type { Vec3 } from './planner/subject.ts';
import { headInView, type MoveIn } from './broadcast-moves.ts';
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
/** Fails when a lens changed faster than a zoom may with no cut. */
const steady = (what: string) => { let last: number | null = null; return (t: number, fov: number, cut: boolean) => {
  if (last !== null && !cut) assert.ok(Math.abs(fov - last) * FPS <= ZOOM.soft + 1e-6, `${what}, ${t.toFixed(2)} s: the lens goes from ${last.toFixed(2)} to ${fov.toFixed(2)} degrees with no cut`);
  last = fov;
}; };

test('no picture changes the lens faster than a slow zoom without a cut, whatever is asked, whoever moves, in a room and out', () => {
  let s = 7; const any = () => (s = (s * 16807) % 2147483647) / 2147483647, of = <T>(l: readonly T[]) => l[Math.floor(any() * l.length)];
  for (let run = 0; run < 60; run++) {
    const lens = new Lens(), see = steady(`run ${run}`); let shown = 45 + any() * 10; see(0, shown, false);
    let eye: Vec3 = [6, 1.6, 0], v = [0, 0], fov = 45, most: number | undefined, beat = {}, ask: MoveIn['ask'], souls: Vec3[] = [[0, 0, 0]], walk = [0, 0];
    for (let i = 0; i < 1200; i++) {
      const t = i / FPS, cut = i > 0 && any() < 0.004;
      if (cut) { const a = any() * 6.3, d = 1.5 + any() * 14; eye = [Math.cos(a) * d, 1 + any() * 3, Math.sin(a) * d]; fov = of([45, 45, 58, 70]); }
      if (i === 0 || any() < 0.01) { beat = {}; ask = { scale: of(['W', 'M', 'C'] as const), move: of(['still', 'pan', 'push-in', 'pull-out'] as const) }; }
      if (any() < 0.01) v = [(any() - 0.5) * 8, (any() - 0.5) * 8];
      if (any() < 0.01) walk = [(any() - 0.5) * 4, (any() - 0.5) * 4];
      if (any() < 0.005) souls = [souls[0], ...(any() < 0.5 ? [[any() * 6 - 3, 0, any() * 6 - 3] as Vec3] : [])];
      if (any() < 0.005) most = most ? undefined : INTERIOR.direct.fov;
      if (any() < 0.002) lens.reset();
      eye = [eye[0] + v[0] / FPS, eye[1], eye[2] + v[1] / FPS]; souls = souls.map((p) => [p[0] + walk[0] / FPS, 0, p[2] + walk[1] / FPS]);
      const out = lens.apply({ t, pose: { eye, look: [souls[0][0], 1, souls[0][2]], fov: fov + (cut ? 0 : Math.sin(t) * 5), cut }, aspect: 16 / 9, beat, kind: souls.length > 1 ? 'scene' : 'soul', wide: false, souls, cue: false, ask, shown, ...(most ? { most, tall: 0.4 } : {}) });
      see(t, out.fov, cut); shown = out.fov;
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
