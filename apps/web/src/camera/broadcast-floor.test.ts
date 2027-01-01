// #10938: the page's stage over a card game that was played (its seats and its turns as a closed world recorded them): when the turn passes the
// picture follows, by a cut, and not at each of several quick turns. Before, the floor asked for the next face, the planner let the wish lapse
// (a cut 7 s after another, or a third in a minute), and one face stood while the turns passed on.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { SpaceMap } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import type { MapNode } from './space-map/inputs.ts';
import type { Vec3 } from './planner/subject.ts';
import type { ActivityFloor } from './world-facts.ts';
import { FLOOR } from './floor-shots.ts';
import { FACE, hidden, type FaceBody } from './floor-face.ts';
import { loadIndoors } from './interior-load.ts';

await loadIndoors();
const g = globalThis as unknown as Record<string, unknown>;
g.Worker ??= class { addEventListener() {} postMessage() {} terminate() {} };
g.location ??= { search: '', pathname: '/w/test/', href: 'http://127.0.0.1/w/test/' };
g.window ??= globalThis;
const { BroadcastStage, sequences } = await import('./broadcast-page.ts');

/** The seats (m) and which way each faces. */
const SEATS: Record<string, { p: Vec3; yaw: number }> = { v2_n_0: { p: [0, 0, 2.38], yaw: Math.PI / 2 }, v2_n_2: { p: [.62, 0, 3], yaw: Math.PI }, v2_n_4: { p: [0, 0, 3.62], yaw: -Math.PI / 2 }, v2_n_6: { p: [-.62, 0, 3], yaw: 0 } };
/** Whose turn it was, from when (s), and the end of it. */
const TURNS: [number, string][] = [[0, 'v2_n_0'], [2.5, 'v2_n_2'], [5.5, 'v2_n_4'], [9.5, 'v2_n_6'], [13.5, 'v2_n_0']], END = 16.5;
/** The world's id of a body the page draws. */
const node = (id: string) => id.slice(3).replace('_', '.');
/** How far the face of `id` is turned from the camera (degrees). */
const off = (eye: Vec3, id: string) => { const s = SEATS[id]!, a = Math.atan2(eye[2] - s.p[2], eye[0] - s.p[0]) - s.yaw; return Math.abs(Math.atan2(Math.sin(a), Math.cos(a))) * 180 / Math.PI; };
type Shot = { t: number; lead: string; whole: boolean };
const bodies: FaceBody[] = Object.entries(SEATS).map(([id, s]) => ({ id, p: s.p, yaw: s.yaw, sits: true }));

/** The game played again and again, each turn `slow` times as long, for `seconds`: the pictures, and whose turn it is at `t`. */
async function film(seed: number, slow: number, seconds: number): Promise<{ shots: Shot[]; turn: (t: number) => string; since: (t: number) => number }> {
  const at = (t: number) => { const u = (t / slow) % END, i = TURNS.filter((x) => x[0] <= u).length - 1; return { who: TURNS[i]![1], since: (u - TURNS[i]![0]) * slow }; };
  const stage = new BroadcastStage(seed, await sequences(seed)), map = new SpaceMap(), fps = 20, ids = Object.keys(SEATS);
  map.apply(new SpaceWorkerState().receive({ t: 'snapshot', s: { nodes: [{ id: 'world', kind: 'souls:world', parent: null, slot: null, pos: [0, 0, 0], rot: [2 ** 30, 0, 0, 0] } as MapNode], removed: [] } })!);
  assert.deepEqual(stage.floors({}, new Map(), 0), [], 'nothing is asked of the part that is not there'); await stage.floorPart();
  stage.follow.world.space.map.apply({ tiles: [...map.tiles.values()], gone: [], rooms: map.rooms });
  for (const id of ids) stage.follow.world.nodeOf.set(id, node(id));
  const facts = stage.follow.world.facts; let who = 'v2_n_0';
  facts.withFloor = () => ['table'];
  facts.floor = (id) => (id === 'table' ? { holders: [node(who)], all: [], kept: true, started: true, signs: [], members: ids.map((id) => ({ body: node(id), role: 'player' })) } satisfies ActivityFloor : null);
  const entities = Object.fromEntries(ids.map((id) => [id, { p: SEATS[id]!.p, yaw: SEATS[id]!.yaw, activity: 'sit' }])), shots: Shot[] = [];
  let eye: Vec3 = [-4.9, 2.1, 7.3], look: Vec3 = [0, 1.4, 2.4], shown = 45, cutAt = -Infinity, beat: unknown = null, set: import('./planner/planner.ts').Pose | null = null;
  for (let i = 0; i < seconds * fps; i++) {
    const t = i / fps; who = at(t).who;
    const on = stage.floors(entities, new Map(), t)[0]!;
    const out = stage.shot({ key: 'floor:table', focus: on.focus, members: on.members, tier: 1 }, { id: on.focus, entities, chunks: [], tick: t * 20, dt: 1 / fps, step: 1 / fps, fov: 45, shown, aspect: 16 / 9, roots: [] }, eye, look, t, cutAt, () => true);
    assert.ok(out && out !== 'reject' && !('round' in out), `a picture at ${t} s`);
    const whole = 'on' in out.beat && out.beat.on === 'group', cut = out.sign ? out.beat !== beat : out.pose.cut; beat = out.beat;
    // (as WorldBroadcast does: a place of its own, for the whole shot; here nothing is drawn that hides anybody)
    if (out.sign && cut) { const q = stage.signPose(out.sign, 16 / 9, [], () => true, () => Infinity); assert.ok(q, `a place at ${t} s`); set = { ...out.pose, ...q }; }
    const pose = out.sign ? set! : out.pose;
    if (!shots.length || cut) {
      assert.ok(out.sign, 'four round a table are filmed from near');
      if (!whole) { assert.ok(off(pose.eye, out.lead) <= 60, `seed ${seed}, ${t} s: ${out.lead} from ${off(pose.eye, out.lead)} degrees off its face`); assert.ok(!hidden(pose.eye, bodies.find((b) => b.id === out.lead)!, bodies), 'no head before the face'); assert.ok(Math.hypot(pose.eye[0] - SEATS[out.lead]!.p[0], pose.eye[2] - SEATS[out.lead]!.p[2]) <= Math.max(...FACE.far) + .01); }
      shots.push({ t, lead: out.lead, whole }); cutAt = t;
    }
    // (a turn that passes while all are in the picture changes its lead, not the picture)
    else if (!whole) assert.equal(out.lead, shots.at(-1)!.lead, `seed ${seed}, ${t} s: another is meant, and no cut shows them`);
    eye = pose.eye; look = pose.look; shown = pose.fov;
  }
  return { shots, turn: (t) => at(t).who, since: (t) => at(t).since };
}

for (const seed of [1, 2, 3]) {
  test(`the game as it was played, turns of 3 to 4 s, seed ${seed}: calm, mostly the whole, and now and then the face of whoever has the turn`, async () => {
    const { shots, turn } = await film(seed, 1, 120), faces = shots.filter((s) => !s.whole);
    assert.ok(shots.slice(1).every((s, i) => s.t - shots[i]!.t >= FLOOR.cut), JSON.stringify(shots));
    assert.ok(faces.length >= 3 && shots.length <= 13, JSON.stringify(shots));
    for (const f of faces) assert.equal(f.lead, turn(f.t), `the face at ${f.t} s`);
    assert.ok(new Set(faces.map((f) => f.lead)).size > 1, 'not always the same face');
  });
  test(`the same game with turns of 15 to 24 s, seed ${seed}: the picture follows each, and goes back to the whole`, async () => {
    const { shots, turn, since } = await film(seed, 6, 200);
    assert.ok(shots.slice(1).every((s, i) => s.t - shots[i]!.t >= FLOOR.cut), JSON.stringify(shots));
    for (let t = 20; t < 200; t += .5) { const s = shots.filter((x) => x.t <= t).pop()!; if (!s.whole && since(t) > FLOOR.cut + 1) assert.equal(s.lead, turn(t), `who is seen at ${t} s: ${JSON.stringify(shots)}`); }
    assert.ok(new Set(shots.filter((s) => !s.whole).map((s) => s.lead)).size === 4, 'each of the four');
    const wholes = shots.filter((s) => s.whole); assert.ok(wholes.length >= 3, `the whole now and then: ${JSON.stringify(shots)}`);
  });
}
