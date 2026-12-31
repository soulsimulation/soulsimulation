import test from 'node:test';
import assert from 'node:assert/strict';
import { WorldBroadcast, rideEntry, subjectFraction, ridingCarrier, riderPose, riderAzimuths, RIDER_EYE_MAX } from '../src/WorldBroadcast.ts';
import { UsedPlaces } from '../src/camera/used-places.ts';
import { BALLOON } from '../src/WorldBalloonRide.ts';
import type { Entity } from '../../../mars/viewer/engine/world/types.ts';
import type { SampledEntity } from '../../../mars/viewer/engine/take/replay.ts';

// V1 (3.2 walk, signed in): Broadcast rode the balloon with the basket filling most of the frame (the rider was framed as
// a pedestrian, ~3.8 m off). A rider is framed with its carrier (the ride shot): basket and lower envelope in the shot,
// riders still readable.
const scene = { bounds: [-80, -80, 80, 80] as [number, number, number, number], levels: [], surfaces: [], obstacles: [], links: [] };
const records = { a: { kind: 'human' }, b: { kind: 'human' } } as Record<string, Entity>;
const ride = (y: number): Record<string, SampledEntity> => ({
  a: { p: [10.12, y, 4.7], yaw: .35, pitch: 0, roll: 0, activity: 'ride', state: {} },
  b: { p: [10.12, y, 5.3], yaw: -.35, pitch: 0, roll: 0, activity: 'ride', state: {} },
});
const settle = (cam: WorldBroadcast, frame: Record<string, SampledEntity>) => { let r: ReturnType<WorldBroadcast['sample']> = null; for (let i = 0; i < 120; i++) r = cam.sample(frame, records, scene, 100 + i / 3, .05, 16 / 9, i / 30, 1 / 30); return r!; };

for (const y of [0, 40]) test(`Broadcast keeps a riding carrier framed (basket floor at ${y} m)`, () => {
  const frame = ride(y), carriers = [{ p: [10, y, 5], yaw: 0 }];
  const cam = new WorldBroadcast(); cam.hints = () => ({ soulEntity: () => null, eden: false, carriers });
  const shot = settle(cam, frame), [x, py, z] = shot.pose!.position, d = Math.hypot(x - 10, py - y - 1, z - 5);
  assert.match(shot.shot!, /:ride-side$/, 'the ride shot');
  assert.ok(d >= 12, `camera stands back from the basket (${d.toFixed(1)} m)`);
  const fraction = subjectFraction(shot.pose!, 16 / 9, frame.a.p, 1.75);
  assert.ok(fraction >= .08 && fraction <= .3, `the rider stays readable, the basket no longer fills the frame (${fraction.toFixed(3)})`);
});

test('only a body in the basket rides; one standing beside or below it does not', () => {
  const c = [{ p: [0, 20, 0], yaw: 0 }];
  assert.ok(ridingCarrier([.12, 20, .3], c));
  assert.equal(ridingCarrier([2.5, 20, 0], c), null);
  assert.equal(ridingCarrier([0, 0, 0], c), null);
  assert.equal(ridingCarrier([0, 20, 0], []), null);
});

// V1 (3.2 walk, dpr 2): the orbit pulled out along a steep ray, the eye ~19 m above the basket, and the envelope hid the rider.
// A rider's eye stays below the envelope's mouth line, out to the side, and the sight line to the rider's head clears the envelope.
const clearsEnvelope = (eye: readonly number[], head: readonly number[], c: { p: readonly number[] }) => {
  const { radius, mouthHeight } = BALLOON.envelope;
  for (let i = 0; i <= 200; i++) { const t = i / 200, x = head[0] + (eye[0] - head[0]) * t, y = head[1] + (eye[1] - head[1]) * t, z = head[2] + (eye[2] - head[2]) * t;
    if (y >= c.p[1] + mouthHeight && Math.hypot(x - c.p[0], z - c.p[2]) <= radius) return false; }
  return true;
};
test('the ride shot stands out to the side, under the envelope, and sees the rider (the dpr 2 walk had it 19 m over the basket)', () => {
  const c = { p: [10, 89, 5], yaw: .4 }, head = [10.12, 90.65, 5.3];
  const steep = { position: [14, 108, 9] as [number, number, number], target: [10, 92.6, 5] as [number, number, number], fov: 45 };
  assert.equal(clearsEnvelope(steep.position, head, c), false, 'the walk\'s pose looks through the envelope');
  for (const azimuth of riderAzimuths(c.yaw)) { const v = riderPose(c, azimuth);
    assert.ok(v.position[1] - 89 <= RIDER_EYE_MAX && v.position[1] > 89, `eye ${(v.position[1] - 89).toFixed(1)} m over the floor`);
    assert.ok(Math.hypot(v.position[0] - 10, v.position[2] - 5) > BALLOON.envelope.radius * 3, 'out to the side, not under the basket');
    assert.ok(clearsEnvelope(v.position, head, c), 'the rider\'s head is in clear sight');
    const f = subjectFraction(v, 16 / 9, [10.12, 89, 5.3], 1.75); assert.ok(f >= .08 && f <= .2, `rider readable (${f.toFixed(3)})`); }
  const first = riderPose(c, riderAzimuths(c.yaw)[0]), side = Math.atan2(first.position[2] - 5, first.position[0] - 10) - c.yaw;
  assert.ok(Math.abs(Math.abs(Math.sin(side)) - 1) < 1e-9, 'the first choice is broadside to the basket');
});
test('a climbing, drifting balloon stays in the shot (the director froze its pose while the envelope blocked it)', () => {
  const cam = new WorldBroadcast(); let c = { p: [10, 20, 5], yaw: 0 }; cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: [c] });
  let last: number[] | null = null, moved = 0;
  for (let i = 0; i < 300; i++) { const y = 20 + i * .1, x = 10 - i * .15; c = { p: [x, y, 5], yaw: 0 }; const frame = ride(y);
    for (const e of Object.values(frame)) e.p[0] += x - 10;
    const r = cam.sample(frame, records, scene, 100 + i / 3, .05, 16 / 9, i / 30, 1 / 30); if (!r?.pose) continue;
    if (i > 30) { assert.ok(subjectFraction(r.pose, 16 / 9, frame.a.p, 1.75) > .06, `frame ${i}: rider in shot`);
      if (last && Math.hypot(...r.pose.position.map((v, k) => v - last![k])) > 1e-6) moved++; }
    last = [...r.pose.position]; }
  assert.ok(moved > 250, `the camera travels with the basket (${moved} frames moved)`);
});
for (const aspect of [16 / 9, 9 / 16, 1]) test(`Broadcast never puts a rider's eye above the envelope mouth (aspect ${aspect.toFixed(2)})`, () => {
  const y = 89, frame = ride(y), c = { p: [10, y, 5], yaw: 0 }, cam = new WorldBroadcast(); cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: [c] });
  for (let i = 0; i < 150; i++) { const r = cam.sample(frame, records, scene, 100 + i / 3, .05, aspect, i / 30, 1 / 30); if (!r?.pose) continue;
    assert.ok(r.pose.position[1] <= y + RIDER_EYE_MAX + 1e-9, `frame ${i}: eye ${(r.pose.position[1] - y).toFixed(1)} m over the floor`);
    assert.ok(clearsEnvelope(r.pose.position, [frame.a.p[0], y + 1.65, frame.a.p[2]], c), `frame ${i}: envelope between eye and rider`); }
});
test('#11457: something comes before the side a ride is filmed from: the picture jumps to a clear one, and that is a cut, there and nowhere else', () => {
  const frame = ride(20), cam = new WorldBroadcast(); cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: [{ p: [10, 20, 5], yaw: 0 }] });
  const inner = cam as unknown as { framing: { path: string; cut: boolean } | null; rendered: { clear(p: readonly number[]): boolean; reach(a: readonly number[], b: readonly number[]): number; prepare(): void } };
  let shut: readonly number[] | null = null; inner.rendered.prepare = () => {}; inner.rendered.reach = () => Infinity; inner.rendered.clear = (p) => !shut || Math.hypot(p[0]! - shut[0]!, p[2]! - shut[2]!) > 6;
  let last: readonly number[] | null = null; const jumps: number[] = [], cuts: number[] = [];
  for (let i = 0; i < 360; i++) { const r = cam.sample(frame, records, scene, 100 + i / 3, .05, 16 / 9, i / 30, 1 / 30), p = r!.pose!.position;
    if (i >= 60) { if (Math.hypot(...p.map((x, k) => x - last![k]!)) > 1) jumps.push(i); if (inner.framing!.cut) cuts.push(i); }
    if (i === 200) shut = [...p]; last = [...p]; }
  assert.equal(jumps.length, 1); assert.deepEqual(cuts, jumps);
});

for (const known of ['drawn', 'map']) test(`#12140: from one rider to the next: no picture begins behind a house, nor inside it (known by the ${known === 'drawn' ? 'drawn scene' : 'map of rooms'})`, () => {
  // three on a merry-go-round, a house beside it: from the side one of them is seen from, it stands before the next
  const at: Record<string, [number, number]> = { a: [-4, 0], b: [0, 3], c: [4, 0] }, house = [0.2, 0, 8, 16, 7, 18], who = Object.fromEntries(Object.keys(at).map((id) => [id, { kind: 'human' }])) as unknown as Record<string, Entity>;
  const frame = Object.fromEntries(Object.entries(at).map(([id, [x, z]]) => [id, { p: [x, 0, z], yaw: 0, pitch: 0, roll: 0, activity: 'ride', state: {} }])) as unknown as Record<string, SampledEntity>;
  const carriers = Object.entries(at).map(([id, [x, z]]) => ({ id: `horse-${id}`, p: [x, 0, z], yaw: 0 }));
  const inside = (p: readonly number[]) => [0, 1, 2].every((k) => p[k]! > house[k]! && p[k]! < house[k + 3]!), reach = (a: readonly number[], b: readonly number[]) => { const d = Math.hypot(...a.map((v, k) => b[k]! - v)); for (let u = 0; u <= 1; u += .01) if (inside(a.map((v, k) => v + (b[k]! - v) * u))) return d * u; return Infinity; };
  const cam = new WorldBroadcast({ load: () => new Promise(() => {}) }, 7); cam.hints = () => ({ soulEntity: () => null, eden: false, carriers });
  const rendered = (cam as unknown as { rendered: { clear(p: readonly number[]): boolean; reach(a: readonly number[], b: readonly number[]): number; prepare(): void } }).rendered; rendered.prepare = () => {}; rendered.clear = (p) => known === 'map' || !inside(p); rendered.reach = known === 'map' ? () => Infinity : reach;
  if (known === 'map') Object.defineProperty(cam, 'space', { value: { map: { roomAt: (...p: number[]) => inside(p) ? 1 : 0 } } });
  const behind: string[] = [], seen = new Set<string>();
  // (the director goes from one to the next while all of them ride, between two of the camera's looks once a second)
  let now = 0; (cam as unknown as { picker: { choose(): unknown } }).picker.choose = () => { const id = 'abc'[Math.floor(now / 3.5) % 3]!; return { kind: 'subjects', key: `ride:${id}`, label: 'riding', score: 8.5, focus: id, members: [id], phase: 'working', twoShot: false, since: Math.floor(now / 3.5) * 3.5 }; };
  for (let i = 0; i < 180 * 10; i++) { now = i / 10; const r = cam.sample(frame, who, scene, 100 + i, .05, 16 / 9, i / 10, .1), f = (cam as unknown as { framing: { path: string; souls: string[] } | null }).framing;
    if (!r?.pose || f?.path !== 'ride') continue; const id = f.souls[0]!; seen.add(id); if (reach(r.pose.position, [at[id]![0], 1.6, at[id]![1]]) < Infinity) behind.push(`${id} at ${(i / 10).toFixed(1)}`); }
  assert.equal(seen.size, 3, 'each of them is filmed'); assert.deepEqual(behind, []);
});

test('#12140: come back to after a town view, a ride is filmed from another place; of the free ones first the one used longest ago', () => {
  const frame = { a: ride(0).a! }, cam = new WorldBroadcast({ load: () => new Promise(() => {}) }, 7); cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: [{ id: 'horse', p: [10, 0, 5], yaw: 0 }] });
  const rendered = (cam as unknown as { rendered: { clear(): boolean; reach(): number; prepare(): void } }).rendered; rendered.prepare = () => {}; rendered.clear = () => true; rendered.reach = () => Infinity;
  let now = 0; (cam as unknown as { picker: { choose(): unknown } }).picker.choose = () => now % 12 < 6 ? { kind: 'subjects', key: 'ride:a', label: 'riding', score: 8.5, focus: 'a', members: ['a'], phase: 'working', twoShot: false, since: 0 } : null;
  const from: number[][] = [];
  for (let i = 0; i < 48 * 10; i++) { now = i / 10; const r = cam.sample(frame, records, scene, 100 + i, .05, 16 / 9, now, .1); if (i % 120 === 30) from.push([...r!.pose!.position]); }
  for (let k = 1; k < from.length; k++) for (const q of from.slice(0, k)) assert.ok(Math.hypot(from[k]![0]! - q[0]!, from[k]![2]! - q[2]!) > 5, `${from.map((p) => p.map((v) => v.toFixed(1)))}`);
  const sides = riderAzimuths(0), left = [10, 200, 30, Infinity, 5, 60, 70, 80], ago = (a: number) => left[sides.indexOf(a)]!;
  assert.equal(rideEntry(0, 0, () => true, ago).azimuth, sides[3]); assert.equal(rideEntry(0, 0, (a) => a !== sides[3], ago).azimuth, sides[1]);
});

test('#12140: a page that stood still for seconds cuts nothing: the shot of a ride goes on where it was', () => {
  for (const gap of [1.1, 1.9, 3, 30]) for (let k = 0; k < 10; k++) {
    const frame = { a: ride(0).a! }, cam = new WorldBroadcast({ load: () => new Promise(() => {}) }, 7); cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: [{ id: 'horse', p: [10, 0, 5], yaw: 0 }] });
    const rendered = (cam as unknown as { rendered: { clear(): boolean; reach(): number; prepare(): void } }).rendered; rendered.prepare = () => {}; rendered.clear = () => true; rendered.reach = () => Infinity;
    (cam as unknown as { picker: { choose(): unknown } }).picker.choose = () => ({ kind: 'subjects', key: 'ride:a', label: 'riding', score: 8.5, focus: 'a', members: ['a'], phase: 'working', twoShot: false, since: 0 });
    let now = 0; const at = (d: number) => { now += d; return cam.sample(frame, records, scene, 100 + now, .05, 16 / 9, now, Math.min(d, .1))!.pose!.position; };
    let last = at(.1); for (let i = 0; i < 60 + k; i++) last = at(.1); const p = at(gap);
    assert.ok(Math.hypot(p[0] - last[0], p[2] - last[2]) < 1, `${gap} s, ${k}: ${last} to ${p}`); }
});

test('#12140: one shot of a ride is one place in the memory, however fast it goes; another shot is another', () => {
  const u = new UsedPlaces(), at = (t: number, x: number, goes: boolean) => u.at(t, {}, [x, 0, 0], () => false).stood([x, 3, 14], [x, 3, 0], goes);
  u.at(0, {}, [-500, 0, 0], () => false).stood([-500, 2, 5], [-500, 1, 0]);
  for (let i = 0; i < 200; i++) at(10 + i / 10, i * .9, i > 0);
  assert.equal(u.ago([-500, 2, 5], 30), 30, 'what was there before is still known'); assert.ok(u.ago([0, 3, 14], 30) < 1, 'where it began'); assert.ok(u.ago([199 * .9, 3, 14], 30) < 1, 'where it is'); assert.equal(u.ago([90, 3, 14], 30), Infinity);
  at(31, 0, false); assert.ok(u.ago([199 * .9, 3, 14], 32) > 2);
});

test('#12140: a ride carries its camera along: no picture begins, or goes on, where that takes it into a wall within a second', () => {
  // the ride goes by at 2 m a second; on one side of its way a wall begins, under a second ahead of where the first picture would stand, or 3 s ahead; the world has told 3 s of its way, or .6 s as it does live
  for (const wall of [11, 11.8, 16]) for (const known of [30, 6]) {
    const cam = new WorldBroadcast({ load: () => new Promise(() => {}) }, 7), p = (t: number): [number, number, number] => [10 + 2 * t, 0, 5]; let now = 0; cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: [{ id: 'car', p: p(now), yaw: 0 }] });
    const inner = cam as unknown as { rendered: { clear(p: readonly number[]): boolean; reach(): number; prepare(): void }; picker: { choose(): unknown }; riderShot: (...a: unknown[]) => unknown }, shot = inner.riderShot.bind(cam);
    inner.riderShot = (...a) => { a[6] = () => Array.from({ length: known }, (_, i) => [(i + 1) / 10, ...p(now + (i + 1) / 10)]).flat(); return shot(...a); };
    inner.rendered.prepare = () => {}; inner.rendered.reach = () => Infinity; inner.rendered.clear = (q) => q[2]! < 6 || q[0]! < wall;
    inner.picker.choose = () => ({ kind: 'subjects', key: 'ride:a', label: 'riding', score: 8.5, focus: 'a', members: ['a'], phase: 'working', twoShot: false, since: 0 });
    const inWall: string[] = []; let n = 0;
    for (let i = 0; i < 80; i++) { now = i / 10; const frame = { a: { p: p(now), yaw: 0, pitch: 0, roll: 0, activity: 'ride', state: {} } } as unknown as Record<string, SampledEntity>, q = cam.sample(frame, records, scene, 100 + i, .05, 16 / 9, now, .1)?.pose?.position; if (q) { n++; if (!inner.rendered.clear(q)) inWall.push(now.toFixed(1)); } }
    assert.ok(n > 70); assert.deepEqual(inWall, [], `a wall at ${wall}, ${known / 10} s known`);
  }
});

/** A page whose director shows who rides, `who(t)`, or a view of a thing (null); `free(place, t)`: whether the camera may stand there. Ten pictures a second: what was on screen. */
function rides(who: (t: number) => string | null, free: (p: readonly number[], t: number) => boolean, secs = 12, at: (id: string, t: number) => [number, number, number] = (id) => id === 'a' ? [10, 0, 5] : [10, 0, 9]) {
  const cam = new WorldBroadcast({ load: () => new Promise(() => {}) }, 7), out: { t: number; ride: string | null; p: readonly number[]; ok: boolean }[] = []; let now = 0;
  cam.hints = () => ({ soulEntity: () => null, eden: false, carriers: ['a', 'b'].map((id) => ({ id: `horse-${id}`, p: at(id, now), yaw: 0 })) });
  const inner = cam as unknown as { rendered: { clear(p: readonly number[]): boolean; reach(): number; prepare(): void }; picker: { choose(): unknown }; riderShot: (...a: unknown[]) => unknown; framing: { path: string; souls: string[] } | null }, shot = inner.riderShot.bind(cam);
  // (what the world has told of the way: 1.5 s; the scene is as it is now)
  inner.riderShot = (...a) => { const id = inner.framing!.souls[0]!; a[6] = () => Array.from({ length: 15 }, (_, i) => [(i + 1) / 10, ...at(id, now + (i + 1) / 10)]).flat(); return shot(...a); };
  inner.rendered.prepare = () => {}; inner.rendered.reach = () => Infinity; inner.rendered.clear = (q) => free(q, now);
  const thing = { id: 'x', label: 'x', p: [-60, 0, -60], target: [-60, 1, -60], eye: [-50, 5, -50], position: [-50, 5, -50], radius: 10, height: 4, azimuth: 0, distance: 12 };
  inner.picker.choose = () => who(now) ? { kind: 'subjects', key: `ride:${who(now)}`, label: 'riding', score: 8.5, focus: who(now), members: [who(now)], phase: 'working', twoShot: false, since: 0 }
    : { kind: 'landmark', key: 'thing:x', label: 'x', score: 1, focus: 'x', members: [], phase: 'x', twoShot: false, since: 0, landmark: thing };
  const two = { a: { kind: 'human' }, b: { kind: 'human' } } as unknown as Record<string, Entity>;
  for (let i = 0; i < secs * 10; i++) { now = i / 10; const frame = Object.fromEntries(['a', 'b'].map((id) => [id, { p: at(id, now), yaw: 0, pitch: 0, roll: 0, activity: 'ride', state: {} }])) as unknown as Record<string, SampledEntity>;
    const p = cam.sample(frame, two, scene, 100 + i, .05, 16 / 9, now, .1)?.pose?.position, f = inner.framing; if (p) out.push({ t: now, ride: f?.path === 'ride' ? f.souls[0]! : null, p: [...p], ok: free(p, now) }); }
  return out;
}

test('#12140: with no side free, or none that stays so, the picture on screen goes on for a moment until there is one; for a second and a half at the most', () => {
  // from 3 s on the director wants the other rider, far off, who has no free side until 3.8 s, or never
  const far = (id: string, t: number): [number, number, number] => id === 'a' ? [200, 0, 5] : [10 + t, 0, 5], who = (t: number) => t < 3 ? 'b' : 'a', by = (until: number) => rides(who, (p, t) => p[0]! < 100 || t >= until, 12, far);
  const shut = by(3.8), there = (x: { p: readonly number[] }) => x.p[0]! > 100, first = shut.find(there)!; assert.deepEqual(shut.filter((x) => !x.ok), []); assert.ok(first.t >= 3.8 && first.t <= 4, `${first.t}`);
  // (and the picture of the one before goes along with its own ride meanwhile)
  const k = shut.indexOf(first); for (let i = 31; i < k; i++) { const d = shut[i]!.p[0]! - shut[i - 1]!.p[0]!; assert.ok(d > .05 && d < .2, `${d} m at ${shut[i]!.t}`); }
  const never = by(Infinity).find(there)!; assert.ok(never.t >= 4.4 && never.t <= 4.7, `${never.t}`);
});

test('#12140: a ride\'s picture is left just before its place is blocked, not a second early, and stands two seconds at the least before another ride\'s comes', () => {
  // the ride goes by at 2 m a second; its first side runs into a wall about two seconds after it is taken
  const go = (_: string, t: number): [number, number, number] => [10 + 2 * t, 0, 5], from = rides(() => 'a', () => true, 6, go).find((x) => x.ride)!, side = from.p[2]! > 5 ? 1 : -1, wall = from.p[0]! + 3.6;
  const by = rides(() => 'a', (p) => (p[2]! - 5) * side < 1 || p[0]! < wall, 12, go).filter((x) => x.ride); assert.deepEqual(by.filter((x) => !x.ok), []);
  const cut = by.findIndex((x, i) => i > 0 && Math.hypot(x.p[0]! - by[i - 1]!.p[0]!, x.p[2]! - by[i - 1]!.p[2]!) > 1); assert.ok(by[cut]!.t - by[0]!.t >= 1.5 && by[cut]!.t - by[0]!.t < 2.4, `${by[cut]?.t}`);
  // the director goes on to another rider every .7 s
  const both = rides((t) => 'ab'[Math.floor(t / .7) % 2]!, () => true, 20); let since = 0; const lasted: number[] = [];
  both.forEach((x, i) => { if (i && Math.hypot(x.p[0]! - both[i - 1]!.p[0]!, x.p[2]! - both[i - 1]!.p[2]!) > 1) { lasted.push(x.t - since); since = x.t; } });
  assert.ok(lasted.length > 4, `${lasted}`); assert.ok(lasted.slice(1).every((s) => s >= 1.95), `${lasted.map((s) => s.toFixed(1))}`);
});

test('#12140: a view in between: it goes on until the next ride has a side, the ride before it does not come back; and the view being empty is nothing against the ride', () => {
  // a ride, a view from 3 to 6 s, then the other ride, far off, that has no side until 6.6 s, or none at all (the view has shown nobody for four seconds before the wait is over)
  const far = (id: string, t: number): [number, number, number] => id === 'a' ? [200, 0, 5] : [10 + t, 0, 5];
  for (const until of [6.6, Infinity]) { const by = rides((t) => t < 3 ? 'b' : t < 6 ? null : 'a', (p, t) => p[0]! < 100 || t >= until, 10, far).filter((x) => x.t >= 3.1), first = by.findIndex((x) => x.p[0]! > 100);
    assert.ok(by[first]!.t >= 7 - .4 && by[first]!.t <= 7.6, `${by[first]?.t}`); assert.ok(by.slice(0, first).every((x) => x.p[0]! < 0), 'the view, until then'); assert.ok(by.slice(first).every((x) => x.p[0]! > 100)); }
});

test('#12140: the ride on screen while another is waited for: once its own place is not free the wait is over, its two seconds too', () => {
  const fast = (id: string, t: number): [number, number, number] => id === 'a' ? [200, 0, 5] : [10 + 4 * t, 0, 5];
  // it runs into a wall at 4 m/s, the other asked for at .5 s and free
  for (const wall of [12, 14, 16, 18, 20]) { const by = rides((t) => t < .5 ? 'b' : 'a', (p) => p[0]! > 100 || p[0]! < wall, 6, fast); assert.deepEqual(by.filter((x) => !x.ok).map((x) => x.t), [], `a wall at ${wall}`); assert.ok(by.at(-1)!.p[0]! > 100); }
  // something comes before it at 3.4 s, and the other has no side at all: over to it at once
  const by = rides((t) => t < 3 ? 'b' : 'a', (p, t) => p[0]! < 100 && t < 3.4, 8, fast), over = by.find((x) => x.p[0]! > 100)!; assert.ok(over.t >= 3.4 && over.t <= 3.6, `${over.t}`);
});
