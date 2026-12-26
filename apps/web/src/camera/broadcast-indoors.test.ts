// Broadcast indoors: a lens that never warps the room, a camera at about eye height, and a place that shows the Soul's
// body with nothing large before the lens. Follow keeps its own views (interior.test.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SpaceMap } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { MapNode } from './space-map/inputs.ts';
import { Interior, INTERIOR } from './interior.ts';
import { FollowPlanner, type Pose, type View } from './planner/planner.ts';
import type { SubjectIn, Vec3 } from './planner/subject.ts';
import { headInView, onScreen, type Ask } from './broadcast-moves.ts';
import { Lens } from './broadcast-sequences.ts';
import { bodyPoints } from '../broadcast-empty.ts';

/** The widest lens a room is drawn with (degrees tall), and what counts as about eye height (metres over the floor). */
const WIDEST = 60, EYE = [1.4, 1.95];
const Q = 2 ** 30;
const node = (id: string, kind: string, at: Vec3, extra: Partial<MapNode> = {}): MapNode =>
  ({ id, kind, parent: null, slot: null, pos: [at[0] * 1e6, at[1] * 1e6, at[2] * 1e6], rot: [Q, 0, 0, 0], ...extra });
const wall = (id: string, x: number, z: number, hx: number, hz: number) => node(id, 'eden:wall', [x, 0, z], { solids: [[0, 0, hx * 1000, hz * 1000, 0, 0, 2600, 1, 0]] });
/** A walled room `w` by `d` metres from (0, 0), its door in the west wall at z 1 to 2. */
function room(w: number, d: number): SpaceMap {
  const map = new SpaceMap();
  map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', [0, 0, 0]),
    node('r', 'eden:room', [0, 0, 0], { outline: [[0, 0], [w * 1000, 0], [w * 1000, d * 1000], [0, d * 1000]], fields: { 9: 2600 } }),
    node('doors', 'eden:house', [0, 0, 0], { doorways: [[0, 1500, 90000, 1000, 2100]] }),
    wall('n', w / 2, -0.1, w / 2 + 0.2, 0.1), wall('s', w / 2, d + 0.1, w / 2 + 0.2, 0.1), wall('e', w + 0.1, d / 2, 0.1, d / 2 + 0.2),
    wall('w1', -0.1, 0.5, 0.1, 0.5), wall('w2', -0.1, 1 + d / 2, 0.1, d / 2 - 1)], removed: [] } })!);
  return map;
}
type Box = [x0: number, y0: number, z0: number, x1: number, y1: number, z1: number];
/** The drawn scene: things that are not on the map (they were moved there). */
const drawn = (boxes: readonly Box[]) => (ax: number, ay: number, az: number, bx: number, by: number, bz: number): boolean => !boxes.some((o) => {
  let lo = 0, hi = 1;
  for (const [a, b, k] of [[ax, bx, 0], [ay, by, 1], [az, bz, 2]] as const) {
    if (Math.abs(b - a) < 1e-9) { if (a < o[k] || a > o[k + 3]) return false; continue; }
    const u = (o[k] - a) / (b - a), v = (o[k + 3] - a) / (b - a);
    lo = Math.max(lo, Math.min(u, v)); hi = Math.min(hi, Math.max(u, v));
  }
  return lo <= hi;
});
const clear = (see: ReturnType<typeof drawn>, e: Vec3, p: Vec3) => bodyPoints(p, 1.75, e).filter(([x, y, z]) => see(e[0], e[1], e[2], x, y, z)).length / 9;
/** `seconds` of the planner on Souls that stand where `at` says, facing `facing`; `each` frame sees the pose first. */
function film(map: SpaceMap, see: ReturnType<typeof drawn>, at: (t: number) => Vec3[], seconds: number, o: { facing?: number; direct?: boolean; each?: (t: number, p: Pose, planner: FollowPlanner) => void } = {}) {
  const planner = new FollowPlanner(map, see, new Interior(map)), dt = 1 / 30, frames: (Pose & { t: number })[] = [];
  let view: View = { eye: [-12, 3, 8], look: [-6, 1, 3], fov: 45, aspect: 2 };
  for (let i = 0; i < seconds / dt; i++) {
    const t = i * dt, future = (k: number) => { const f: number[] = []; for (let s = 0.1; s <= 1 + 1e-9; s += 0.1) f.push(s, ...at(t + s)[k]); return f; };
    const input: SubjectIn = { kind: at(t).length > 1 ? 'group' : 'soul', members: at(t).map((p, k) => ({ id: 'abc'[k], p, future: future(k), facing: o.facing ?? 0 })), ...(o.direct === false ? {} : { direct: true }) };
    const pose = planner.update(t, dt, input, view);
    frames.push({ ...pose, t }); o.each?.(t, pose, planner);
    view = { ...view, eye: pose.eye, look: pose.look };
  }
  return frames;
}
const cuts = (frames: readonly (Pose & { t: number })[]) => frames.filter((f) => f.cut).map((f) => f.t);
/** Degrees a view looks down. */
const down = (p: { eye: Vec3; look: Vec3 }) => Math.atan2(p.eye[1] - p.look[1], Math.hypot(p.look[0] - p.eye[0], p.look[2] - p.eye[2])) * 180 / Math.PI;

test('indoors the drawn lens never passes the cap, whatever the scale, the fit or the move asks; the lead keeps head and chest', () => {
  const asks: Ask[] = [{ scale: 'W', move: 'pull-out' }, { scale: 'M', move: 'pan' }, { scale: 'M', move: 'still' }, { scale: 'C', move: 'push-in' }];
  const casts: Vec3[][] = [[[0, 0, 2.5]], [[0, 0, 1.1]], [[0.4, 0, 1]], [[0, 0, 2], [3, 0, 1.2], [-3, 0, 1.2]], [[2, 0, 2.2], [-2.6, 0, 1.4]]];
  for (const fov of [45, 58, 70, 75]) for (const souls of casts) for (const ask of asks) for (const wide of [false, true]) {
    const lens = new Lens(), beat = {}, eye: Vec3 = [0, 1.55, 0];
    let last: Vec3 | null = null;
    for (let i = 0; i < 180; i++) {
      const out = lens.apply({ t: i / 30, pose: { eye, look: [0, 1.1, 2], fov, cut: i === 0 }, aspect: 2, beat, kind: souls.length > 1 ? 'scene' : 'soul', wide, souls, cue: false, ask, most: INTERIOR.direct?.fov ?? WIDEST } as Parameters<Lens['apply']>[0]);
      const what = `${fov} ${ask.scale} ${ask.move} ${JSON.stringify(souls)} frame ${i}`;
      assert.ok(out.fov <= WIDEST + 1e-9, `${what}: ${out.fov}`);
      assert.ok(headInView(eye, out.look, out.fov + 1e-6, 2, souls[0]), `${what}: the lead's head and chest`);
      // (the look moves gently: no jump of the picture as a crop begins)
      if (last) assert.ok(Math.hypot(out.look[0] - last[0], out.look[1] - last[1], out.look[2] - last[2]) < 0.2, `${what}: the look jumps`);
      last = out.look;
    }
  }
});

test('outdoors (no cap given) a group is still fitted by a wider lens', () => {
  const lens = new Lens(), souls = [[0, 0, 5], [5.5, 0, 5], [-5.5, 0, 5]];
  const out = lens.apply({ t: 0, pose: { eye: [0, 1.6, 0], look: [0, 1, 5], fov: 45, cut: true }, aspect: 16 / 9, beat: {}, kind: 'scene', wide: false, souls, cue: false, ask: { scale: 'M', move: 'still' } });
  assert.ok(out.fov > 60, `${out.fov}`);
  for (const p of souls) assert.ok(onScreen([0, 1.6, 0], out.look, out.fov, 16 / 9, [p[0], 1, p[2]]));
});

test('Broadcast stands at about eye height in a room, looks nearly level, on the Soul\'s face side and far from it', () => {
  for (const [w, d, at] of [[6, 5, [3, 0, 3]], [6, 5, [1.4, 0, 3.9]], [3, 3, [1.5, 0, 2]]] as [number, number, Vec3][]) for (const facing of [0, Math.PI / 2, Math.PI, -Math.PI / 2]) {
    const last = film(room(w, d), drawn([]), () => [at], 3, { facing }).at(-1)!, far = Math.hypot(last.eye[0] - at[0], last.eye[2] - at[2]);
    const what = `${w} by ${d}, facing ${facing.toFixed(1)}: eye ${last.eye.map((x) => x.toFixed(2))}, ${down(last).toFixed(0)} degrees down, lens ${last.fov.toFixed(0)}`;
    assert.ok(last.shot.startsWith('room'), what);
    assert.ok(last.eye[1] >= EYE[0] && last.eye[1] <= EYE[1], what);
    assert.ok(down(last) < 20, what);
    assert.ok(last.fov <= WIDEST, what);
    // (in the small room a Soul that faces the wall a metre before it is filmed from there)
    assert.ok(far >= (w === 3 ? INTERIOR.nearMin : at[0] === 3 ? 2 : INTERIOR.leastSmall), `${what}: ${far.toFixed(2)} m off`);
    if (w > 3) assert.ok(Math.cos(Math.atan2(last.eye[2] - at[2], last.eye[0] - at[0]) - facing) > -0.35, `${what}: its back`);
  }
});

test('a thing moved in front of the lens is noticed: another place in the same room, one cut, and it stays', () => {
  const map = room(6, 5), at: Vec3 = [3, 0, 2.5], first = film(map, drawn([]), () => [at], 3).at(-1)!;
  // a loudspeaker on a stand, 1.2 m before the lens the camera stands at, on the line to the Soul; not on the map
  const far = Math.hypot(at[0] - first.eye[0], at[2] - first.eye[2]), x = first.eye[0] + ((at[0] - first.eye[0]) * 1.2) / far, z = first.eye[2] + ((at[2] - first.eye[2]) * 1.2) / far;
  const speaker: Box = [x - 0.25, 0.7, z - 0.25, x + 0.25, 1.9, z + 0.25];
  let there = false;
  const see = drawn([speaker]), frames = film(map, (...a) => !there || see(...a), () => [at], 60, { each: (t) => { there = t >= 10; } });
  const before = frames.filter((f) => f.t < 10).at(-1)!, last = frames.at(-1)!;
  assert.ok(clear(see, before.eye, at) < 0.6, 'the thing hides the Soul from where the camera stood');
  assert.ok(clear(see, last.eye, at) >= 0.6, `still behind it: ${last.eye}`);
  assert.ok(last.shot.startsWith('room') && last.eye[1] <= EYE[1], `${last.shot} ${last.eye}`);
  const after = cuts(frames).filter((t) => t >= 10);
  assert.equal(after.length, 1, `cuts at ${after}`);
  assert.ok(after[0] <= 12.5, `cut at ${after[0]}`);
});

test('a room is entered at a place no drawn thing blocks', () => {
  const map = room(6, 5), at: Vec3 = [3, 0, 2.5];
  for (const facing of [0, 2, 4]) {
    const eye = film(map, drawn([]), () => [at], 1, { facing }).at(-1)!.eye, far = Math.hypot(at[0] - eye[0], at[2] - eye[2]);
    const x = eye[0] + ((at[0] - eye[0]) * 1.2) / far, z = eye[2] + ((at[2] - eye[2]) * 1.2) / far, see = drawn([[x - 0.25, 0.7, z - 0.25, x + 0.25, 1.9, z + 0.25]]);
    const frames = film(map, see, () => [at], 20, { facing });
    assert.ok(clear(see, frames[0].eye, at) >= 0.6 && cuts(frames).length === 1, `${frames[0].eye}: cuts ${cuts(frames)}`);
  }
});

test('the stage\'s word that a room shot is covered moves the camera to another place in the room, once', () => {
  const map = room(6, 5), at: Vec3 = [3, 0, 2.5];
  let from: Vec3 | null = null;
  const frames = film(map, drawn([]), () => [at], 40, { each: (t, p, planner) => { if (t >= 10 && (!from || Math.hypot(p.eye[0] - from[0], p.eye[2] - from[2]) < 0.1)) { from ??= p.eye; planner.screened(t, p.eye); } } });
  const last = frames.at(-1)!, after = cuts(frames).filter((t) => t >= 10);
  assert.ok(last.shot.startsWith('room') && Math.hypot(last.eye[0] - from![0], last.eye[2] - from![2]) > 1.4, `${from} to ${last.eye}`);
  assert.equal(after.length, 1, `cuts at ${after}`);
});

test('a Soul walking about a small room: no more cuts than the limiter allows, and none back and forth', () => {
  const map = room(3.4, 3.4), at = (t: number): Vec3[] => [[1.7 + 0.8 * Math.cos(t * 0.6), 0, 1.7 + 0.8 * Math.sin(t * 0.6)]];
  const frames = film(map, drawn([[1.5, 0, 1.5, 1.9, 1.4, 1.9]]), at, 60), c = cuts(frames);
  for (let i = 1; i < c.length; i++) assert.ok(c[i] - c[i - 1] >= INTERIOR.gap, `cuts at ${c}`);
  assert.ok(c.length <= 4, `cuts at ${c}`);
  for (let i = 1; i < frames.length; i++) if (!frames[i].cut) assert.ok(Math.hypot(...frames[i].eye.map((v, k) => v - frames[i - 1].eye[k])) < 0.1, `the camera jumps at ${frames[i].t}`);
});

test('two Souls talking are both shown where a place shows both', () => {
  const souls: Vec3[] = [[2.4, 0, 2.6], [3.6, 0, 2.6]], see = drawn([]), last = film(room(6, 5), see, () => souls, 4, { facing: Math.PI / 2 }).at(-1)!;
  assert.ok(last.shot.startsWith('room') && last.eye[1] <= EYE[1] && last.fov <= WIDEST, `${last.shot} ${last.eye} ${last.fov}`);
  for (const p of souls) assert.ok(onScreen(last.eye, last.look, last.fov, 2, [p[0], 1.6, p[2]]), `${last.eye} to ${p}`);
});

test('Follow in the same room is as it was: its corner, its height, its lens', () => {
  const last = film(room(6, 5), drawn([]), () => [[3, 0, 2.5]], 2, { direct: false }).at(-1)!;
  assert.ok(last.eye[1] > 2 && last.fov > 62, `${last.eye} ${last.fov}`);
});

test('the whole stage in a room: every scale under the cap at eye height, and a loudspeaker before the lens moves the camera', async () => {
  const g = globalThis as unknown as Record<string, unknown>;
  g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} };
  g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
  g.window ??= globalThis;
  const THREE = await import('three'), { BroadcastStage, sequences } = await import('./broadcast-page.ts');
  for (const timetable of [false, true]) {
    const stage = new BroadcastStage(1, timetable ? undefined : await sequences(1)), map = room(6, 5), at = [3, 0, 2.5];
    stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
    const roots = [new THREE.Group()], speaker = new THREE.Mesh(new THREE.BoxGeometry(0.5, 1.2, 0.5), new THREE.MeshBasicMaterial());
    let eye: Vec3 = [-4, 3, 9], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity, from: Vec3 | null = null;
    const after: number[] = [], scales = new Set<string>();
    for (let i = 0; i < 60 * 30; i++) {
      const t = i / 30;
      if (i === 300) {
        const far = Math.hypot(at[0] - eye[0], at[2] - eye[2]); from = eye;
        speaker.position.set(eye[0] + ((at[0] - eye[0]) * 1.2) / far, 1.3, eye[2] + ((at[2] - eye[2]) * 1.2) / far); roots[0].add(speaker);
      }
      const out = stage.shot({ key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities: { a: { p: at, yaw: 0, activity: t > 4 ? 'wave' : 'idle' } }, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 2, roots }, eye, look, t, cutAt, () => true);
      assert.ok(out && out !== 'reject' && !('round' in out), `nothing filmed at ${t}`);
      const p = out.pose;
      assert.ok(p.shot.startsWith('room') && p.fov <= WIDEST + 1e-9 && p.eye[1] >= EYE[0] && p.eye[1] <= EYE[1], `${t}: ${p.shot}, lens ${p.fov}, eye ${p.eye}`);
      if (p.cut) { cutAt = t; if (t >= 10) after.push(t); }
      eye = p.eye; look = p.look; if (out.scale) scales.add(out.scale);
    }
    assert.ok(timetable || scales.size >= 2, `${[...scales]}`);
    assert.ok(Math.hypot(eye[0] - from![0], eye[2] - from![2]) > 1, `still behind the loudspeaker: ${eye}`);
    assert.equal(after.length, 1, `cuts at ${after}`);
  }
});

test('a move round a group (the group tracker) is never made under a room\'s roof, and with the roof off keeps under the cap with the group in sight', async () => {
  const { Tracker } = await import('../broadcast-tracking.ts');
  const near = (p: readonly number[], o: Box) => Math.hypot(...[0, 1, 2].map((k) => Math.max(o[k] - p[k], 0, p[k] - o[k + 3])));
  for (const [w, d] of [[6, 5], [20, 18]]) for (const roofed of [true, false]) {
    const boxes: Box[] = [[-0.2, 0, -0.2, w + 0.2, 2.6, 0], [-0.2, 0, d, w + 0.2, 2.6, d + 0.2], [-0.2, 0, 0, 0, 2.6, d], [w, 0, 0, w + 0.2, 2.6, d], ...(roofed ? [[-0.2, 2.6, -0.2, w + 0.2, 2.8, d + 0.2] as Box] : [])];
    const see = drawn(boxes), scenery = { clear: (p: readonly number[]) => boxes.every((o) => near(p, o) > 0.8), reach: (a: readonly number[], b: readonly number[]) => (see(a[0], a[1], a[2], b[0], b[1], b[2]) ? Infinity : 0) };
    for (let seed = 0; seed < 8; seed++) {
      const tracker = new Tracker(seed), at = [w / 2, 0, d / 2];
      for (let i = 0; i < 20 * 30; i++) {
        const r = tracker.pose('group:a', at, 1.5, i / 30, scenery);
        if (!r || r === 'pending') continue;
        const e = r.pose.position, what = `${w} by ${d}, roof ${roofed}, ${r.type} at ${(i / 30).toFixed(1)} s`;
        assert.ok(!roofed, `${what}: a move under a roof`);
        assert.ok(r.pose.fov <= INTERIOR.direct.fov, `${what}: ${r.pose.fov}`);
        assert.ok(see(e[0], e[1], e[2], at[0], 1.2, at[2]), `${what}: the group is hidden`);
      }
    }
  }
});
