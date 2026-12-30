// Broadcast indoors: a lens that never warps the room, a camera at about eye height, and a place that shows the Soul's
// body with nothing large before the lens. Follow keeps its own views (interior.test.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SpaceMap } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { MapNode } from './space-map/inputs.ts';
import { INTERIOR } from './interior-numbers.ts';
import { loadIndoors } from './interior-load.ts';
import { Interior, RoomPlans, type Spotted, type Vantage } from './interior.ts';
import { PLACES, UsedPlaces } from './used-places.ts';
import { before, OTHER, OtherSides } from './other-side.ts';
import { FollowPlanner, type Pose, type View } from './planner/planner.ts';
import type { SubjectIn, Vec3 } from './planner/subject.ts';
import { headInView, onScreen, soulInView, type Ask } from './broadcast-moves.ts';
import { Lens } from './broadcast-sequences.ts';
import { bodyPoints } from '../broadcast-empty.ts';

// (as on a page whose indoor camera has come)
await loadIndoors();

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

test('guard: outdoors (no cap given) a group is still fitted by a wider lens', () => {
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
  const map = room(6, 5), at: Vec3 = [3, 0, 2.5], first = film(map, drawn([]), () => [at], 9.9).at(-1)!;
  // a loudspeaker on a stand, 1.2 m before the lens the camera stands at, on the line to the Soul; not on the map
  const far = Math.hypot(at[0] - first.eye[0], at[2] - first.eye[2]), x = first.eye[0] + ((at[0] - first.eye[0]) * 1.2) / far, z = first.eye[2] + ((at[2] - first.eye[2]) * 1.2) / far;
  // (at the height of that line, so that it hides the Soul from a high camera too)
  const mid = first.eye[1] + ((at[1] + 1 - first.eye[1]) * 1.2) / far, speaker: Box = [x - 0.3, mid - 0.7, z - 0.3, x + 0.3, mid + 0.7, z + 0.3];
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

test('guard: Follow in the same room is as it was: its corner, its height, its lens', () => {
  const last = film(room(6, 5), drawn([]), () => [[3, 0, 2.5]], 2, { direct: false }).at(-1)!;
  assert.ok(last.eye[1] > 2 && last.fov > 62, `${last.eye} ${last.fov}`);
});

/** The page's stage in a room, with `boxes` drawn and not on the map. */
async function stageIn(map: SpaceMap, boxes: readonly Box[], timetable: boolean) {
  const g = globalThis as unknown as Record<string, unknown>;
  g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} };
  g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
  g.window ??= globalThis;
  const THREE = await import('three'), { BroadcastStage, sequences } = await import('./broadcast-page.ts');
  const stage = new BroadcastStage(1, timetable ? undefined : await sequences(1)), roots = [new THREE.Group()];
  stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
  for (const o of boxes) { const m = new THREE.Mesh(new THREE.BoxGeometry(o[3] - o[0], o[4] - o[1], o[5] - o[2]), new THREE.MeshBasicMaterial()); m.position.set((o[0] + o[3]) / 2, (o[1] + o[4]) / 2, (o[2] + o[5]) / 2); roots[0].add(m); }
  return { stage, roots };
}

test('in a hall the lens is under the cap in every frame, whatever its shot is called, and after a change of subject', async () => {
  // a piano that is drawn and not on the map, and a cupboard
  const map = room(10, 8), boxes: Box[] = [[4.2, 0, 3.4, 5.8, 1.7, 4.2], [7.4, 0, 1.2, 8.2, 2, 2]];
  for (const timetable of [false, true]) {
    const { stage, roots } = await stageIn(map, boxes, timetable);
    let eye: Vec3 = [-4, 3, 9], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity, over = 0, widest = 0;
    for (let i = 0; i < 90 * 30; i++) {
      const t = i / 30, id = t % 30 < 18 ? 'a' : 'b', walk = (s: number) => [5 + 3.4 * Math.cos(s * 0.25), 0, 4 + 2.7 * Math.sin(s * 0.25)];
      const entities = { a: { p: walk(t), yaw: t * 0.25, activity: 'walk' }, b: { p: [8.8, 0, 5.8], yaw: 2, activity: 'idle' } };
      const out = stage.shot({ key: `soul:${id}`, focus: id, members: [id] }, { id, entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 2, roots }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) continue;
      const p = out.pose, inside = p.eye[0] > 0 && p.eye[0] < 10 && p.eye[2] > 0 && p.eye[2] < 8 && p.eye[1] < 2.6;
      if (inside) { widest = Math.max(widest, p.fov); if (p.fov > WIDEST) over++; }
      if (p.cut) cutAt = t;
      eye = p.eye; look = p.look;
    }
    assert.equal(over, 0, `${over} frames over ${WIDEST} degrees, the widest ${widest.toFixed(0)}`);
    assert.ok(widest > 0, 'filmed from inside the hall');
  }
});

test('the lines of sight asked in one frame are few: with one Soul or eight, and where no place shows it', () => {
  const eight: Vec3[] = Array.from({ length: 8 }, (_, k) => [2.2 + (k % 4) * 1.1, 0, 2 + Math.floor(k / 4) * 1.2]);
  // (none: a screen round the Soul, that no place in the room sees over)
  const shut: Box[] = [[2.4, 0, 1.9, 3.6, 2.6, 2], [2.4, 0, 3, 3.6, 2.6, 3.1], [2.4, 0, 1.9, 2.5, 2.6, 3.1], [3.5, 0, 1.9, 3.6, 2.6, 3.1]];
  const pillars: Box[] = [[1.5, 0, 1, 1.9, 2, 1.4], [4.6, 0, 3.6, 5, 2, 4], [5.6, 0, 1, 6, 2, 1.4]];
  for (const [what, map, souls, boxes] of [['one', room(6, 5), [[3, 0, 2.5]], []], ['eight', room(8, 6), eight, pillars], ['no place', room(6, 5), [[3, 0, 2.5]], shut]] as [string, SpaceMap, Vec3[], Box[]][]) {
    let n = 0, all = 0, first = 0, most = 0, frames = 0;
    const see = drawn(boxes);
    film(map, (...a) => { n++; return see(...a); }, () => souls, 30, { each: () => { if (frames++) most = Math.max(most, n); else first = n; all += n; n = 0; } });
    // (one frame may ask more: the one that has no shot to keep; `INTERIOR.direct` `first` and `lines`, and the views Follow has too)
    assert.ok(first <= 90, `${what}: ${first} lines in the first frame`);
    assert.ok(most <= 40, `${what}: ${most} lines in one frame`);
    assert.ok(all / frames <= 6, `${what}: ${(all / frames).toFixed(1)} lines a frame on average`);
  }
});

test('a thing set down before the lens: a Soul at rest is seen again within about five seconds wherever a clear place exists', () => {
  // (150 rooms drawn from one seed: size, furniture, the Soul's place and the way it faces, how near the lens the thing comes down)
  let n = 5;
  const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, slow: string[] = [];
  let rooms = 0;
  for (let k = 0; k < 150; k++) {
    const w = 3 + rnd() * 5, d = 3 + rnd() * 4, at: Vec3 = [0.8 + rnd() * (w - 1.6), 0, 0.8 + rnd() * (d - 1.6)], facing = rnd() * 2 * Math.PI, boxes: Box[] = [];
    const things = Math.floor(rnd() * 5), off = 1 + rnd() * 0.6, half = 0.25 + rnd() * 0.35;
    for (let i = 0; i < things; i++) { const x = 0.4 + rnd() * (w - 0.8), z = 0.4 + rnd() * (d - 0.8), h = [0.8, 1.2, 1.8][Math.floor(rnd() * 3)], r = 0.2 + rnd() * 0.25; if (Math.hypot(x - at[0], z - at[2]) > r + 0.6) boxes.push([x - r, 0, z - r, x + r, h, z + r]); }
    const see = drawn(boxes);
    let eye: Vec3 | null = null, down = false, hidden = 0;
    film(room(w, d), see, () => [at], 24, { facing, each: (t, p) => {
      if (down && clear(see, p.eye, at) < 0.6) hidden++;
      eye = p.eye;
      if (t < 10 || down) return;
      const far = Math.hypot(at[0] - eye[0], at[2] - eye[2]), o = Math.min(off, far - half - 0.35), x = eye[0] + ((at[0] - eye[0]) * o) / far, z = eye[2] + ((at[2] - eye[2]) * o) / far;
      boxes.push([x - half, 0, z - half, x + half, 1.95, z + half]); down = true;
    } });
    let open = false;
    for (let x = 0.35; x <= w - 0.35 && !open; x += 0.15) for (let z = 0.35; z <= d - 0.35 && !open; z += 0.15) open = Math.hypot(x - at[0], z - at[2]) >= 0.8 && !boxes.some((o) => x > o[0] - 0.12 && x < o[3] + 0.12 && z > o[2] - 0.12 && z < o[5] + 0.12) && clear(see, [x, 1.55, z], at) >= 0.6;
    if (!open) continue;
    rooms++;
    if (hidden / 30 > 5.5) slow.push(`room ${k} (${w.toFixed(1)} by ${d.toFixed(1)} m): ${(hidden / 30).toFixed(1)} s`);
  }
  assert.ok(rooms > 100, `${rooms} rooms with a clear place`);
  assert.deepEqual(slow, []);
});

test('a new subject in a small room is filmed from inside it, also with the cut limit used up: never from the door, past both Souls', () => {
  // (two Souls at rest; Broadcast cuts from one to the other and to both, every seven seconds: more cuts than the limiter has)
  const shell = (w: number, d: number): Box[] => [[-0.2, 0, -0.2, w + 0.2, 2.6, 0], [-0.2, 0, d, w + 0.2, 2.6, d + 0.2], [w, 0, -0.2, w + 0.2, 2.6, d + 0.2], [-0.2, 0, -0.2, 0, 2.6, 1], [-0.2, 0, 2, 0, 2.6, d + 0.2], [-0.2, 2.1, 1, 0, 2.6, 2]];
  let n = 11;
  const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, outside: string[] = [];
  for (let k = 0; k < 20; k++) {
    const w = 4 + rnd() * 3, d = 4 + rnd() * 3, place = (): Vec3 => [1 + rnd() * (w - 2), 0, 1 + rnd() * (d - 2)], a = place();
    let b = place();
    while (Math.hypot(a[0] - b[0], a[2] - b[2]) < 1.2) b = place();
    const map = room(w, d), see = drawn(shell(w, d)), planner = new FollowPlanner(map, see, new Interior(map)), dt = 1 / 30;
    const soul = (id: string, p: Vec3) => ({ id, p, future: Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, ...p]).flat(), facing: rnd() * 6 }), A = soul('a', a), B = soul('b', b);
    let view: View = { eye: [-9, 2, 1.5], look: [1, 1, 1.5], fov: 45, aspect: 1.78 }, out = 0, hidden = 0;
    for (const [i, members] of [[A], [B], [A, B], [B], [A, B], [A], [A, B], [B]].entries()) for (let f = 0; f < 210; f++) {
      const pose = planner.update((i * 210 + f) * dt, dt, { kind: members.length > 1 ? 'group' : 'soul', direct: true, ...(i && !f ? { fresh: true } : {}), members }, view), e = pose.eye;
      view = { ...view, eye: e, look: pose.look };
      if (!(e[0] > 0 && e[0] < w && e[2] > 0 && e[2] < d)) out++;
      if (members.some((m) => clear(see, e, m.p) < 0.6)) hidden++;
    }
    if (out || hidden) outside.push(`room ${k}: outside ${(out / 30).toFixed(1)} s, a Soul hidden ${(hidden / 30).toFixed(1)} s`);
  }
  assert.deepEqual(outside, []);
});

test('a room view that looks down more than 15 degrees is rare where a flatter place shows the Soul', () => {
  let n = 3, rooms = 0;
  const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, steep: string[] = [];
  for (let k = 0; k < 200; k++) {
    const w = 3 + rnd() * 2.5, d = 3 + rnd() * 2.5, at: Vec3 = [0.8 + rnd() * (w - 1.6), 0, 0.8 + rnd() * (d - 1.6)], boxes: Box[] = [];
    for (let i = Math.floor(rnd() * 6); i > 0; i--) { const x = 0.4 + rnd() * (w - 0.8), z = 0.4 + rnd() * (d - 0.8), r = 0.2 + rnd() * 0.25; if (Math.hypot(x - at[0], z - at[2]) > r + 0.6) boxes.push([x - r, 0, z - r, x + r, 1.8, z + r]); }
    const see = drawn(boxes), pose = film(room(w, d), see, () => [at], 6, { facing: rnd() * 6 }).at(-1)!;
    // (a flatter place with room to spare: clear of the walls and the furniture, the whole body in sight)
    let flat = 0;
    for (let x = 0.5; x <= w - 0.5; x += 0.2) for (let z = 0.5; z <= d - 0.5; z += 0.2) if (Math.hypot(x - at[0], z - at[2]) > 2.1 && !boxes.some((o) => x > o[0] - 0.4 && x < o[3] + 0.4 && z > o[2] - 0.4 && z < o[5] + 0.4) && clear(see, [x, 1.55, z], at) === 1) flat++;
    if (flat < 8) continue;
    rooms++;
    if (down(pose) > 16) steep.push(`room ${k} (${w.toFixed(1)} by ${d.toFixed(1)} m): ${down(pose).toFixed(0)} degrees, ${flat} flatter places`);
  }
  assert.ok(rooms > 60, `${rooms} rooms with a flatter place`);
  assert.ok(steep.length <= rooms * 0.1, `${steep.length} of ${rooms} rooms: ${steep.join('; ')}`);
});

/** The share of the frame's height a standing person at `p` takes. */
const tall = (e: Vec3, fov: number, p: readonly number[]) => 1.75 / (2 * Math.hypot(p[0] - e[0], p[2] - e[2]) * Math.tan((fov * Math.PI) / 360));

test('people in a long room are not filmed small: two at about 40 percent of the picture, four at about 30, through every scale of the stage', async () => {
  for (const [w, d] of [[7, 12], [12, 9]]) for (const [n, least] of [[2, 0.36], [4, 0.27]]) {
    const map = room(w, d), { stage, roots } = await stageIn(map, [], false), at = [[3, 0, 2.6], [4.4, 0, 2.6], [3, 0, 3.8], [4.4, 0, 3.8]].slice(0, n);
    const entities = Object.fromEntries(at.map((p, k) => ['abcd'[k], { p, yaw: k % 2 ? Math.PI : 0, activity: 'talk' }])), members = Object.keys(entities);
    let eye: Vec3 = [-4, 3, 9], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity, small = 0, all = 0, was: { eye: Vec3; fov: number } | null = null, jumps = 0;
    for (let i = 0; i < 40 * 30; i++) {
      const t = i / 30, out = stage.shot({ key: 'scene:a', focus: 'a', members }, { id: 'a', entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) { was = null; continue; }
      const p = out.pose, inside = p.eye[0] > 0 && p.eye[0] < w && p.eye[2] > 0 && p.eye[2] < d && p.eye[1] < 2.6;
      if (inside) { all++; if (out.souls.some((id) => tall(p.eye, p.fov, (entities as Record<string, { p: number[] }>)[id].p) < least)) small++; }
      // (the lens never jumps wider from the place it stands at)
      if (was && Math.hypot(p.eye[0] - was.eye[0], p.eye[2] - was.eye[2]) < 0.5 && p.fov > was.fov + 3) jumps++;
      was = inside ? { eye: p.eye, fov: p.fov } : null;
      if (p.cut) cutAt = t;
      eye = p.eye; look = p.look;
    }
    const what = `${n} in ${w} by ${d} m: small ${small} of ${all} frames, ${jumps} jumps of the lens`;
    assert.ok(all > 600, what);
    assert.ok(small <= all * 0.05, what);
    assert.equal(jumps, 0, what);
  }
});

test('a table between the lens and a Soul counts against a place', () => {
  // (a low wide table on the map; the drawn scene has none of it: only the legs are behind it)
  const plan = (table: boolean) => { const map = new SpaceMap(); map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', [0, 0, 0]),
    node('r', 'eden:room', [0, 0, 0], { outline: [[0, 0], [7000, 0], [7000, 6000], [0, 6000]], fields: { 9: 2600 } }), node('doors', 'eden:house', [0, 0, 0], { doorways: [[0, 1500, 90000, 1000, 2100]] }),
    wall('n', 3.5, -0.1, 3.7, 0.1), wall('s', 3.5, 6.1, 3.7, 0.1), wall('e', 7.1, 3, 0.1, 3.2), wall('w1', -0.1, 0.5, 0.1, 0.5), wall('w2', -0.1, 4, 0.1, 2),
    ...(table ? [node('t', 'eden:table', [x, 0, z], { solids: [[0, 0, 500, 500, 0, 0, 750, 1, 0]] })] : [])], removed: [] } })!); return map; };
  const at: Vec3 = [2, 0, 3];
  let x = 0, z = 0, tried = 0, kept = 0;
  // (turned further aside, its face counts for more than the table)
  for (const facing of [0, 0.2, -0.2, 0.5, -0.5]) {
    const e = film(plan(false), drawn([]), () => [at], 1, { facing }).at(-1)!.eye, far = Math.hypot(e[0] - at[0], e[2] - at[2]);
    x = at[0] + ((e[0] - at[0]) * 1.4) / far; z = at[2] + ((e[2] - at[2]) * 1.4) / far;
    const map = plan(true), now = film(map, drawn([]), () => [at], 1, { facing }).at(-1)!.eye;
    assert.ok(map.sight(e[0], e[1], e[2], at[0], 0.2, at[2]) === 1, 'the table hides the feet from the first place');
    tried++; if (map.sight(now[0], now[1], now[2], at[0], 0.2, at[2]) === 1) kept++;
  }
  assert.equal(kept, 0, `${kept} of ${tried} filmed over the table`);
});

test('a new subject already in the picture, best filmed from the same place: no cut, and the lens goes to it without a jump', () => {
  let n = 7, same = 0;
  const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, bad: string[] = [];
  for (let k = 0; k < 20; k++) {
    const w = 5 + rnd() * 5, d = 5 + rnd() * 4, a: Vec3 = [1 + rnd() * (w - 3.2), 0, 1 + rnd() * (d - 2)], side = a[2] < d / 2 ? Math.PI / 2 : -Math.PI / 2, dt = 1 / 30, map = room(w, d), planner = new FollowPlanner(map, drawn([]), new Interior(map));
    const soul = (id: string, p: Vec3, facing: number) => ({ id, p, future: Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, ...p]).flat(), facing }), A = soul('a', a, side), B = soul('b', [a[0] + 1.2, 0, a[2]], side);
    let view: View = { eye: [-9, 2, 1.5], look: [1, 1, 1.5], fov: 45, aspect: 1.78 }, was: Pose | null = null;
    for (const [i, members] of [[A], [A, B], [B], [B, A], [A]].entries()) for (let f = 0; f < 240; f++) {
      const pose = planner.update((i * 240 + f) * dt, dt, { kind: members.length > 1 ? 'group' : 'soul', direct: true, ...(i && !f ? { fresh: true } : {}), members }, view);
      if (was && Math.hypot(pose.eye[0] - was.eye[0], pose.eye[2] - was.eye[2]) < 0.5) {
        if (!f) same++;
        if (pose.cut || Math.abs(pose.fov - was.fov) > 1) bad.push(`room ${k}, subject ${i}: lens ${was.fov.toFixed(0)} to ${pose.fov.toFixed(0)}${pose.cut ? ', a cut' : ''}`);
      }
      view = { ...view, eye: pose.eye, look: pose.look }; was = pose;
    }
  }
  assert.ok(same > 5, `${same} subjects filmed from the same place`);
  assert.deepEqual(bad, []);
});

test('when the subject changes in a small room without a cut, the picture turns and its lens moves gently', async () => {
  // (three Souls at rest and one that walks; Broadcast's subject changes every nine seconds)
  let n = 3, changes = 0, frames = 0;
  const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, bad: string[] = [];
  for (let k = 0; k < 8; k++) {
    const w = 4 + rnd() * 3, d = 4 + rnd() * 3, { stage, roots } = await stageIn(room(w, d), [], false), rest = Array.from({ length: 3 }, () => ({ p: [0.9 + rnd() * (w - 1.8), 0, 0.9 + rnd() * (d - 1.8)], yaw: rnd() * 6 }));
    let eye: Vec3 = [-4, 3, 9], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity, was: { eye: Vec3; dir: number[]; fov: number } | null = null, before = '';
    for (let i = 0; i < 90 * 30; i++) {
      const t = i / 30, lead = 'abcd'[Math.floor(t / 9) % 4], pair = Math.floor(t / 9) % 3 === 2, other = lead === 'a' ? 'b' : 'a', turn = t * 0.3;
      const entities = { a: { ...rest[0], activity: 'talk' }, b: { ...rest[1], activity: 'idle' }, c: { ...rest[2], activity: 'wave' }, d: { p: [w / 2 + (w / 2 - 1) * Math.cos(turn), 0, d / 2 + (d / 2 - 1) * Math.sin(turn)], yaw: turn + Math.PI / 2, activity: 'walk' } };
      const out = stage.shot({ key: `${pair ? 'scene' : 'soul'}:${lead}`, focus: lead, members: pair ? [lead, other] : [lead] }, { id: lead, entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) { was = null; continue; }
      const p = out.pose, v = p.look.map((q, j) => q - p.eye[j]), L = Math.hypot(...v), dir = v.map((q) => q / L);
      if (was && !p.cut && Math.hypot(p.eye[0] - was.eye[0], p.eye[2] - was.eye[2]) < 0.2) {
        frames++;
        if (before !== lead) changes++;
        const by = (Math.acos(Math.min(1, dir[0] * was.dir[0] + dir[1] * was.dir[1] + dir[2] * was.dir[2])) * 180) / Math.PI, lens = Math.abs(p.fov - was.fov);
        if (by > 5 || lens > 3) bad.push(`room ${k} at ${t.toFixed(2)} s: ${by.toFixed(0)} degrees, lens by ${lens.toFixed(0)}`);
      }
      was = { eye: p.eye, dir, fov: p.fov }; before = lead;
      if (p.cut) cutAt = t;
      eye = p.eye; look = p.look;
    }
  }
  assert.ok(frames > 10000 && changes > 5, `${changes} changes without a cut in ${frames} frames`);
  assert.deepEqual(bad, []);
});

/** Broadcast on one Soul at rest at `a`, facing `facing`, with another where `b` says: each frame's view, and how far the other stands from the lens. */
function besides(w: number, d: number, a: Vec3, b: (t: number, eye: Vec3 | null, look: Vec3) => Vec3, seconds: number, facing: number) {
  const map = room(w, d), planner = new FollowPlanner(map, drawn([]), new Interior(map)), dt = 1 / 30, out: { t: number; cut: boolean; eye: Vec3; look: Vec3; fov: number; p: Vec3; other: number; ahead: boolean }[] = [];
  const future = Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, ...a]).flat();
  let view: View = { eye: [-9, 2, 1.5], look: [1, 1, 1.5], fov: 45, aspect: 1.78 }, eye: Vec3 | null = null;
  for (let i = 0; i < seconds / dt; i++) {
    const p = b(i * dt, eye, view.look), pose = planner.update(i * dt, dt, { kind: 'soul', direct: true, members: [{ id: 'a', p: a, future, facing }], others: [p] }, view), e = pose.eye;
    view = { ...view, eye: e, look: pose.look }; eye = [e[0], e[1], e[2]];
    out.push({ t: i * dt, cut: !!pose.cut, eye, look: pose.look, fov: pose.fov, p, other: Math.hypot(e[0] - p[0], e[2] - p[2]), ahead: (p[0] - e[0]) * (pose.look[0] - e[0]) + (p[2] - e[2]) * (pose.look[2] - e[2]) > 0 });
  }
  return out;
}

test('no place is taken where another Soul fills the picture, while the room has one that shows the Soul without that', () => {
  let n = 5, tried = 0;
  const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff, bad: string[] = [];
  for (let k = 0; k < 60; k++) {
    const w = 4 + rnd() * 2, d = 4 + rnd() * 2, a: Vec3 = [1 + rnd() * (w - 2), 0, 1 + rnd() * (d - 2)], facing = rnd() * 6.28;
    // (the other Soul a metre before the place the camera takes when alone)
    const alone = besides(w, d, a, () => [50, 0, 50], 1, facing).at(-1)!.eye, far = Math.hypot(a[0] - alone[0], a[2] - alone[2]);
    if (far < 2.2) continue;
    const b: Vec3 = [alone[0] + (a[0] - alone[0]) / far, 0, alone[2] + (a[2] - alone[2]) / far], last = besides(w, d, a, () => b, 1, facing).at(-1)!;
    tried++;
    if (last.other < 1.4) bad.push(`room ${k}: ${last.other.toFixed(2)} m`);
  }
  assert.ok(tried > 30, `${tried} rooms`);
  assert.deepEqual(bad, []);
});

test('a Soul that walks up to the lens and stays is cut away from within seconds; one that passes is not', () => {
  const a: Vec3 = [3.6, 0, 3.4], away: Vec3 = [50, 0, 50];
  // (it stands 0.8 m before the lens, wherever the camera is when it comes)
  const visit = (from: number, to: number) => { let at: Vec3 | null = null; return (t: number, e: Vec3 | null): Vec3 => { if (t < from || t >= to || !e) return away; const L = Math.hypot(a[0] - e[0], a[2] - e[2]); return at ??= [e[0] + (a[0] - e[0]) * 0.8 / L, 0, e[2] + (a[2] - e[2]) * 0.8 / L]; }; };
  const stays = besides(5, 5, a, visit(20, 60), 40, Math.PI), near = stays.filter((f) => f.ahead && f.other < 1.4);
  assert.ok(near.length && near.length / 30 < 2.5, `it fills the picture for ${(near.length / 30).toFixed(1)} s`);
  assert.equal(stays.filter((f) => f.cut && f.t > 20).length, 1);
  assert.equal(besides(5, 5, a, visit(20, 21.2), 40, Math.PI).filter((f) => f.cut && f.t > 20).length, 0);
  // (one that comes up to every new place)
  let from: Vec3 | null = null, at: Vec3 = away;
  const chases = besides(5, 5, a, (t, e) => { if (t > 20 && e && (!from || Math.hypot(e[0] - from[0], e[2] - from[2]) > 0.3)) { from = e; const L = Math.hypot(a[0] - e[0], a[2] - e[2]); at = [e[0] + (a[0] - e[0]) * 0.8 / L, 0, e[2] + (a[2] - e[2]) * 0.8 / L]; } return at; }, 60, Math.PI);
  const c = chases.filter((f) => f.cut && f.t > 20).map((f) => f.t);
  assert.ok(c.length > 1, `cuts at ${c}`);
  for (let i = 1; i < c.length; i++) assert.ok(c[i] - c[i - 1] >= 6, `cuts at ${c}`);
});

test('somebody who sits down so near that the hands are out of the picture (#11164): another place within 4 s, clearly farther off; a little farther away the camera stays', () => {
  const a: Vec3 = [5, 0, 4], away: Vec3 = [50, 0, 50];
  // (22 degrees beside the middle of the picture, as in the hall it was filmed in)
  const sits = (far: number, side: number) => { let at: Vec3 | null = null; return (t: number, e: Vec3 | null, look: Vec3): Vec3 => { if (t < 20 || !e) return away; const turn = Math.atan2(look[2] - e[2], look[0] - e[0]) + side * 22 * Math.PI / 180; return at ??= [e[0] + far * Math.cos(turn), 0, e[2] + far * Math.sin(turn)]; }; };
  let seen = 0;
  for (const facing of [0, 0.8, Math.PI / 2, 2.4, Math.PI, 4, -Math.PI / 2]) for (const side of [-1, 1]) {
    const inside = (p: Vec3) => p[0] > 0.4 && p[0] < 9.6 && p[2] > 0.4 && p[2] < 7.6, say = `facing ${facing.toFixed(1)}, side ${side}`;
    const near = besides(10, 8, a, sits(1.45, side), 40, facing), far = besides(10, 8, a, sits(1.7, side), 40, facing), came = near.find((f) => f.t >= 20.1)!, there = far.find((f) => f.t >= 20.1)!;
    if (!inside(came.p) || !inside(there.p)) continue;
    seen++;
    // (through the lens of the film, 46 degrees tall)
    const hands = (f: typeof came) => onScreen(f.eye, f.look, 46, 1.78, [f.p[0], f.p[1] + 0.8, f.p[2]], 1), left = near.filter((f) => f.cut && f.t > 20);
    assert.ok(!hands(came) && hands(there), `${say}: hands out at 1.45 m, in at 1.7 m`);
    assert.equal(left.length, 1, `${say}: cuts ${left.map((f) => f.t.toFixed(1))}`);
    assert.ok(left[0].t <= 24, `${say}: left after ${(left[0].t - 20).toFixed(1)} s`);
    assert.ok(near.at(-1)!.other >= 2, `${say}: ${near.at(-1)!.other.toFixed(2)} m off`);
    assert.equal(far.filter((f) => f.cut && f.t > 20).length, 0, `${say}: it stays`);
  }
  assert.ok(seen >= 6, `${seen} cases`);
});

test('somebody right by the lens (#11164): in a small room too the camera gets away, as far as the room gives; one who only walks by between 1.4 and 1.6 m is let pass', () => {
  const away: Vec3 = [50, 0, 50]; let left = 0, cases = 0;
  for (const [w, d] of [[3, 3], [4, 3]]) for (const facing of [0, Math.PI / 2, Math.PI, -Math.PI / 2]) {
    let at: Vec3 | null = null; const a: Vec3 = [w - 0.9, 0, d - 0.9], f = besides(w, d, a, (t, e, look) => { if (t < 20 || !e) return away; const n = Math.hypot(look[0] - e[0], look[2] - e[2]); return at ??= [e[0] + 0.7 * (look[0] - e[0]) / n, 0, e[2] + 0.7 * (look[2] - e[2]) / n]; }, 40, facing);
    cases++; if (f.at(-1)!.other >= 1.35) left++;
  }
  assert.equal(left, cases, `left ${left} of ${cases}`);
  for (const facing of [0, 1.5, 3, 4.5]) {
    let e0: Vec3 | null = null, u = [0, 0]; const f = besides(10, 8, [5, 0, 4], (t, e, look) => { if (t < 20 || !e) return away; if (!e0) { e0 = [...e]; const n = Math.hypot(look[0] - e[0], look[2] - e[2]); u = [(look[0] - e[0]) / n, (look[2] - e[2]) / n]; } const x = t - 23; return Math.abs(x) > 3 ? away : [e0[0] + u[0] * 1.25 - u[1] * x, 0, e0[2] + u[1] * 1.25 + u[0] * x]; }, 34, facing);
    assert.deepEqual(f.filter((q) => q.cut && q.t > 20).map((q) => q.t), [], `facing ${facing}: no cut for one who walks by`);
  }
  // (the Soul filmed, 1.5 m from the lens, is in the middle of its picture, head to thighs)
  for (const facing of [0, 1.5, 3, 4.5]) {
    const a: Vec3 = [5, 0, 4]; let came = false;
    const f = besides(10, 8, a, (t, e) => { if (t >= 20 && e && !came) { came = true; const n = Math.hypot(a[0] - e[0], a[2] - e[2]), x = e[0] + 1.5 * (a[0] - e[0]) / n, z = e[2] + 1.5 * (a[2] - e[2]) / n; a[0] = x; a[2] = z; } return away; }, 34, facing);
    assert.deepEqual(f.filter((q) => q.cut && q.t > 20.2).map((q) => q.t), [], `facing ${facing}: no cut from the Soul filmed`);
  }
  // (a close asked on a phone: large through its lens, from 5 m)
  const plans = new RoomPlans(room(10, 8));
  assert.equal(plans.large([0.5, 1.6, 4], [5.5, 0, 4], [5.5, 0, 4], 18, 0.46).too, false); assert.equal(plans.large([3.8, 1.6, 4], [5.5, 0, 4], [5.5, 0, 4], 40, 0.46).too, true);
});

test('a place left because somebody came too near (#11164): not for one where another Soul stands right behind the lead', () => {
  const plans = new RoomPlans(room(10, 8)), a: Vec3 = [5, 0, 4], i = plans.map.roomAt(5, 1, 4);
  plans.look = drawn([]);
  const place = (others: number[], front: number): Vec3 => { const out: { best: Vantage | null } = { best: null }; plans.spent = 0; for (const _ of plans.bodyView(i, [a], null, front, [], others, out, null, [...a])) plans.spent = 0; return out.best!.shot.anchor!; };
  for (const front of [0, 0.8, Math.PI / 2, 2.4, Math.PI, 4, -Math.PI / 2]) {
    const alone = place([], front), far = Math.hypot(a[0] - alone[0], a[2] - alone[2]), b: Vec3 = [a[0] + (a[0] - alone[0]) * 2 / far, 0, a[2] + (a[2] - alone[2]) * 2 / far], e = place(b, front);
    const turn = Math.atan2(b[2] - e[2], b[0] - e[0]) - Math.atan2(a[2] - e[2], a[0] - e[0]);
    assert.ok(Math.cos(turn) < Math.cos(10 * Math.PI / 180), `front ${front.toFixed(1)}: from ${e} the two are ${(Math.acos(Math.min(1, Math.cos(turn))) * 180 / Math.PI).toFixed(0)} degrees apart`);
  }
});

test('#10945: a place in a room is one that shows a face: of the other of two, when the lead looks at the wall; with that face hidden the lead is filmed all the same', () => {
  const plans = new RoomPlans(room(6, 5)), lead: Vec3 = [0.6, 0, 2.5], other: Vec3 = [1.6, 0, 3.2], i = plans.map.roomAt(3, 1, 2.5), turned = (e: Vec3) => Math.cos(Math.atan2(e[2] - other[2], e[0] - other[0]));
  const places = (two: string) => new UsedPlaces().at(0, { a: { p: lead, yaw: Math.PI, activity: 'play-music' }, b: { p: other, yaw: 0, activity: two } }, lead, (id) => id === 'a');
  const place = (look: ReturnType<typeof drawn>, two = 'play-music') => { plans.look = look; plans.most = Infinity; plans.lately = places(two); const out: { best: Vantage | null } = { best: null }; for (const _ of plans.bodyView(i, [lead], null, Math.PI, [], other, out, null, null, 16 / 9, null)) { /* all in one go */ } return out.best!.shot.anchor! as Vec3; };
  const e = place(drawn([])); assert.ok(turned(e) > Math.cos(75 * Math.PI / 180), `${e}`);
  assert.ok(place(drawn([[other[0] + 0.35, 1.2, other[2] - 0.4, other[0] + 0.4, 1.9, other[2] + 0.4]])));
  const faces = (two: string) => { const s: Spotted = { e, score: 0, share: 0 }; places(two).rate(s, lead, 58, 16 / 9, []); return s.faces; };
  assert.deepEqual([faces('sit'), faces('play-music')], [[], [[other[0], other[2]]]], 'one who only sits there is none of them');
});
test('#10945: of two who go on for five minutes in a small room none that shows a face comes again within twenty seconds, and none over and over', () => {
  const plans = new RoomPlans(room(6, 5)), lead: Vec3 = [3, 0, 2.5], other: Vec3 = [3.8, 0, 2.9], i = plans.map.roomAt(3, 1, 2.5), taken: { eye: Vec3; t: number }[] = [], places = new UsedPlaces(); plans.look = drawn([]); plans.most = Infinity;
  const drawnTwo = { a: { p: lead, yaw: 0, activity: 'play-music' }, b: { p: other, yaw: 1, activity: 'play-music' } };
  for (let t = 0; t < 300; t += 7.5) {
    const out: { best: Vantage | null } = { best: null };
    plans.lately = places.at(t, drawnTwo, lead, () => false);
    for (const _ of plans.bodyView(i, [lead], null, 0, [], other, out, null, null, 16 / 9, null)) { /* all in one go */ }
    const eye = out.best!.shot.anchor! as Vec3; taken.push({ eye, t });
    for (let u = 0; u <= 7.4; u += 0.1) places.at(t + u, drawnTwo, lead, () => false).stood(eye, [lead[0], 1.2, lead[2]]);
  }
  const like = (a: typeof taken[0], b: typeof taken[0]) => Math.hypot(a.eye[0] - b.eye[0], a.eye[2] - b.eye[2]) < 0.8, times = taken.map((a) => taken.filter((b) => like(a, b)).length);
  taken.forEach((a, k) => taken.slice(k + 1).forEach((b) => { if (b.t - 7.5 - a.t < PLACES.just) assert.ok(!like(a, b), `${a.eye} at ${a.t} and ${b.t} s`); }));
  assert.ok(Math.max(...times) <= 7, `${times}`); // (forty pictures: the room holds six or seven such places)
});

test('#12125: of the places in a room that show a face none comes back while one is left that was not used for minutes; then the one longest ago', () => {
  const lead: Vec3 = [5, 0, 4], other: Vec3 = [5.8, 0, 4.4], third: Vec3 = [5.4, 0, 3.2], bodies = { a: { p: lead, yaw: 0, activity: 'eat' }, b: { p: other, yaw: 3.6, activity: 'eat' }, c: { p: third, yaw: 1.6, activity: 'eat' } };
  const plans = new RoomPlans(room(10, 8)), i = plans.map.roomAt(5, 1, 4), places = new UsedPlaces(), taken: { eye: Vec3; dir: number; t: number }[] = []; plans.look = drawn([]); plans.most = Infinity;
  const all = Object.values(bodies).map((b) => b.p as Vec3), each = 12.5;
  for (let k = 0; k < 48; k++) {
    const t = k * each, first = k % 2 ? all[(k >> 1) % 3] : lead, out: { best: Vantage | null } = { best: null }; plans.lately = places.at(t, bodies, first, () => false);
    for (const _ of plans.bodyView(i, k % 2 ? [first] : all, null, 0, [], other, out, null, null, 16 / 9, null)) { /* all in one go */ }
    const eye = out.best!.shot.anchor! as Vec3; taken.push({ eye, dir: Math.atan2(first[2] - eye[2], first[0] - eye[0]), t });
    for (let u = 0; u <= each - 0.1; u += 0.1) places.at(t + u, bodies, first, () => false).stood(eye, [first[0], 1.2, first[2]]);
  }
  const back = taken.map((a, k) => Math.min(Infinity, ...taken.slice(0, k).filter((b) => Math.hypot(a.eye[0] - b.eye[0], a.eye[2] - b.eye[2]) < 1 && Math.cos(a.dir - b.dir) > Math.cos(PLACES.like)).map((b) => a.t - b.t - each)));
  const soon = back.filter((g) => g < 120).length;
  assert.ok(soon <= 1, `${soon} of ${taken.length} pictures came back within two minutes: ${back.map(Math.round)}`);
});

test('#12125: three at one table: the camera goes round them; a place beside the last ones is no new picture', () => {
  const at: Vec3[] = [[7.5, 0, 6.3], [6.1, 0, 6.3], [6.8, 0, 4.4]], ways = [Math.PI, 0, Math.PI / 2], bodies = Object.fromEntries(at.map((p, k) => ['abc'[k], { p, yaw: ways[k], activity: 'eat' }]));
  const plans = new RoomPlans(room(14, 12)), i = plans.map.roomAt(5, 1, 4), places = new UsedPlaces(), taken: { eye: Vec3; dir: number; off: number }[] = [], each = 11.5; plans.look = drawn([]); plans.most = Infinity;
  for (let k = 0; k < 52; k++) {
    const t = k * each, n = k % 5 === 4 ? 2 : k % 2, lead = at[n], out: { best: Vantage | null } = { best: null }; plans.lately = places.at(t, bodies, lead, () => false);
    for (const _ of plans.bodyView(i, [lead], null, ways[n], [], at.filter((_, q) => q !== n).flat(), out, null, null, 16 / 9, null)) { /* all in one go */ }
    const eye = out.best!.shot.anchor! as Vec3, dir = Math.atan2(lead[2] - eye[2], lead[0] - eye[0]), off = Math.min(...at.map((p, q) => { const a = Math.atan2(eye[2] - p[2], eye[0] - p[0]) - ways[q]; return Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) * 180 / Math.PI; })); taken.push({ eye, dir, off });
    for (let u = 0; u <= each - 0.1; u += 0.1) places.at(t + u, bodies, lead, () => false).stood(eye, [lead[0], 1.2, lead[2]]);
  }
  const back = taken.map((a, k) => Math.min(Infinity, ...taken.slice(0, k).map((b, j) => Math.hypot(a.eye[0] - b.eye[0], a.eye[2] - b.eye[2]) < 1.5 && Math.cos(a.dir - b.dir) > Math.cos(PLACES.like) ? (k - j - 1) * each : Infinity)));
  const soon = back.filter((g) => g < 120).length; assert.ok(soon <= 4, `${soon} of ${taken.length} pictures were much like one of the last two minutes: ${back.map(Math.round)}`); assert.ok(taken.every((a) => a.off <= 75), 'and each shows a face');
});

test('#12125: in the open, somebody who stands there and is come back to is filmed from another place each time', async () => {
  const { stage, roots } = await stageIn(new SpaceMap(), [], false), entities = { a: { p: [900, 0, 900], yaw: 0.5, activity: 'idle' }, b: { p: [960, 0, 910], yaw: 2, activity: 'idle' } }, first: Vec3[] = [];
  // (the rows of this file share one world: far from its rooms)
  let eye: Vec3 = [891, 3, 909], look: Vec3 = [900, 1, 900], cutAt = -Infinity;
  for (let i = 0; i < 240 * 30; i++) {
    const t = i / 30, turn = Math.floor(t / 12), lead = 'ab'[turn % 2];
    const out = stage.shot({ key: `soul:${lead}`, focus: lead, members: [lead] }, { id: lead, entities, nearby: entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
    assert.notEqual(out, 'reject', `${t} s: nobody is left out for it`); if (!out || out === 'reject' || 'round' in out) continue;
    eye = out.pose.eye; look = out.pose.look; if (out.pose.cut) cutAt = t; if (i % 360 === 60 && lead === 'a') first.push(eye);
  }
  const again = first.map((e, k) => first.slice(Math.max(0, k - 4), k).filter((q) => Math.hypot(q[0] - e[0], q[2] - e[2]) < 1.5).length);
  assert.ok(again.filter((n) => n).length <= 1, `${again}`);
});

test('#12125: with no other place to choose, somebody in the open is filmed from the used one again, at once', async () => {
  const { stage, roots } = await stageIn(new SpaceMap(), [], false), entities = { a: { p: [900, 0, 900], yaw: 0.5, activity: 'idle' }, b: { p: [960, 0, 910], yaw: 2, activity: 'idle' } };
  // (every place near the first of them was used a short while ago; those far off are no picture of it)
  const all: Vec3[] = []; for (let x = -17; x <= 17; x += 1.7) for (let z = -17; z <= 17; z += 1.7) for (let y = 0; y <= 6.8; y += 1.7) all.push([900 + x, y, 900 + z]);
  const places = (stage as unknown as { programme: { places: UsedPlaces } }).programme.places, left = places.left.bind(places); places.left = (lead, e, t) => (lead[0] === 900 ? all : left(lead, e, t));
  let eye: Vec3 = [891, 3, 909], look: Vec3 = [900, 1, 900], cutAt = -Infinity, seen = 0; const lost: number[] = [];
  for (let i = 0; i < 48 * 30; i++) {
    const t = i / 30, lead = 'ab'[Math.floor(t / 12) % 2];
    const out = stage.shot({ key: `soul:${lead}`, focus: lead, members: [lead] }, { id: lead, entities, nearby: entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
    if (!out || out === 'reject' || 'round' in out) { if (out === 'reject') lost.push(t); continue; }
    eye = out.pose.eye; look = out.pose.look; if (out.pose.cut) cutAt = t;
    if (lead === 'a' && i % 360 > 30) { seen++; if (out.pose.reason === 'stuck' || Math.hypot(eye[0] - 900, eye[2] - 900) > 16 || !soulInView(eye, look, out.pose.fov, 16 / 9, [900, 0, 900])) lost.push(t); }
  }
  assert.ok(seen > 600, `${seen} pictures`); assert.deepEqual(lost, []);
});

test('#12125: a place that was not used comes first only where it is nearly as good as the best', () => {
  const at = (x: number, quality: number) => ({ shot: { kind: 'hold', az: 0, frame: 0, dist: 4, height: 1.5, fov: 45, anchor: [x, 1.5, 0] }, v: { quality } });
  const names = (used: Vec3[], list: ReturnType<typeof at>[]) => (FollowPlanner.prototype as unknown as { unused(s: unknown, l: unknown): typeof list }).unused.call({ used }, { centre: [0, 0, 0] }, list).map((c) => c.shot.anchor[0]);
  assert.deepEqual(names([[4, 1.5, 0]], [at(4, 0.95), at(8, 0.9), at(40, 0.5)]), [8, 40]);
  assert.deepEqual(names([[4, 1.5, 0]], [at(4, 0.95), at(40, 0.5)]), [4, 40], 'a poor one is no reason to leave a good one');
  assert.deepEqual(names([[4, 1.5, 0]], [at(4, 0.95)]), [4]);
});

test('#12162: where every good place was used, the one used longest ago comes first', () => {
  const at = (x: number, quality: number) => ({ shot: { kind: 'hold', az: 0, frame: 0, dist: 4, height: 1.5, fov: 45, anchor: [x, 1.5, 0] }, v: { quality } }), list = [at(4, 0.95), at(8, 0.9), at(12, 0.9), at(40, 0.5)];
  const names = (...used: number[]) => (FollowPlanner.prototype as unknown as { unused(s: unknown, l: unknown): typeof list }).unused.call({ used: used.map((x) => [x, 1.5, 0]) }, { centre: [0, 0, 0] }, list).map((c) => c.shot.anchor[0]);
  assert.deepEqual(names(4, 8, 12), [12, 40]); assert.deepEqual(names(12, 4, 8), [8, 40]); assert.deepEqual(names(8, 12, 4), [4, 40]);
});

test('#12162: somebody who plays for minutes in the open, shown for 12 s again and again: no place comes back while there is one used longer ago, and the closes stay', async () => {
  const { stage, roots } = await stageIn(new SpaceMap(), [], false), entities = { a: { p: [900, 0, 900], yaw: 0.5, activity: 'play-music' }, b: { p: [960, 0, 910], yaw: 2, activity: 'idle' } }, first: Vec3[] = []; let close = 0;
  let eye: Vec3 = [891, 3, 909], look: Vec3 = [900, 1, 900], cutAt = -Infinity;
  for (let i = 0; i < 480 * 30; i++) {
    const t = i / 30, lead = 'ab'[Math.floor(t / 12) % 2];
    const out = stage.shot({ key: `soul:${lead}`, focus: lead, members: [lead] }, { id: lead, entities, nearby: entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
    if (!out || out === 'reject' || 'round' in out) continue;
    eye = out.pose.eye; look = out.pose.look; if (out.pose.cut) cutAt = t; if (i % 720 === 60) first.push(eye); if (lead === 'a' && out.pose.shot === 'close') close++;
  }
  const back = first.map((e, k) => first.slice(0, k).reduce((q, p, j) => Math.hypot(...p.map((v, n) => v - e[n])) < 1.5 ? k - j : q, Infinity));
  assert.ok(first.length >= 19); assert.ok(back.every((n) => n > 10), `${back}`);
  // (240 s of this Soul; 30 a second)
  assert.ok(close / 7200 >= 0.15, `${close}`);
});

test('#12075: in a room with an angle no place is taken outside its walls, though the drawn scene shows the way clear', () => {
  // (a wall whose level of detail has just changed is on no list of the drawn scene for a moment: the room's outline is the word on it)
  const map = new SpaceMap(), L: [number, number][] = [[0, 0], [12, 0], [12, 5], [5, 5], [5, 12], [0, 12]], out: string[] = [];
  map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [node('world', 'souls:world', [0, 0, 0]), node('r', 'eden:room', [0, 0, 0], { outline: L.map(([x, z]) => [x * 1000, z * 1000]), fields: { 9: 2600 } })], removed: [] } })!);
  const plans = new RoomPlans(map), i = map.roomAt(2, 1, 2); plans.look = drawn([]); plans.most = Infinity;
  for (const lead of [[4, 0, 4], [10, 0, 4], [4, 0, 10], [2, 0, 2]] as Vec3[]) for (let front = 0; front < 6.2; front += 0.4) {
    const found: { best: Vantage | null } = { best: null }; plans.spent = 0; for (const _ of plans.bodyView(i, [lead], null, front, [], [], found)) { /* all in one go */ }
    const [x, y, z] = found.best!.shot.anchor!; if (map.roomAt(x, y, z) !== i) out.push(`${lead}, front ${front.toFixed(1)}: from ${x}, ${z}`);
  }
  assert.deepEqual(out, []);
});

test('#10945: after four pictures in a row from inside a small room one is taken from outside, through its door', () => {
  const lead: Vec3 = [3, 0, 2.5], places = new UsedPlaces(), two = { a: { p: lead, yaw: Math.PI, activity: 'play-music' } }, plans = new RoomPlans(room(6, 5)), p = plans.of(plans.map.roomAt(3, 1, 2.5))!, e: Vec3 = [-2, 1.55, 2.5];
  const door = { ...p, spots: [...p.spots.filter((s) => s.kind !== 'door'), { x: e[0], z: e[2], kind: 'door' as const, floor: 1, clear: 1, leaf: 1 }] };
  const less = () => { places.doors(door); const s: Spotted = { e, score: 0, share: 0 }, i: Spotted = { e: [1, 1.55, 2.3], score: 0, share: 0 }; for (const x of [s, i]) places.rate(x, lead, 58, 16 / 9, []); return s.score - i.score > 5; };
  const seen: boolean[] = []; for (const [k, at] of ([[0.6, 0.6], [5.4, 0.6], [0.6, 4.4], [5.4, 4.4], [e[0], e[2]]] as const).entries()) { places.at(k * 10, two, lead, () => false).stood([at[0], 1.55, at[1]], lead); seen.push(less()); }
  assert.deepEqual(seen.slice(2), [false, true, false]);
  // (one shot that moves through the room is one picture)
  places.at(200, two, lead, () => false).stood([0.6, 1.55, 0.6], lead); for (let k = 0; k <= 90; k++) places.at(210 + k / 10, two, lead, () => false).stood([0.6 + k * 0.05, 1.55, 4.4], lead);
  assert.equal(less(), false);
  // (from there only a back shows: the room's faces come first)
  two.a.yaw = 0; for (const [k, at] of ([[0.6, 0.6], [5.4, 0.6], [0.6, 4.4], [5.4, 4.4]] as const).entries()) places.at(300 + k * 10, two, lead, () => false).stood([at[0], 1.55, at[1]], lead);
  assert.equal(less(), false);
});

test('#10945: where no face shows, a place that shows a back over somebody else\'s face comes last', () => {
  const lead: Vec3 = [3, 0, 2.5], places = new UsedPlaces(), two = { a: { p: lead, yaw: 0, activity: 'play-music' }, b: { p: [3.4, 0, 2.5], yaw: Math.PI, activity: 'play-music' } };
  const rated = (e: Vec3) => { const s: Spotted = { e, score: 0, share: 0 }; places.at(1, two, lead, () => true).rate(s, lead, 58, 16 / 9, [...lead, 3.4, 0, 2.5]); return s; };
  const over = rated([5.6, 1.55, 2.5]), beside = rated([3.2, 1.55, 0.4]); assert.ok(over.score < beside.score - 10, `${over.score}, ${beside.score}`);
  // (as one a Soul fills: with tries of its own, after all others had theirs, however low those are rated)
  assert.ok(over.share >= 1); assert.equal(beside.share, 0);
});

test('#10945: no place is taken where somebody stands', () => {
  const lead: Vec3 = [3, 0, 2.5], e: Vec3 = [5.2, 1.55, 2.9], score = (c: Vec3) => { const s: Spotted = { e, score: 0, share: 0 }, places = new UsedPlaces(); places.at(1, { a: { p: lead, yaw: 0, activity: 'idle' }, c: { p: c, yaw: 0, activity: 'idle' } }, lead, () => true); places.rate(s, lead, 58, 16 / 9, []); return s.score; };
  assert.ok(score([5.3, 0, 2.8]) < score([9, 0, 9]) - 2 * 50);
});

test('#10945: in a room somebody walks about in, they do not pass through the lens', async () => {
  let n = 3, least = 9; const rnd = () => (n = (n * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff;
  for (let k = 0; k < 20; k++) {
    const w = 4 + rnd() * 3, d = 4 + rnd() * 3, { stage, roots } = await stageIn(room(w, d), [], false), rest = Array.from({ length: 3 }, () => ({ p: [0.9 + rnd() * (w - 1.8), 0, 0.9 + rnd() * (d - 1.8)], yaw: rnd() * 6 }));
    let eye: Vec3 = [-4, 3, 9], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity;
    for (let i = 0; i < 90 * 30; i++) {
      const t = i / 30, lead = 'abcd'[Math.floor(t / 9) % 4], pair = Math.floor(t / 9) % 3 === 2, turn = t * 0.3;
      const entities = { a: { ...rest[0], activity: 'talk' }, b: { ...rest[1], activity: 'idle' }, c: { ...rest[2], activity: 'wave' }, d: { p: [w / 2 + (w / 2 - 1) * Math.cos(turn), 0, d / 2 + (d / 2 - 1) * Math.sin(turn)], yaw: turn + Math.PI / 2, activity: 'walk' } };
      const out = stage.shot({ key: `${pair ? 'scene' : 'soul'}:${lead}`, focus: lead, members: pair ? [lead, lead === 'a' ? 'b' : 'a'] : [lead] }, { id: lead, entities, nearby: entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) continue;
      eye = out.pose.eye; look = out.pose.look; if (out.pose.cut) cutAt = t;
      least = Math.min(least, Math.hypot(entities.d.p[0] - eye[0], entities.d.p[2] - eye[2]));
    }
  }
  assert.ok(least > 0.4, `${least.toFixed(2)} m from the lens`);
});

test('#10945: somebody who walks in the room counts though the scene stayed on holds only its own Souls', () => {
  const lead: Vec3 = [3, 0, 2.5], places = new UsedPlaces(), p = new RoomPlans(room(6, 5)), plan = p.of(p.map.roomAt(3, 1, 2.5))!, own = { a: { p: lead, yaw: 0, activity: 'play-music' } }, e: Vec3 = [1, 1.55, 2.3];
  const rated = (walker: Vec3) => { places.at(1, own, lead, () => true, { ...own, d: { p: walker, yaw: 0, activity: 'walk' } }); places.doors(plan); const s: Spotted = { e, score: 0, share: 0 }; places.rate(s, lead, 58, 16 / 9, []); return s.score; };
  assert.equal(rated([4, 0, 4]), 0, 'as without the rule'); assert.notEqual(rated([4, 0, 9]), 0, 'one who walks outside does not count');
});

test('#10945: a place tried in vain is not tried again before the others, until the one filmed is somewhere else', () => {
  const lead: Vec3 = [3, 0, 2.5], places = new UsedPlaces(), e: Vec3 = [5.4, 1.55, 4.4];
  const score = (now: number, at: Vec3) => { places.at(now, {}, at, () => false); const s: Spotted = { e, score: 0, share: 0 }; places.rate(s, at, 58, 16 / 9, []); return s.score; };
  const before = score(1, lead); places.missed(e);
  assert.ok(score(2, lead) < before - 2 * 50); assert.equal(score(3, [2, 0, 2.5]), before); assert.equal(score(2 + PLACES.long, lead), before);
});

test('the one who sat down by the camera is in the next picture too (#11164): both whole while both fit, the lead alone when the other has gone, and no jump then', async () => {
  // (the lead stays; the other walks in, sits down 1.45 m from the lens, and 11 s after the camera has left goes out along the wall)
  let both = 0, frames = 0, left = 0; const bad: string[] = [];
  // (at the scales the sequences ask, at a wide throughout, which keeps the planner's own aim, and at a close, whose lens and aim are the lead's alone)
  for (const scale of [null, 'W', 'C']) for (const facing of [-Math.PI / 2, 0, 0.8, Math.PI]) for (const side of [-1, 1]) {
    const { stage, roots } = await stageIn(room(10, 8), [], false), a = [5.3, 0, 4];
    if (scale) { const p = (stage as unknown as { programme: { next(...x: unknown[]): object } }).programme, next = p.next.bind(p); let last: object | null = null, own: object | null = null; p.next = (...x) => { const b = next(...x); if (b !== last) { last = b; own = 'kind' in b ? { ...b, scale } : b; } return own!; }; }
    stage.follow.world.nodeOf.set('sits', 'sits');
    let eye: Vec3 = [-4, 3, 9], look: Vec3 = [3, 1, 2.5], cutAt = -Infinity, b = [1, 0, 1.5], sat = false, moved = -1, was: { dir: number[]; fov: number } | null = null, next = false;
    for (let i = 0; i < 45 * 30; i++) {
      const t = i / 30;
      if (!sat && t > 8) { const to = Math.atan2(a[2] - eye[2], a[0] - eye[0]) + side * 22 * Math.PI / 180, q = [eye[0] + 1.45 * Math.cos(to), 0, eye[2] + 1.45 * Math.sin(to)]; if (q[0] > 0.4 && q[0] < 9.6 && q[2] > 0.4 && q[2] < 7.6) b = q; sat = true; }
      if (moved > 0 && t > moved + 11 && b[0] > -6) b = [b[0] - 1.3 / 30, 0, b[2]];
      const entities = { a: { p: a, yaw: facing, activity: 'idle' }, sits: { p: b, yaw: 0, activity: 'idle' } };
      const out = stage.shot({ key: 'soul:a', focus: 'a', members: ['a'] }, { id: 'a', entities, chunks: [], tick: i, dt: 1 / 30, step: 1 / 30, fov: 45, aspect: 16 / 9, roots }, eye, look, t, cutAt, () => true);
      if (!out || out === 'reject' || 'round' in out) { was = null; continue; }
      const p = out.pose, v = p.look.map((q, j) => q - p.eye[j]), L = Math.hypot(...v), dir = v.map((q) => q / L);
      if (p.cut) { if (moved > 0) next = true; else if (t > 8 && b[0] !== 1) { moved = t; left++; } cutAt = t; }
      if (moved > 0 && !next) {
        if (!p.cut && was) { const by = Math.acos(Math.min(1, dir[0] * was.dir[0] + dir[1] * was.dir[1] + dir[2] * was.dir[2])) * 180 / Math.PI; if (by > 3 || Math.abs(p.fov - was.fov) > 3) bad.push(`${scale ?? 'asked'}, facing ${facing.toFixed(1)} at ${t.toFixed(1)} s: ${by.toFixed(0)} degrees`); }
        // (the lens stands from cut to cut: both, whatever is asked meanwhile)
        if (t < moved + 5) { frames++; if (soulInView(p.eye, p.look, p.fov, 16 / 9, a) && soulInView(p.eye, p.look, p.fov, 16 / 9, b)) both++; }
      }
      was = { dir, fov: p.fov }; eye = p.eye; look = p.look;
    }
  }
  assert.ok(left >= 12 && frames > 900, `${left} places left, ${frames} frames`);
  assert.ok(both > 0.9 * frames, `both whole in ${both} of ${frames} frames`);
  assert.deepEqual(bad, []);
});

test('a thing moving to and fro before the camera: no more cuts than main makes, and no place taken again soon', () => {
  // (the last number: the cuts main made in this very scene, counted on 26 December 2026)
  for (const [walks, period, main] of [[false, 10, 2], [false, 6, 2], [true, 10, 7], [true, 15, 7]] as [boolean, number, number][]) {
    const box: Box = [0, 0, 0, 0, 1.95, 0], see = drawn([box]), stops: Vec3[] = [[3, 0, 2.5], [4.6, 0, 3.6], [1.6, 0, 3.4], [3.2, 0, 1.4]];
    const at = (t: number): Vec3[] => { if (!walks) return [stops[0]]; const k = Math.floor(t / 14), a = stops[k % 4], b = stops[(k + 1) % 4], u = Math.min(1, (t - k * 14) / 2.4); return [[a[0] + (b[0] - a[0]) * u, 0, a[2] + (b[2] - a[2]) * u]]; };
    const from: { t: number; eye: Vec3 }[] = [];
    let was: Vec3 | null = null;
    const frames = film(room(6, 5), see, at, 120, { facing: 0.4, each: (t, p) => {
      const u = Math.sin((2 * Math.PI * t) / period) * 1.4; box[0] = 4.1 - 0.4 * u - 0.3; box[3] = box[0] + 0.6; box[2] = 2.9 + 0.9 * u - 0.3; box[5] = box[2] + 0.6;
      if (p.cut && was) { const back = from.find((f) => t - f.t < 18 && Math.hypot(f.eye[0] - p.eye[0], f.eye[2] - p.eye[2]) < 0.5); assert.ok(!back, `back at ${p.eye} at ${t.toFixed(1)} s, left at ${back?.t.toFixed(1)} s`); from.push({ t, eye: was }); }
      was = p.eye;
    } });
    const c = cuts(frames);
    assert.ok(c.length <= main, `${walks ? 'walking' : 'at rest'}, ${period} s: ${c.length} cuts at ${c.map((x) => x.toFixed(1))}, main ${main}`);
  }
});

test('a camera the Soul comes too near to is moved: under a metre no longer than a few seconds', () => {
  const map = room(6, 5), at0 = film(map, drawn([]), () => [[3, 0, 2.5]], 2).at(-1)!.eye;
  // it walks up to the lens and stays there
  const d = Math.hypot(at0[0] - 3, at0[2] - 2.5), to: Vec3 = [at0[0] + ((3 - at0[0]) * 0.9) / d, 0, at0[2] + ((2.5 - at0[2]) * 0.9) / d];
  const at = (t: number): Vec3[] => { const u = Math.max(0, Math.min(1, (t - 5) / 2.5)); return [[3 + (to[0] - 3) * u, 0, 2.5 + (to[2] - 2.5) * u]]; };
  const near = film(map, drawn([]), at, 40).filter((f) => Math.hypot(f.eye[0] - at(f.t)[0][0], f.eye[2] - at(f.t)[0][2]) < 1).length / 30;
  assert.ok(near < 6, `${near.toFixed(1)} s nearer than a metre`);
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
    // (#10945: when a wide is asked and the Soul fills the picture from the place in hand, it is left for one not used lately; it was looked for before too, and the same one taken)
    assert.ok(after.length === 1 || (after.length === 2 && after[1] - after[0] > 30), `cuts at ${after}`);
  }
});

// (a guard: the group tracker is not changed, and this holds on main as well)
test('guard: a move round a group (the group tracker) is never made under a room\'s roof, and with the roof off keeps under the cap with the group in sight', async () => {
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
        assert.ok(r.pose.fov <= WIDEST, `${what}: ${r.pose.fov}`);
        assert.ok(see(e[0], e[1], e[2], at[0], 1.2, at[2]), `${what}: the group is hidden`);
      }
    }
  }
});

/** `n` who do something together in a room 8.8 by 7.8 (no hall: a hall is handed to the ordinary shots) with the middle open, all turned to (4.5, 4), filmed as one of them, for `seconds`. */
function together(see: ReturnType<typeof drawn>, seconds: number, o: { busy?: boolean; start?: Vec3; lead?: (t: number) => number; facing?: number; /** Then something else was shown, and it comes back to them. */ back?: number } = {}) {
  const map = room(8.8, 7.8), rooms = Object.assign(new Interior(map), { sides: new OtherSides() }), planner = new FollowPlanner(map, see, rooms), at: Vec3[] = [[5.3, 0, 4], [4, 0, 4.7], [4, 0, 3.3]], facing = at.map((p) => o.facing ?? Math.atan2(4 - p[2], 4.5 - p[0])), frames: (Pose & { t: number })[] = [];
  let view: View = { eye: o.start ?? [-12, 3, 8], look: [-6, 1, 3], fov: 45, aspect: 16 / 9 };
  for (let i = 0; i < seconds * 30; i++) {
    const t = i / 30; if (o.back && i === o.back * 30) { planner.reset(); view = { ...view, eye: [-12, 3, 8], look: [-6, 1, 3] }; }
    const k = o.lead?.(t) ?? 0, order = [k, ...[0, 1, 2].filter((x) => x !== k)], future = (p: Vec3) => { const f: number[] = []; for (let s = 0.1; s <= 1 + 1e-9; s += 0.1) f.push(s, ...p); return f; };
    const input: SubjectIn = { kind: 'soul', members: [{ id: 'abc'[k], p: at[k], future: future(at[k]), facing: facing[k] }], others: order.slice(1).map((x) => at[x]), direct: true,
      scene: { id: 'group:1', line: null, at: [4.5, 4], faces: order.flatMap((x) => [at[x][0], at[x][2], facing[x], 1]) }, first: { p: at[k], share: 0.4, ...(o.busy === false ? {} : { busy: true }) } } as SubjectIn;
    const pose = planner.update(t, 1 / 30, input, view); frames.push({ ...pose, t }); view = { ...view, eye: pose.eye, look: pose.look };
  }
  return { frames, at, facing, plans: planner };
}
const side = (e: Vec3, f: Vec3) => { const a = Math.atan2(e[2] - 4, e[0] - 4.5) - Math.atan2(f[2] - 4, f[0] - 4.5); return Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) * 180 / Math.PI; };

test('several who do something together in a room are shown from another side after about 20 s, by a cut; the lens and place stand in between (#10945)', () => {
  const { frames } = together(drawn([]), 75), c = cuts(frames).filter((t) => t > 1), gaps = c.map((t, i) => t - (c[i - 1] ?? 0));
  assert.ok(c.length >= 2 && c.length <= 4, `cuts at ${c}`); assert.ok(gaps.every((g) => g >= 18 && g <= 26), `${gaps}`);
  for (const t of c) { const k = frames.findIndex((f) => f.t === t); assert.ok(side(frames[k].eye, frames[k - 1].eye) >= 55, `${t}: ${side(frames[k].eye, frames[k - 1].eye)}`); }
  for (let k = 40; k < frames.length; k++) if (!frames[k].cut) assert.ok(Math.hypot(...[0, 1, 2].map((x) => frames[k].eye[x] - frames[k - 1].eye[x])) < 0.02 && frames[k].shot.startsWith('room'), `${frames[k].t}`);
});
test('guard: who only stand about together keep their one place, as before', () => {
  assert.deepEqual(cuts(together(drawn([]), 60, { busy: false }).frames).filter((t) => t > 1), []);
});
test('where every place has a thing near the lens beside the Soul, the side with the least of it is taken once, and kept (#10945)', () => {
  // (from anywhere a thing hides the ground from 8 degrees beside the Soul on; from the half of the room above z 4 less of it)
  const see = (ax: number, ay: number, az: number, bx: number, by: number, bz: number) => { const a = Math.atan2(bz - az, bx - ax) - Math.atan2(4 - az, 5.3 - ax), d = Math.atan2(Math.sin(a), Math.cos(a)) * 180 / Math.PI; return Math.hypot(bx - ax, bz - az) < 1 || d < 8 || d > (az > 4 ? 22 : 35); };
  const { frames } = together(see, 60), c = cuts(frames).filter((t) => t > 1), before = frames[60].eye, after = frames.at(-1)!.eye;
  assert.ok(before[2] < 4 && after[2] > 4, `${before} to ${after}`); assert.ok(c.length === 1 && c[0] >= 8 && c[0] <= 15, `cuts at ${c}`);
});
test('where every place counts as covered by a little thing, the camera does not go to and fro: one side after 8 s, the next ones 18 s apart or more (#10945)', () => {
  const see = (ax: number, ay: number, az: number, bx: number, by: number, bz: number) => { const flat = Math.hypot(bx - ax, bz - az), a = Math.atan2(bz - az, bx - ax) - Math.atan2(4 - az, 5.3 - ax), d = Math.atan2(Math.sin(a), Math.cos(a)) * 180 / Math.PI; return flat < 1 || d < 8 || d > 24 || Math.atan2(by - ay, flat) * 180 / Math.PI > 2; };
  const c = cuts(together(see, 90).frames).filter((t) => t > 1), gaps = c.slice(1).map((t, i) => t - c[i]); assert.ok(c.length >= 2 && c[0] >= 8 && gaps.every((g) => g >= 18), `cuts at ${c}`);
});
test('who is shown again after something else is shown from another side as soon as the first time (#10945)', () => {
  const see = (ax: number, ay: number, az: number, bx: number, by: number, bz: number) => { const flat = Math.hypot(bx - ax, bz - az), a = Math.atan2(bz - az, bx - ax) - Math.atan2(4 - az, 5.3 - ax), d = Math.atan2(Math.sin(a), Math.cos(a)) * 180 / Math.PI; return flat < 1 || d < 8 || d > 24 || Math.atan2(by - ay, flat) * 180 / Math.PI > 2; };
  const c = cuts(together(see, 30, { back: 12 }).frames).filter((t) => t > 1); assert.ok(c[0] >= 8 && c[0] < 12 && c.some((t) => t >= 20 && t <= 22), `cuts at ${c}`);
});
test('a big thing past the middle of the way, beside them, counts too: that side is left sooner (#10945)', () => {
  const e = together(drawn([]), 2).frames.at(-1)!.eye, to = Math.atan2(4 - e[2], 5.3 - e[0]), d = Math.hypot(5.3 - e[0], 4 - e[2]), x = e[0] + Math.cos(to + 0.3) * d * 0.68, z = e[2] + Math.sin(to + 0.3) * d * 0.68;
  const c = cuts(together(drawn([[x - 0.3, 0, z - 0.3, x + 0.3, 1.9, z + 0.3]]), 30).frames).filter((t) => t > 1); assert.ok(c[0] >= 8 && c[0] <= 13, `cuts at ${c}`);
});
test('in a room full of things farther off, where every side has some, the group is shown from other sides all the same (#10945)', () => {
  const [x, z] = [4.4, 4], full = drawn(Array.from({ length: 10 }, (_, k): Box => { const a = (k + 0.5) * Math.PI / 5, px = x + Math.cos(a) * 1.75, pz = z + Math.sin(a) * 1.75; return [px - 0.14, 0, pz - 0.14, px + 0.14, 2, pz + 0.14]; }));
  const c = cuts(together(full, 90).frames).filter((t) => t > 1); assert.ok(c.length >= 4 && [...c, 90].every((x, i) => x - (c[i - 1] ?? 0) <= 26), `cuts at ${c}`);
});
test('a place in clear sight is not left for one that counts as covered (#10945)', () => {
  // (only from the corner the camera starts in is nothing in the way)
  let free: Vec3 = [0, 0, 0];
  const see = (ax: number, ay: number, az: number, bx: number, by: number, bz: number) => { const flat = Math.hypot(bx - ax, bz - az), a = Math.atan2(bz - az, bx - ax) - Math.atan2(4 - az, 5.3 - ax), d = Math.atan2(Math.sin(a), Math.cos(a)) * 180 / Math.PI; return Math.hypot(ax - free[0], az - free[2]) < 1.5 || flat < 1 || d < 8 || d > 24 || Math.atan2(by - ay, flat) * 180 / Math.PI > 2; };
  free = together(drawn([]), 4).frames.at(-1)!.eye;
  const { frames } = together(see, 90), c = cuts(frames).filter((t) => t > 1); assert.ok(Math.hypot(frames[60].eye[0] - free[0], frames[60].eye[2] - free[2]) < 1.5); assert.deepEqual(c, [], `cuts at ${c}`);
});
test('of two other sides the one from which the others are not hidden is taken (#10945)', () => {
  const two: Vec3[] = [[4, 0, 4.7], [4, 0, 3.1]], lead: Vec3 = [4.6, 0, 3.9];
  const place = (north: boolean) => { // (a board before each of the two others, toward one of the two corners in front of them)
    const see = drawn(two.map(([x, , z]): Box => { const a = Math.atan2((north ? 7 : 0.8) - z, 8 - x), bx = x + Math.cos(a) * 0.6, bz = z + Math.sin(a) * 0.6; return [bx - 0.15, 1.2, bz - 0.15, bx + 0.15, 1.9, bz + 0.15]; }));
    const p = new RoomPlans(room(8.8, 7.8)), out: { best: Vantage | null } = { best: null }; p.look = see; p.most = Infinity;
    const sides = new OtherSides(), due = () => sides.due(p, p.of(1)!, { bodies: [lead], avoid: [], aspect: 16 / 9, stood: 30, faces: [lead, ...two].flatMap(([x, , z]) => [x, z, 0, 1]) }, [0.7, 1.55, 3.9], 0.32, false, true, 30);
    for (let k = 0; k < 2; k++) { assert.equal(due(), null); p.spent = 0; } // (first it measures what stands before the lens now, and how much of it near)
    for (const _ of p.bodyView(1, [lead], null, 0, [], two.flat(), out, null, null, 16 / 9, due())) { /* all in one go */ }
    const e = out.best!.shot.anchor!; return { z: e[2], heads: two.filter(([x, , z]) => see(e[0], e[1], e[2], x, 1.5, z)).length };
  };
  const a = place(true), b = place(false); assert.deepEqual([a.heads, b.heads], [2, 2], JSON.stringify([a, b]));
});
test('a loudspeaker over a part of the picture: another side is taken sooner, one with less before it; where every other side has more, the camera stays (#10945)', () => {
  const free = together(drawn([]), 2).frames.at(-1)!, e = free.eye, to = Math.atan2(4 - e[2], 5.3 - e[0]), put = (r: number, turn: number): Box => { const x = e[0] + Math.cos(to + turn) * r, z = e[2] + Math.sin(to + turn) * r; return [x - 0.2, 0, z - 0.2, x + 0.2, 2.2, z + 0.2]; };
  const see = drawn([put(1.2, 0.5)]), { frames } = together(see, 40), c = cuts(frames).filter((t) => t > 1);
  const p = new RoomPlans(room(8.8, 7.8)); p.look = see; p.most = Infinity; const plan = p.of(1)!, much = (x: Pose) => before(p, plan, x.eye, [5.3, 0, 4], x.fov, 16 / 9), first = frames[60];
  assert.ok(much(first) > OTHER.much, `${much(first)} at ${first.eye}`); assert.ok(c[0] >= 8 && c[0] <= 13, `${c}`); assert.ok(much(frames.at(-1)!) <= OTHER.much, `${much(frames.at(-1)!)}`);
  const all = drawn(Array.from({ length: 12 }, (_, k): Box => { const x = 5.3 + Math.cos(k * Math.PI / 6) * 1.35, z = 4 + Math.sin(k * Math.PI / 6) * 1.35; return [x - 0.12, 0, z - 0.12, x + 0.12, 2.2, z + 0.12]; }));
  assert.ok(cuts(together(all, 45).frames).filter((t) => t > 1).length <= 2);
});
