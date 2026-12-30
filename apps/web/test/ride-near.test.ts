// Offline: node --test apps/web/test/ride-near.test.ts. A small ride's camera (camera/ride-near.ts) in streets of plain boxes.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WorldRenderedVisibility } from '../src/WorldRenderedVisibility.ts';
import { WorldBroadcast, riderPose, ridingCarrier } from '../src/WorldBroadcast.ts';
import { drawnSize, tryPlace, NEAR, nearBy, nearPose, nearShot, rideNear, wayOf, type Checks, type NearRide } from '../src/camera/ride-near.ts';

const box = (x: number, z: number, w: number, d: number, h = 6) => { const m = new THREE.Mesh(new THREE.BoxGeometry(w, h, d), new THREE.MeshBasicMaterial()); m.position.set(x, h / 2, z); return m; };
const scene = (...of: THREE.Object3D[]) => { const g = new THREE.Group(); g.add(...of); g.updateMatrixWorld(true); return g; };
const thing = (id: string, at: number[], size: number[]) => { const g = new THREE.Group(), m = new THREE.Mesh(new THREE.BoxGeometry(...size), new THREE.MeshBasicMaterial()); m.position.y = size[1] / 2; g.add(m); g.position.fromArray(at); g.userData.entity = id; return g; };
const checks = (v: WorldRenderedVisibility): Checks => ({ clear: (p, m) => v.clear(p, m), reach: (a, b) => v.reach(a, b), sees: (a, b) => v.seen({ position: [a[0], a[1], a[2]], target: [b[0], b[1], b[2]], fov: 45 }, ['x'], { x: { p: [b[0], b[1], b[2]], points: [[b[0], b[1], b[2]]] } } as never) === 1 });
const BIKE = { long: 1.75, half: .28 }, dist = (a: readonly number[], b: readonly number[]) => Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]);

/** Rides `path` (m along it → place) at 4 m/s in `root`; the page knows its next second. */
function ride(root: THREE.Object3D, path: (m: number) => number[], seconds: number, staying = false) {
  const v = new WorldRenderedVisibility(); v.prepare([root]);
  let r: NearRide | null = null, last: { eye: number[]; off: number[] } | null = null, through = 0, inside = 0, moved = 0;
  const cuts: number[] = [], hidden: number[] = [], fars: number[] = [];
  for (let t = 0; t < seconds; t += 1 / 30) {
    const p = path(t * 4), future: number[] = []; for (let s = .1; s <= 1; s += .1) future.push(s, ...path((t + s) * 4));
    r = rideNear(r, BIKE, wayOf(p, p, future), 0, t, t, staying, 0, checks(v), true);
    const eye = nearShot(r, p).position, head = [p[0], 1.6, p[2]], off = eye.map((x, k) => x - p[k]);
    if (r.cut) cuts.push(t); else if (last) { moved = Math.max(moved, dist(off, last.off)); if (v.reach(last.eye, eye) !== Infinity) through++; }
    if (v.reach(eye, head) < dist(eye, head) - .6) hidden.push(t); if (!v.clear(eye, .15)) inside++; fars.push(Math.hypot(off[0], off[2])); last = { eye, off };
  }
  return { cuts, hidden, through, inside, moved, near: Math.min(...fars) };
}

test('how far off a ride is filmed follows from its size as drawn: near a bicycle, as ever by a balloon and where no size is known', () => {
  assert.equal(nearBy(BIKE), NEAR.least);
  const boat = nearBy({ long: 5.2, half: 1 })!; assert.ok(boat > 7 && boat < 10, `${boat} m from a boat`);
  assert.equal(nearBy({ long: 12.9, half: 4 }), null); assert.equal(nearBy(null), null);
});
test('the size is that of the thing drawn there, not of what stands beside it', () => {
  const root = scene(box(0, 8, 30, 6), thing('bike', [1, 0, 0], [.5, 1.1, 1.75]), thing('rack', [1.4, 0, .2], [3, 1, 1])), s = drawnSize([root], [1.1, 0, 0])!;
  assert.ok(Math.abs(s.long - 1.75) < 1e-6 && Math.abs(s.half - .25) < 1e-6, JSON.stringify(s));
  assert.equal(drawnSize([root], [20, 0, 0]), null);
});
test('a ride through a narrow street: the rider is seen all the way, the camera never meets a house, and a shot keeps its place', () => {
  const houses = [-1, 1].flatMap((s) => Array.from({ length: 8 }, (_, i) => box(i * 13, s * 6, 11, 6)));
  const got = ride(scene(...houses), (m) => [m - 5, 0, 0], 22);
  assert.deepEqual([got.through, got.inside, got.hidden.length], [0, 0, 0]); assert.ok(got.moved < 1e-6, `it moved ${got.moved} m beside its rider within a shot`);
  assert.ok(got.cuts.length <= 2, `cuts at ${got.cuts}`);
});
test('round the corner of a house: at most one cut in 4 s, the rider hidden for less than a second', () => {
  const corner = (m: number) => m < 30 ? [m, 0, 0] : [30, 0, m - 30], got = ride(scene(box(15, 6, 26, 8), box(15, -7, 40, 6), box(38, 15, 6, 40)), corner, 14);
  assert.deepEqual([got.through, got.inside], [0, 0]); assert.ok(got.hidden.length / 30 < 1, `hidden ${got.hidden.length / 30} s`);
  for (let i = 1; i < got.cuts.length; i++) assert.ok(got.cuts[i] - got.cuts[i - 1] >= NEAR.cut, `cuts at ${got.cuts}`);
});
test('where walls leave no room it stands nearer, before the wall', () => {
  const walls = scene(box(0, 4.5, 40, 1), box(0, -4.5, 40, 1), box(5, 0, 1, 10), box(-5, 0, 1, 10)), got = ride(walls, () => [0, 0, 0], 3);
  assert.deepEqual([got.through, got.inside, got.hidden.length], [0, 0, 0]); assert.ok(got.near < 5 && got.near >= NEAR.tight, `${got.near} m`);
});
test('a post that passes before the rider ends no shot, a wall does', () => {
  const way = wayOf([0, 0, 0], [0, 0, 0], Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, (i + 1) * .4, 0, 0]).flat()), place = { azimuth: Math.PI / 2, far: 6 };
  const see = (...of: THREE.Object3D[]) => { const v = new WorldRenderedVisibility(); v.prepare([scene(...of)]); return tryPlace(way, BIKE, place, checks(v), 100, NEAR.ahead).ends; };
  assert.equal(see(box(3.2, 3, .2, .2)), null); assert.equal(see(box(8, 3, 6, 1))?.wall, false);
  const at = see(box(8, 6, 6, 1)); assert.ok(at?.wall && at.at > 100.5, 'its own way meets the house');
});
test('no shot begins where a thin post is about to pass before the rider, though no look ahead falls on it; without another place it does', () => {
  const p = [0, 0, 0], way = wayOf(p, p, Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, (i + 1) * .4, 0, 0]).flat());
  const first = (...of: THREE.Object3D[]) => { const v = new WorldRenderedVisibility(); v.prepare([scene(...of)]); return rideNear(null, BIKE, way, 0, 0, 0, false, 0, checks(v), true).place!.azimuth; };
  const free = first(box(0, 40, 1, 1)), eye = nearPose(p, BIKE, { azimuth: free, far: 6 }).position;
  // (half way between the camera and the rider, where they are after a second)
  const post = box(eye[0] / 2 + 4.2, eye[2] / 2, .12, .12), v = new WorldRenderedVisibility(); v.prepare([scene(post)]);
  assert.equal(tryPlace(way, BIKE, { azimuth: free, far: 6 }, checks(v), 0, NEAR.ahead).posts.length, 0, 'the look ahead misses it');
  assert.ok(Math.abs(first(post) - free) > .2, `${first(post)}, ${free}`);
});
test('its first place is looked for one direction a picture, for a third of a second at most, and what is on screen stands meanwhile', () => {
  const v = new WorldRenderedVisibility(), root = scene(...Array.from({ length: 12 }, (_, i) => box(i * 3 - 6, i % 2 ? 3.2 : -3.4, 1.2, .4)), thing('ride', [0, 0, 0], [.5, 1.1, 1.75]));
  const at = (t: number) => [t * 4, 0, 0], ahead = (t: number) => Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, ...at(t + (i + 1) / 10)]).flat();
  v.prepare([root]); let before = v.work; rideNear(null, BIKE, wayOf(at(0), at(0), ahead(0)), 0, 0, 0, false, 0, checks(v), true); const whole = v.work - before;
  const cam = new WorldBroadcast() as unknown as { onScreen: unknown; riderShot(c: { p: number[]; yaw: number }, rider: number[], now: number, step: number, roots: THREE.Object3D[], clock: number, future: () => number[]): { position: number[] } | null; rendered: WorldRenderedVisibility };
  cam.onScreen = {}; let most = 0, took: number | null = null;
  for (let i = 0; i < 40 && took === null; i++) { const t = i / 30; before = cam.rendered.work; if (cam.riderShot({ p: at(t), yaw: 0 }, at(t), 10 + t, 1 / 30, [root], 10 + t, () => ahead(t))) took = t; most = Math.max(most, cam.rendered.work - before); }
  assert.ok(took !== null && took > 0 && took <= NEAR.first + .1, `after ${took} s`); assert.ok(most < whole / 2, `${most} of ${whole} on one picture`);
});
test('while the viewer stays, a long ride is shown from another side after its time', () => {
  const got = ride(scene(box(0, 60, 4, 4)), () => [0, 0, 0], NEAR.anew + 4, true); assert.equal(got.cuts.length, 1); assert.ok(got.cuts[0] >= NEAR.anew);
});
test('#12194: a talk aboard is filmed from one side for 15 s at the most, the first side and every next one shows a face; with no other such side it is over', () => {
  // a boat goes straight on at .3 m a second, or lies there; who talks looks aft, or two look at each other
  const talk = (speed: number, faces: number[] | undefined, free: (a: number) => boolean, secs = 50) => { let r: NearRide | null = null, over = Infinity; const sides: { t: number; a: number }[] = [];
    for (let i = 0; i < secs * 30 && over === Infinity; i++) { const t = i / 30, p = [speed * t, 0, 0], future = Array.from({ length: 10 }, (_, k) => [(k + 1) / 10, p[0] + speed * (k + 1) / 10, 0, 0]).flat();
      const open = (q: readonly number[]) => Math.hypot(q[0] - p[0], q[2]) < 2 || free(Math.atan2(q[2], q[0] - p[0])), see: Checks = { clear: open, sees: (a, b) => open(a) && open(b), reach: (a, b) => open(a) && open(b) ? Infinity : 0 };
      r = rideNear(r, { long: 3, half: .6 }, wayOf(p, p, speed ? future : []), 0, t, t, false, 0, see, !i, faces);
      if (r.over) over = t; if (!i || r.cut) { const eye = nearShot(r, p).position; sides.push({ t, a: Math.atan2(eye[2], eye[0] - p[0]) }); } }
    return { sides, over }; };
  const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
  for (const speed of [0, .3]) for (const faces of [[Math.PI], [0, Math.PI], [1]]) { const { sides, over } = talk(speed, faces, () => true); assert.equal(over, Infinity, `${speed} ${faces} ${JSON.stringify(sides)}`); assert.equal(sides.length, 4, `${speed} ${faces}`);
    sides.forEach(({ t, a }, i) => { assert.ok(faces.some((f) => apart(a, f) < NEAR.face), `no face at ${t}`); if (i) { const for_ = t - sides[i - 1].t; assert.ok(for_ >= NEAR.talk && for_ < NEAR.talk + 1, `${for_} s`); assert.ok(apart(a, sides[i - 1].a) > 1); } }); }
  // (land on every side but one: over to somebody else, soon after its time)
  const shut = talk(0, [Math.PI], (a) => apart(a, 2.4) < .5); assert.equal(shut.sides.length, 1); assert.ok(shut.over >= NEAR.talk && shut.over < NEAR.talk + 1.5, `${shut.over}`);
  // (one alone in it: as ever, from one side)
  assert.equal(talk(0, undefined, () => true).sides.length, 1);
});
test('Broadcast: a balloon keeps its shot from far off, a bicycle has the near one', () => {
  for (const [size, near] of [[[8, 12.9, 8], false], [[.5, 1.1, 1.75], true]] as const) {
    const cam = new WorldBroadcast() as unknown as { riderShot(c: { p: number[]; yaw: number }, rider: number[], now: number, step: number, roots: THREE.Object3D[], clock: number, future: () => number[]): { position: number[] }; rendered: WorldRenderedVisibility };
    // (nothing hides anything: the thing itself is glass)
    const root = scene(thing('ride', [0, 0, 0], [...size])); root.traverse((o) => { o.userData.cameraTransparent = true; });
    const pose = cam.riderShot({ p: [0, 0, 0], yaw: 0 }, [0, 0, 0], 10, .03, [root], 10, () => []);
    if (near) assert.ok(Math.abs(Math.hypot(pose.position[0], pose.position[2]) - NEAR.least) < 1e-6); else assert.deepEqual(pose, riderPose({ p: [0, 0, 0], yaw: 0 }, Math.PI / 2));
  }
});
/** Broadcast's ride shot of a bicycle, 30 pictures a second: where it is at a moment, when a picture is missed, what is drawn. A thing is drawn a picture behind, as the page does. */
function shown(at: (t: number) => number[], seconds: number, root: THREE.Group, bike: THREE.Object3D, missed: (t: number) => boolean = () => false, then: (t: number, eye?: number[]) => void = () => {}) {
  const cam = new WorldBroadcast() as unknown as { onScreen: { position: number[] } | null; ride: { cut?: boolean } | null; riderShot(c: { p: number[]; yaw: number; id: string }, rider: number[], now: number, step: number, roots: THREE.Object3D[], clock: number, future: () => number[]): { position: number[] } | null };
  const v = new WorldRenderedVisibility(), rows: { t: number; off: number; hid: boolean; cut: boolean }[] = []; bike.traverse((o) => { o.userData.cameraTransparent = true; });
  for (let i = 0; i < seconds * 30; i++) { const t = i / 30, p = at(t); if (missed(t)) continue; then(t, cam.onScreen?.position); root.updateMatrixWorld(true);
    const pose = cam.riderShot({ p, yaw: 0, id: 'ride' }, p, 10 + t, 1 / 30, [root], 10 + t, () => Array.from({ length: 10 }, (_, k) => [(k + 1) / 10, ...at(t + (k + 1) / 10)]).flat()), eye = (pose ?? cam.onScreen!).position, head = [p[0], 1.6, p[2]];
    if (i % 5 === 0) v.prepare([root]); rows.push({ t, off: Math.hypot(eye[0] - p[0], eye[2] - p[2]), hid: v.reach(eye, head) < dist(eye, head) - .6, cut: !!pose && !!cam.ride?.cut }); cam.onScreen = { position: eye }; bike.position.fromArray(p); }
  return rows;
}
test('the page stands still for a second, or draws the ride late: it is filmed from near all the same', () => {
  const bike = () => thing('ride', [0, 0, 0], [.5, 1.1, 1.75]), at = (t: number) => [t * 4, 0, 0];
  const one = bike(), gap = shown(at, 9, scene(one), one, (t) => t > 3 && t < 4); assert.ok(gap.filter((r) => r.t > 4.5).every((r) => r.off < 7), `${gap.at(-1)!.off} m off`); assert.ok(gap.every((r) => !r.cut), 'the place is as good as before');
  const late = bike(), root = scene(box(0, 90, 1, 1)), rows = shown(at, 9, root, late, undefined, (t) => { if (t >= .5 && !late.parent) root.add(late); });
  assert.ok(rows.filter((r) => r.t < NEAR.cut).every((r) => r.off > 9)); assert.ok(rows.filter((r) => r.t > NEAR.cut + 1).every((r) => r.off < 7), `${rows.at(-1)!.off} m off`); assert.equal(rows.filter((r) => r.cut).length, 1);
});
test('something comes to stand before a ride that stands: the rider is hidden for about a second', () => {
  const cart = box(0, 0, 2, 2, 2.5), bike = thing('ride', [0, 0, 0], [.5, 1.1, 1.75]), root = scene(bike);
  const all = shown(() => [0, 0, 0], 16, root, bike, undefined, (t, eye) => { if (t >= 7 && !cart.parent) { root.add(cart); cart.position.set(eye![0]! / 2, 1.25, eye![2]! / 2); } }), hid = all.filter((r) => r.hid).length / 30;
  assert.ok(hid > .1 && hid < 1.6, `hidden ${hid} s`); assert.equal(all.filter((r) => r.cut).length, 1);
});

/** The same ride on open ground or in `root`, `stands` s before it goes along `path`: what the camera sees of the rider's face. */
function seen(root: THREE.Object3D, path: (m: number) => number[], stands: number, seconds: number) {
  const v = new WorldRenderedVisibility(); v.prepare([root]); let r: NearRide | null = null, before: number[] | null = null; const cuts: number[] = [], rows: { t: number; off: number; still: boolean }[] = [], at = (t: number) => path(Math.max(0, t - stands) * 4);
  for (let t = 0; t < seconds; t += 1 / 30) {
    const p = at(t), a = at(Math.max(t, stands)), b = at(Math.max(t, stands) + .1), future: number[] = []; for (let s = .1; s <= 1; s += .1) future.push(s, ...at(t + s));
    r = rideNear(r, BIKE, wayOf(p, p, future), -Math.PI / 2 + Math.atan2(b[2] - a[2], b[0] - a[0]), t, t, false, 0, checks(v), true); if (r.cut) cuts.push(t);
    const eye = nearShot(r, p).position, d = Math.atan2(eye[2] - p[2], eye[0] - p[0]) - Math.atan2(b[2] - a[2], b[0] - a[0]);
    rows.push({ t, off: Math.abs(Math.atan2(Math.sin(d), Math.cos(d))), still: !!before && dist(before, eye) < 1e-6 }); before = eye;
  }
  return { cuts, rows };
}
test('the camera stands while the ride does, turns after it until it is past, then goes along where the face is seen', () => {
  const { cuts, rows } = seen(scene(box(0, 90, 1, 1)), (m) => [m, 0, 0], 1.8, 20);
  assert.equal(cuts.length, 1, `cuts at ${cuts}`); assert.ok(cuts[0] >= 1.8 + NEAR.shot - .3 && cuts[0] < 8, `${cuts[0]} s`);
  assert.ok(rows.filter((x) => x.t > .1 && x.t < cuts[0] - .01).every((x) => x.still)); assert.ok(rows.filter((x) => x.t < 1.8 || x.t > cuts[0]).every((x) => x.off < 1.4));
});
test('the ride turns its back to the camera at a corner: another side shows the face within seven seconds', () => {
  const { rows } = seen(scene(box(0, 200, 1, 1)), (m) => m < 40 ? [m, 0, 0] : [40, 0, m - 40], 0, 24), other = seen(scene(box(0, 200, 1, 1)), (m) => m < 40 ? [m, 0, 0] : [40, 0, 40 - m], 0, 24).rows;
  for (const some of [rows, other]) assert.ok(some.filter((x) => x.t > 17).every((x) => x.off < 1.8), 'face or side at the end');
});
test('by a ride that stands the camera is before it, whichever way it stands', () => {
  for (let turn = 0; turn < 6.2; turn += .7) {
    // (a thing is drawn turned by `turn`, its front along its own z; the page has that as a yaw of -turn: v2-engine/bridge.ts)
    const o = new THREE.Object3D(); o.rotation.y = turn; const front = new THREE.Vector3(0, 0, 1).applyQuaternion(o.quaternion), p = [0, 0, 0], v = new WorldRenderedVisibility(); v.prepare([scene(box(0, 90, 1, 1))]);
    const eye = nearShot(rideNear(null, BIKE, wayOf(p, p, []), -turn, 0, 0, false, 0, checks(v), true), p).position;
    assert.ok((eye[0] * front.x + eye[2] * front.z) / Math.hypot(eye[0], eye[2]) > .2, `turned by ${turn}: ${eye} by ${front.toArray()}`);
  }
});
test('no shot begins behind a post that is about to pass, also in a street whose end is near', () => {
  const p = [0, 0, 0], way = wayOf(p, p, Array.from({ length: 10 }, (_, i) => [(i + 1) / 10, (i + 1) * .4, 0, 0]).flat()), wall = box(13, 0, 1, 40);
  const first = (...of: THREE.Object3D[]) => { const v = new WorldRenderedVisibility(); v.prepare([scene(wall, ...of)]); return rideNear(null, BIKE, way, 0, 0, 0, false, 0, checks(v), true).place!; };
  const free = first(), eye = nearPose(p, BIKE, free).position, v = new WorldRenderedVisibility(); v.prepare([scene(wall)]);
  assert.ok(tryPlace(way, BIKE, free, checks(v), 0, NEAR.ahead).ends, 'no place lasts there');
  const other = first(box(eye[0] / 2 + 4.2, eye[2] / 2, .12, .12)); assert.ok(Math.abs(other.azimuth - free.azimuth) > .2, `${other.azimuth}, ${free.azimuth}`);
});
test('something comes before the rider as the shot begins: it stands its least time all the same', () => {
  const cart = box(0, 0, 2, 2, 2.5), bike = thing('ride', [0, 0, 0], [.5, 1.1, 1.75]), root = scene(bike); let begun = 0;
  const all = shown(() => [0, 0, 0], 8, root, bike, undefined, (t, eye) => { if (eye && !begun) begun = t; if (t >= 1 && !cart.parent) { root.add(cart); cart.position.set(eye![0]! / 2, 1.25, eye![2]! / 2); } }), cut = all.find((r) => r.cut);
  assert.ok(cut && cut.t - begun >= NEAR.shot - .4 && cut.t - begun < NEAR.shot + 1.5, `${cut?.t} after ${begun}`);
});
type Halts = { ride: unknown; halt: unknown; reset(): void; gotOff(e: { p: number[] } | undefined, carriers: { p: number[]; yaw: number; id: string }[]): void; rideFrom: number; halted(c: { p: number[]; yaw: number; id: string }, who: string, now: number, staying: boolean): boolean };
const at = (x: number, id = 'b') => ({ p: [x, 0, 0], yaw: 0, id });
test('Broadcast: a small ride that stands for three seconds is a ride no more, until it goes on', () => {
  const cam = new WorldBroadcast() as unknown as Halts, on = { small: {}, of: 'b' };
  cam.ride = on; assert.equal(cam.halted(at(0), 'a', 10, false), false); assert.equal(cam.halted(at(0), 'a', 12.9, false), false); assert.equal(cam.halted(at(0), 'a', 13.1, true), false, 'not while the viewer stays with it'); assert.equal(cam.halted(at(0), 'a', 13.1, false), true);
  cam.ride = null; assert.equal(cam.halted(at(0), 'a', 20, false), true, 'also when it is shown again'); assert.equal(cam.halted(at(0), 'a', 20, true), true, 'who stays with the other shot keeps that'); assert.equal(cam.halted(at(1), 'a', 21, false), false);
  assert.equal(cam.halted(at(1), 'c', 60, false), false, 'another rider');
  const big = new WorldBroadcast() as unknown as Halts; big.ride = { of: 'b' }; big.halted(at(0), 'a', 10, false); assert.equal(big.halted(at(0), 'a', 60, false), false, 'a balloon is a ride all the time');
});
test('Broadcast: the three seconds are of the shot of the ride, and of that ride alone', () => {
  const cam = new WorldBroadcast() as unknown as Halts; cam.halted(at(0), 'a', 10, false);
  cam.ride = { small: {}, of: 'b' }; cam.rideFrom = 12; assert.equal(cam.halted(at(0), 'a', 14.5, false), false, 'its shot began at 12'); assert.equal(cam.halted(at(0), 'a', 15.1, false), true);
  assert.equal(cam.halted(at(9, 'balloon'), 'a', 16, false), false); cam.ride = { of: 'balloon' }; cam.rideFrom = 16; assert.equal(cam.halted(at(9, 'balloon'), 'a', 60, false), false, 'a balloon filmed after a bicycle');
});
test('Broadcast: two rides beside one another each have the shot of their own size', () => {
  const cam = new WorldBroadcast() as unknown as { onScreen: unknown; riderShot(c: { p: number[]; yaw: number; id: string }, rider: number[], now: number, step: number, roots: THREE.Object3D[], clock: number, future: () => number[]): { position: number[] } };
  const root = scene(thing('b', [0, 0, 0], [.5, 1.1, 1.75]), thing('balloon', [0, 0, 2.6], [8, 12.9, 8])); root.traverse((o) => { o.userData.cameraTransparent = true; });
  const far = (z: number, id: string, now: number) => { const e = cam.riderShot({ p: [0, 0, z], yaw: 0, id }, [0, 0, z], now, .03, [root], now, () => []).position; return Math.hypot(e[0], e[2] - z); };
  assert.ok(Math.abs(far(0, 'b', 10) - NEAR.least) < 1e-6); assert.ok(far(2.6, 'balloon', 11) > 12, 'the balloon from far off');
});
test('Broadcast: who gets off and on again rides anew; a picture without them, or without the ride, says nothing', () => {
  const cam = new WorldBroadcast() as unknown as Halts, stood = () => { cam.halt = null; cam.ride = { small: {}, of: 'b' }; cam.rideFrom = 10; cam.halted(at(0), 'a', 10, false); cam.halted(at(0), 'a', 14, false); cam.ride = null; };
  stood(); cam.gotOff({ p: [0, 0, 0] }, [at(0)]); cam.gotOff(undefined, [at(0)]); cam.gotOff({ p: [0, 0, 0] }, []); assert.equal(cam.halted(at(0), 'a', 20, false), true);
  stood(); cam.gotOff({ p: [5, 0, 0] }, [at(0)]); assert.equal(cam.halted(at(0), 'a', 20, false), false, 'off, and on again');
  stood(); cam.reset(); assert.equal(cam.halt, null);
});
test('of two rides in reach the rider is on the nearer one, whichever comes first', () => {
  const two = [at(.8, 'parked'), at(.05, 'ridden')]; assert.equal(ridingCarrier([0, 0, 0], two)?.id, 'ridden'); assert.equal(ridingCarrier([0, 0, 0], two.reverse())?.id, 'ridden'); assert.equal(ridingCarrier([9, 0, 0], two), null);
});
test('Broadcast: from one ride straight to another, the second shot counts from its own beginning', () => {
  const cam = new WorldBroadcast() as unknown as Halts & { onScreen: unknown; riderShot(c: { p: number[]; yaw: number; id: string }, rider: number[], now: number, step: number, roots: THREE.Object3D[], clock: number, future: () => number[]): unknown };
  const root = scene(thing('b', [0, 0, 0], [.5, 1.1, 1.75]), thing('c', [20, 0, 0], [.5, 1.1, 1.75])); root.traverse((o) => { o.userData.cameraTransparent = true; });
  for (const [x, id, now] of [[0, 'b', 10], [0, 'b', 12], [20, 'c', 14]] as const) cam.riderShot(at(x, id), [x, 0, 0], now, .03, [root], now, () => []);
  assert.equal(cam.rideFrom, 14); assert.equal(cam.halted(at(20, 'c'), 'a', 14, false), false); assert.equal(cam.halted(at(20, 'c'), 'a', 16.5, false), false);
});
test('no ride shot from a building of glass, nor through one: from the side or from behind, outside; who rides in it is filmed in it', () => {
  // (a building the page draws nothing of here, as if all of it were glass; the page knows its room)
  const hall = (x0: number, z0: number, x1: number, z1: number) => (x: number, y: number, z: number) => +(x > x0 && x < x1 && z > z0 && z < z1 && y < 4);
  const poses = (roomAt: (x: number, y: number, z: number) => number, going = false, waits = 0) => {
    const rider = [0, 0, 0];
    const cam = new WorldBroadcast() as unknown as { stage: unknown; onScreen: null; riderShot(c: { p: number[]; yaw: number; id: string }, rider: number[], now: number, step: number, roots: THREE.Object3D[], clock: number, future: () => number[]): { position: number[] } };
    const bike = thing('ride', rider, [.5, 1.1, 1.75]), root = scene(bike, box(0, 90, 1, 1)), out: number[][] = []; bike.traverse((o) => { o.userData.cameraTransparent = true; });
    cam.stage = { leave() {}, follow: { world: { space: { map: { roomAt } } } } };
    // (its front along +z)
    for (let i = 0; i < (going ? 240 : 30); i++) { const t = i / 30, at = (s: number) => [rider[0], 0, rider[2] + (going ? Math.max(0, s - waits) * 4 : 0)], p = at(t); bike.position.fromArray(p); root.updateMatrixWorld(true);
      const e = cam.riderShot({ p, yaw: 0, id: 'ride' }, p, 10 + t, 1 / 30, [root], 10 + t, () => going ? Array.from({ length: 10 }, (_, k) => [(k + 1) / 10, ...at(t + (k + 1) / 10)]).flat() : []).position; out.push([...e, ...p]); }
    return out;
  };
  const through = (roomAt: (x: number, y: number, z: number) => number, e: number[]) => Array.from({ length: 41 }, (_, k) => k / 40).some((u) => roomAt(e[0] + (e[3] - e[0]) * u, 1.7, e[2] + (e[5] - e[2]) * u));
  const open = poses(() => 0); assert.ok(open.every((e) => e[2] > 1), 'from its front where nothing stands');
  const before = hall(-20, 1, 20, 12), out = poses(before); assert.ok(out.every((e) => !through(before, e)), `${out[0]}`); assert.ok(open.some((e) => through(before, e)), 'else it would be in it');
  const sides = [hall(2, 8, 12, 20), hall(-12, 8, -2, 20)], along = poses(() => 0, true); assert.ok(sides.some((h) => along.filter((e) => through(h, e)).length > 30), 'else it would go through one');
  for (const h of sides) { const bad = poses(h, true).filter((e) => through(h, e)).length; assert.ok(bad <= 12, `${bad} pictures`); }
  // (it stood as the shot began, so the camera stands: the ride goes behind a hall of glass, and the camera leaves)
  const stood = poses(() => 0, true, 2), e0 = stood[0], gone = stood.filter((e) => e[5] > 3), mid = gone[Math.floor(gone.length / 6)], x = (e0[0] + mid[3]) / 2, z = (e0[2] + mid[5]) / 2;
  const late = hall(Math.min(x, e0[0] * .8), z, Math.max(x, e0[0] * .8), z + 12), seen = poses(late, true, 2); assert.ok(seen.filter((e) => through(late, e)).length <= 30, `${seen.filter((e) => through(late, e)).length} pictures`);
  const round = hall(-20, -20, 20, 20); assert.deepEqual(poses(round), open);
  // (a dome all round, a hall in it: the hall is a building of its own)
  const inside = (x: number, y: number, z: number) => before(x, y, z) ? 2 : round(x, y, z); assert.ok(poses(inside).every((e) => !through(before, e)));
});
