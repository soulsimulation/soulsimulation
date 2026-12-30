// #12076: whoever goes down a slope seated has the legs along it, over it and near it, all the way from the top to the foot, and sits there with
// the feet on the ground. The world's records of the slide (its own entry), through the page's own bridge, onto the real bodies.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { HumanViews, SampledHuman } from '../../../mars/viewer/app/engine-view/humans.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import { RecordedGaitContinuity } from '../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { bodySlotsOf, seededLooksReady } from '../src/v2-engine/take-bodies.ts';
import { feetTimes, seated, waysDown } from '../../../mars/viewer/app/engine-view/foot-points.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, SIT = 2, THERE = 2.6, GOES = 3.2;
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await seededLooksReady();
const us = (t: number) => T0 + Math.round(t * 1e6), um = (p: readonly number[]) => p.map((v) => Math.round(v * 1e6)), ease = (u: number) => u * u * (3 - 2 * u);
const turn = (rad: number) => [Math.round(Math.cos(rad / 2) * Q), 0, Math.round(Math.sin(rad / 2) * Q), 0];
const read = (kind: string) => JSON.parse(readFileSync(new URL(`../../../content/kinds/${kind}.json`, import.meta.url), 'utf8'));
const slide = read('play/slide'), [top, foot] = [slide.slots.top, slide.slots.foot].map((s) => s.at_mm.map((v: number) => v / 1000) as number[]);
const lasts = Math.ceil(1.5 * Math.hypot(...top.map((v, i) => foot[i] - v)) / 1.4 * 20) / 20, DOWN = GOES + lasts;

/** Somebody sits down at the top and goes on, seated, to the foot, as the world records it: in the top's place until they are in the one below. */
function goesDown() {
  const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: turn(0), at: null };
  const body = (at: number | null, slot: number | null, p: readonly number[] = [0, 0, 0]) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, rot: turn(slot ? 0 : -Math.PI / 2), pos: um(p), parent: slot ? 'w.5' : 'w.0', slot });
  const b = new V2Bridge({ rulesVersion: 'slopes/1' }, undefined, 10), got = new Map<number, (typeof b.view.takes.chunks)[number]>(), samples: unknown[][] = [], deck = [0, 1.62, -.8];
  for (let t = SIT - 1; t < THERE - 1e-6; t += .05) { const u = ease(Math.max(0, (t - SIT) / (THERE - SIT))); samples.push(['b.7', 'w.0', null, us(t), ...um(deck.map((v, i) => v + (top[i] - v) * u))]); }
  for (let t = GOES; t < DOWN - 1e-6; t += .05) samples.push(['b.7', 'w.5', 1, us(t), ...um(top.map((v, i) => (foot[i] - v) * ease((t - GOES) / lasts)))]);
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${slide.kind}@1`, entry: Buffer.from(JSON.stringify(slide)) }, { ...world, id: 'w.5', kind: `${slide.kind}@1`, parent: 'w.0', origin: 'e_thing' }, body(null, null, deck)], removed: [] } } as never);
  for (let n = 0; n * PART < (DOWN + 2) * 1e6; n++) {
    const a = T0 + n * PART, z = a + PART, here = (t: number) => us(t) >= a && us(t) < z, sit = (start: number, contact: number, run: string) => here(start) ? [{ body: 'b.7', name: 'souls:sit', target: 'w.5', start: us(start), ends: [us(contact), us(contact + .6)], run }] : [];
    b.receive({ t: 'part', p: { number: n, from: a, to: z, removed: [], samples: samples.filter(([, , , t]) => (t as number) >= a && (t as number) < z), moves: [...sit(SIT, THERE, 'r.1'), ...sit(GOES, DOWN, 'r.2')], nodes: [...(here(THERE) ? [body(us(THERE), 1)] : []), ...(here(DOWN) ? [body(us(DOWN), 2)] : [])] } } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  return got;
}
type Seen = { t: number; legs: THREE.Vector3[]; ankles: THREE.Vector3[] };
/** Every point of the legs' skin, 30 pictures a second. */
async function* legsOf(got: ReturnType<typeof goesDown>, look: object, from: number, to: number): AsyncGenerator<Seen> {
  const all = [...got.values()], people = new TakePeople(all[0].take as unknown as Take), humans = (people as unknown as { humans: HumanViews }).humans, set = humans.setFrame.bind(humans), gait = new RecordedGaitContinuity();
  people.setTemplates([await kit.template(look as never)]); humans.setFrame = (s, ...rest) => set(s.filter((p) => p.id.includes('b_7')).map((p) => JSON.parse(JSON.stringify(p, (k, v) => k === 'bodyModel' ? undefined : v)) as SampledHuman), ...rest); // the test's own body
  try {
    for (let t = from; t < to; t += 1 / 30) {
      const tick = (T0 + t * 1e6) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick)!; people.setTake(w.take as unknown as Take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick <= w.toTick).map((x) => x.take as unknown as Take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + t);
      const [{ rig: { holder } }] = [...(humans as unknown as { views: Map<string, { rig: { holder: THREE.Object3D } }> }).views.values()], legs: THREE.Vector3[] = []; holder.updateMatrixWorld(true);
      holder.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh) return; const { position, skinIndex: J, skinWeight: W } = m.geometry.attributes;
        for (let i = 0; i < position.count; i += 3) { let k = 0; for (let j = 1; j < 4; j++) if (W.getComponent(i, j) > W.getComponent(i, k)) k = j; if (/^(LowerLeg|Foot|Toe)/.test(m.skeleton.bones[J.getComponent(i, k)].name)) legs.push(m.getVertexPosition(i, new THREE.Vector3()).applyMatrix4(m.matrixWorld)); } });
      yield { t, legs, ankles: ['FootL', 'FootR'].map((n) => holder.getObjectByName(n)!.getWorldPosition(new THREE.Vector3())) };
    }
  } finally { people.dispose(); }
}
/** The chute as its entry draws it: how far a point is over its surface, and whether it is between its ends. */
const chute = slide.looks.shape.shapes.filter((s: { tint: string }) => s.tint === 'chute').sort((a: { size: number[] }, b: { size: number[] }) => b.size[0] - a.size[0])[0], tilt = chute.pitch / 180_000 * Math.PI;
const over = (p: THREE.Vector3) => { const y = p.y - chute.at[1] / 1000, z = p.z - chute.at[2] / 1000; return { up: y * Math.cos(tilt) + z * Math.sin(tilt) - chute.size[1] / 2000, on: Math.abs(z * Math.cos(tilt) - y * Math.sin(tilt)) < chute.size[2] / 2000 }; };

const LOOKS = { small: { frame: 'fem', height: 1.5 }, middle: { frame: 'masc', height: 1.75 }, tall: { frame: 'masc', height: 2 }, 'with a backpack': { frame: 'fem', height: 1.7, bag: 'backpack' } };
const got = goesDown();
for (const [who, look] of Object.entries(LOOKS)) test(`down the slide, ${who}: the legs lie along the chute, then the feet stand on the ground`, async (ctx) => {
  let under = 0, high = 0, step = 0, low = Infinity, least = Infinity, seen = 0; let was: Seen | null = null;
  for await (const s of legsOf(got, look, THERE + .5, DOWN + 1.5)) {
    if (was) step = Math.max(step, ...s.ankles.map((a, i) => a.distanceTo(was!.ankles[i]))); was = s;
    least = Math.min(least, ...s.legs.map((p) => p.y));
    const at = s.legs.map(over).filter((x) => x.on).map((x) => x.up); if (at.length && s.t < DOWN) under = Math.min(under, ...at);
    if (at.length === s.legs.length) { seen++; high = Math.max(high, Math.min(...at)); } // (all of both legs between its ends)
    if (s.t > DOWN + 1) low = Math.min(low, ...s.legs.map((p) => p.y));
  }
  ctx.diagnostic(JSON.stringify({ who, under, high, step, low, least, seen }));
  assert.ok(under > -.04, `${(-under * 100).toFixed(1)} cm of a leg is under the chute's surface`);
  assert.ok(seen > 30 && high < .03, `the legs are ${(high * 100).toFixed(1)} cm over the chute (${seen} pictures)`);
  assert.ok(least > -.03, `a sole is ${(-least * 100).toFixed(1)} cm under the ground`);
  assert.ok(step < .16, `an ankle goes ${(step * 100).toFixed(0)} cm in one picture`);
  assert.ok(Math.abs(low) < .03, `at the foot the soles are ${(low * 100).toFixed(1)} cm over the ground`);
});
test('only a place that a form goes on from, seated and down, slopes away', () => {
  const down = (kind: string) => { const e = read(kind); return Object.fromEntries(waysDown(e, bodySlotsOf(e)).map((p) => [Object.keys(e.slots)[p.row[0] - 1], p.down?.map(Math.round)])); };
  assert.deepEqual(down('play/slide'), { top: [816, -458, 330, -1640], foot: undefined });
  for (const kind of ['exercise/exercise_chair', 'seating/chair', 'seating/sofa', 'vehicles/bicycle']) assert.ok(Object.values(down(kind)).every((x) => x === undefined), kind);
});
test('one twice as large goes on to a place twice as far down, and a leg is as long as before', () => {
  const [{ down }] = waysDown(slide, bodySlotsOf(slide)), [once, twice] = [1, 2].map((k) => seated({ height: 1640 * k } as { height: number; pedals?: { at: number[][]; floor?: number } } as never, 1200, down, k, 1640 * k) as { height: number; pedals: { at: number[][]; floor: number } });
  assert.deepEqual([once.height, twice.height, once.pedals.floor, twice.pedals.floor], [330, 660, 0, 0]);
  for (const s of [once, twice]) assert.deepEqual(s.pedals.at.map(([ahead, up]) => [ahead, up - s.height / 1000].map((v) => Math.round(v * 1000))), [[816, -458], [816, -458]]);
});
test('who is stopped on the way down keeps the feet on the slope', () => {
  const at: [[number, number, number], [number, number, number]] = [[.8, 0, -.1], [.8, 0, .1]], down = { kind: 'sit', start: 5e6, contact: 7e6, land: 7.6e6 }, when = (m: object, t: number) => { const f = feetTimes({ at }, m as typeof down, t * 1e6)!; return [f.since, f.until]; };
  assert.deepEqual(when(down, 6), [0, 6.6e6]); assert.deepEqual(when({ ...down, cut: 6e6 }, 6.1), [0, undefined]); assert.deepEqual(when({ ...down, kind: 'rise' }, 6), [0, 5e6]);
});
