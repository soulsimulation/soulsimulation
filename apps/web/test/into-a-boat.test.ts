// #11662: the way into a boat, a cart or a car whose seat is a few steps from where one stands: forward and on foot, over the edge and down, then
// round and onto the bench from above, with no jump. The world's records through the page's own bridge and body onto the real bodies.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { HumanViews, SampledHuman } from '../../../mars/viewer/app/engine-view/humans.ts';
import { legsOf } from '../../../mars/viewer/app/engine-view/rig.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import { RecordedGaitContinuity } from '../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { seededLooksReady } from '../src/v2-engine/take-bodies.ts';
import { TICK_US, onItsFloor, positionAt } from '../src/v2-engine/takes.ts';
import { SITS, cutSeatMoves, seatMoveFrom } from '../src/v2-engine/take-gestures.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, IN = 2, WALK = 1.4, CLIMB = .7;
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
const entry = (name: string) => JSON.parse(readFileSync(new URL(`../../../content/kinds/${name}.json`, import.meta.url), 'utf8'));
await seededLooksReady(); // (else the first body's record names no look, and the later ones' do)
const turn = (rad: number) => [Math.round(Math.cos(rad / 2) * Q), 0, Math.round(Math.sin(rad / 2) * Q), 0], ease = (u: number) => u * u * (3 - 2 * u);
type P = readonly [number, number, number];

/** Somebody stands at `stand` (m; the seat of `kind` is over 0, 0) on a floor at 0, and gets into `slot`, whose thing's own floor lies at `low`.
 *  The way and its pace as the world has them (v2/crates/sim/src/slots, `glide_on`, `line_glide`): level to the `rim`, then down, eased over the
 *  whole; the feet end under the seat. The world turns them to the seat's facing as the sit begins, and samples a body in the very tick it turns, starts or leaves a seat (bodies.rs, `motion`). `told`: only what is known by then. */
export function boards(kind: string, slot: string, stand: P, low: number, rim?: P, { up = 7, yaw = 0, told, cut = 0 }: { up?: number; yaw?: number; told?: number; /** when the world's parts meet, s after T0 */ cut?: number } = {}) {
  const thing = entry(kind), names = Object.keys(thing.slots), s = thing.slots[slot], [ax, ay, az] = s.at_mm.map((v: number) => v / 1000) as number[], cos = Math.cos(yaw), sin = Math.sin(yaw);
  const place: P = [-(ax * cos + az * sin), low, -(az * cos - ax * sin)], line: P[] = [stand, ...(rim ? [rim] : []), [0, low, 0]], us = (t: number) => T0 + Math.round(t * 1e6), um = (p: readonly number[]) => p.map((v) => Math.round(v * 1e6));
  const legs = line.slice(1).map((p, i) => Math.max(Math.hypot(...p.map((v, k) => v - line[i][k])), Math.abs(p[1] - line[i][1]) * WALK / CLIMB)), long = legs.reduce((a, b) => a + b, 0), lasts = Math.max(.6, Math.ceil(1.5 * long / WALK * 20) / 20);
  const way = (k: number): P => { let d = k * long, i = 0; while (i < legs.length - 1 && d > legs[i]) d -= legs[i++]; const f = Math.min(1, d / legs[i]); return line[i].map((v, a) => v + (line[i + 1][a] - v) * f) as unknown as P; };
  const facing = yaw + (s.yaw_mdeg ?? 0) / 180_000 * Math.PI, toward = Math.atan2(-stand[0], -stand[2]), world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: turn(0), at: null };
  // (a body faces along its +x, a seat along its +z)
  const body = (at: number | null, p: readonly number[], rot: number, seated = false) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, rot: turn(seated ? rot - yaw : rot - Math.PI / 2), ...(seated ? { parent: 'w.5', slot: names.indexOf(slot) + 1 } : { parent: 'w.0', pos: um(p) }) });
  const from = stand.map((v, k) => k === 1 ? v : v * (1 + 1.4 / Math.hypot(stand[0], stand[2]))) as unknown as P, contact = IN + lasts, samples: unknown[][] = [], off = up + .5;
  for (let u = 0; u <= 1 + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN - 1.5 + u), ...um(from.map((v, k) => v + (stand[k] - v) * u))]);
  for (let u = 0; u < lasts - 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN + u), ...um(way(ease(u / lasts)))]);
  for (let u = 0; u <= lasts + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(off + u), ...um(way(1 - ease(u / lasts)))]);
  const moves = [['souls:sit', IN, contact, contact + .6], ['souls:rise', up, off, off + .3]] as const, b = new V2Bridge({ rulesVersion: 'boards/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>(), last = Math.min(told ?? Infinity, off + lasts + 1);
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${thing.kind}@1`, entry: Buffer.from(JSON.stringify(thing)) }, { ...world, id: 'w.5', kind: `${thing.kind}@1`, parent: 'w.0', origin: 'e_thing', pos: um(place), rot: turn(yaw) }, body(null, from, toward)], removed: [] } } as never);
  for (let n = 0; n * PART < last * 1e6; n++) {
    const a = T0 + n * PART + (n ? Math.round(cut * 1e6) : 0), z = T0 + (n + 1) * PART + Math.round(cut * 1e6), here = (t: number) => us(t) >= a && us(t) < z; const last_ = (z: number) => Math.round((z - T0) / 1e6 / .05) * .05 - .05;
    b.receive({ t: 'part', p: { number: n, from: a, to: z, removed: [], samples: samples.filter(([, , , t]) => (t as number) >= a && (t as number) < z),
      moves: moves.flatMap(([name, start, c, end]) => [start, ...(name === 'souls:rise' ? [c] : [])].filter(here).map((said) => ({ body: 'b.7', name, target: 'w.5', start: us(start), ends: [us(c), us(end)], run: 'r.1', ...(name === 'souls:rise' && said === c ? { land: { at: us(off + lasts), position: um(stand), on: 'w.0' } } : {}) }))),
      nodes: [...(here(IN) ? [body(null, way(ease(Math.min(1, (last_(z) - IN) / lasts))), facing)] : []), ...(here(contact) ? [body(us(contact), [0, 0, 0], facing, true)] : []), ...(here(off) ? [body(null, way(1 - ease(Math.min(1, (last_(z) - off) / lasts))), facing)] : [])] } } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  return { got, contact, off, lands: off + lasts, seat: low + ay, facing, way: (t: number) => way(ease(Math.min(1, Math.max(0, (t - IN) / lasts)))) };
}
/** The body at each time, as drawn: its hips, its feet's soles (lowest point of each foot), its front, all its points. */
export async function* drawn(got: ReturnType<typeof boards>['got'], look: object, from: number, to: number, by = 1 / 30) {
  const all = [...got.values()], people = new TakePeople(all[0].take as unknown as Take), humans = (people as unknown as { humans: HumanViews }).humans, set = humans.setFrame.bind(humans), gait = new RecordedGaitContinuity();
  people.setTemplates([await kit.template(look as never)]); humans.setFrame = (s, ...rest) => set(s.filter((p) => p.id.includes('b_7')).map((p) => JSON.parse(JSON.stringify(p, (k, v) => k === 'bodyModel' ? undefined : v)) as SampledHuman), ...rest); // the test's own body, also where a blend begins from
  try {
    for (let s = from; s < to; s += by) {
      const tick = (T0 + s * 1e6) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick)!; people.setTake(w.take as unknown as Take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick <= w.toTick).map((x) => x.take as unknown as Take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + s);
      const views = (humans as unknown as { views: Map<string, { rig: { model: THREE.Object3D } }> }).views, id = [...views.keys()][0], model = views.get(id)!.rig.model, legs = legsOf({ model } as never), points = humans.meshPoints(id, 3), at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
      const hips = at(legs[0].upper).add(at(legs[1].upper)).multiplyScalar(.5), holder = model.parent ?? model, ahead = new THREE.Vector3(1, 0, 0).transformDirection(holder.matrixWorld);
      yield { s, hips, ankles: legs.map((l) => at(l.foot)), yaw: Math.atan2(ahead.x, ahead.z) - Math.PI / 2, points: points.map((q) => new THREE.Vector3(...q.p)), parts: points.map((q) => q.part) };
    }
  } finally { people.dispose(); }
}
const LOOKS = { plain: { frame: 'fem', hair: 'bob', height: 1.7 }, tall: { frame: 'masc', height: 1.9 } };
const SEATS = { 'the motorboat from a pier': ['vehicles/motorboat', 'helm', [1.3, 0, .1], -.7, [.75, 0, .06]], 'the rowing boat over its bow': ['vehicles/rowing_boat', 'oars', [0, 0, 2.1], -.7, [0, 0, 1.5]], 'the open car from the ground': ['vehicles/open_car', 'driver', [.8, 0, 0], 0], 'a stump': ['seating/stump', 'seat', [0, 0, .839], 0], 'the middle of a theatre row': ['seating/theatre_seats', 'front_2', [-1.1, 0, 0], 0] } as unknown as Record<string, [string, string, P, number, P?]>;
/** How it looks from `from` to `to`: the farthest its hips go in a picture (m, 1/30 s), how far they come under the seat, how its front lies to the way it goes and how far its feet go fore and aft while it walks. */
async function seen(b: ReturnType<typeof boards>, look: object, from: number, to: number, walks: (s: number) => boolean) {
  let was: THREE.Vector3 | null = null, feet: THREE.Vector3[] | null = null; const out = { step: 0, at: 0, foot: 0, footAt: 0, under: Infinity, off: 0, stride: [Infinity, -Infinity] as [number, number] };
  for await (const f of drawn(b.got, look, from, to)) {
    const moved = was ? f.hips.distanceTo(was) : 0; if (moved > out.step) { out.step = moved; out.at = f.s; }
    f.ankles.forEach((a, i) => { const d = feet ? a.distanceTo(feet[i]) : 0; if (d > out.foot) { out.foot = d; out.footAt = f.s; } }); feet = f.ankles;
    out.under = Math.min(out.under, f.hips.y - b.seat);
    if (was && walks(f.s) && Math.hypot(f.hips.x - was.x, f.hips.z - was.z) > .01) {
      const way = Math.atan2(f.hips.x - was.x, f.hips.z - was.z), d = Math.abs(Math.atan2(Math.sin(f.yaw - way), Math.cos(f.yaw - way))), apart = f.ankles[0].clone().sub(f.ankles[1]).dot(new THREE.Vector3(Math.sin(f.yaw), 0, Math.cos(f.yaw)));
      out.off = Math.max(out.off, d); out.stride = [Math.min(out.stride[0], apart), Math.max(out.stride[1], apart)];
    }
    was = f.hips;
  }
  return out;
}
for (const [name, [kind, slot, stand, low, rim]] of Object.entries(SEATS)) for (const [who, look] of Object.entries(LOOKS)) test(`#11662: into ${name} and out, ${who}: on foot and forward, then down onto the seat, and nothing jumps`, async () => {
  const b = boards(kind, slot, stand, low, rim, { cut: who === 'tall' ? .45 : 0 }), into = await seen(b, look, IN - .3, b.contact + .9, (s) => s > IN + .5 && s < b.contact - .7), out = await seen(b, look, b.off - .3, b.lands - .05, () => false);
  if (process.env.SHOW) console.log(name, who, JSON.stringify({ into, out }));
  assert.ok(into.step < .09 && out.step < .09, `in at most ${into.step.toFixed(3)} m a picture, at ${into.at.toFixed(2)} s; out ${out.step.toFixed(3)} m, at ${out.at.toFixed(2)} s`);
  assert.ok(into.foot < .2, `no foot jumps on the way in: ${into.foot.toFixed(3)} m a picture, at ${into.footAt.toFixed(2)} s`);
  assert.ok(into.under > .03 && out.under > .03, `the hips stay over the seat: ${into.under.toFixed(3)} and ${out.under.toFixed(3)} m`);
  if (!rim) return; // (the car's way in is hardly longer than the sitting down)
  assert.ok(into.off < .2, `they face the way they go, within ${into.off.toFixed(2)} rad`);
  assert.ok(into.stride[0] < -.4 && into.stride[1] > .4, `and step: one foot ${into.stride.map((x) => x.toFixed(2)).join(' to ')} m before the other`);
});

test('#11662: a chair is sat down on as before: its record says nothing of a walk, and its floor is the one they stand on', () => {
  assert.deepEqual(seatMoveFrom({ name: 'souls:sit', start: 0, ends: [SITS, 2 * SITS] }), { kind: 'sit', start: 0, contact: SITS, end: 2 * SITS });
  assert.deepEqual(seatMoveFrom({ name: 'souls:lie', start: 0, ends: [3e6, 4e6] }), { kind: 'lie', start: 0, contact: 3e6, end: 4e6 });
  assert.deepEqual(seatMoveFrom({ name: 'souls:sit', start: 0, ends: [3e6, 4e6], holds: [] }), { kind: 'sit', start: 0, contact: 3e6, end: 4e6 }, 'nor one climbed into by holds');
  assert.equal(onItsFloor({ samples: [{ at: 0, p: [0, 0, 0] }], seatMoves: [{ kind: 'sit', start: 0, contact: SITS, end: 2 * SITS, floor: 0 }] } as never, SITS / 2), 0);
});

test('#11662: a way in given up, on the walk or on the way down, goes back without a step up or down', () => {
  for (const [stand, floor, low] of [[0, -300, -700], [0, 380, 0]]) for (const cut of [1e6, 2.7e6]) {
    const move = seatMoveFrom({ name: 'souls:sit', start: 0, ends: [3e6, 3.6e6], run: 'r' })!, y = (t: number) => stand + (low - stand) * ease(Math.min(1, Math.max(0, (t < cut ? t : 2 * cut - t) / 3e6)));
    const samples = Array.from({ length: 140 }, (_, i) => ({ at: i * TICK_US, p: [0, y(i * TICK_US), 0] })), moves = [{ ...move, floor }], b = { samples, seatMoves: moves } as never; cutSeatMoves(moves, cut, 'r');
    let was = stand, most = 0; for (let t = 0; t < 139 * TICK_US; t += TICK_US / 2) { const at = positionAt(samples as never, t)![1] + onItsFloor(b, t); most = Math.max(most, Math.abs(at - was)); was = at; }
    assert.ok(most < 40, `given up after ${cut / 1e6} s beside a floor at ${floor}: ${most.toFixed(0)} mm in 25 ms`); assert.equal(was, stand);
  }
});
