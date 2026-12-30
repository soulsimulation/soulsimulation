// #11713: who sits down on a chair or a sofa lowers the body over the seat, not beside it. The world's records, through the page's own bridge,
// onto the real bodies.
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
import { V2Bridge, waysReady } from '../src/v2-engine/bridge.ts';
import { seededLooksReady } from '../src/v2-engine/take-bodies.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, IN = 2;
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await waysReady(); // (the page has them by the time somebody is at the seat)
await seededLooksReady(); // (else the first body's record names no look, and the later ones' do)
const us = (t: number) => T0 + Math.round(t * 1e6), um = (p: readonly number[]) => p.map((v) => Math.round(v * 1e6)), ease = (u: number) => u * u * (3 - 2 * u);
const turn = (rad: number) => [Math.round(Math.cos(rad / 2) * Q), 0, Math.round(Math.sin(rad / 2) * Q), 0];

/** Somebody walks up to `front` m before a seat (which is over 0, 0) and sits down on it. The way and its pace as the world has them
 *  (v2/crates/sim/src/slots, `glide_on`): eased, at least 0.6 s; it turns them to the seat's facing as the sit begins. `said`: how far apart its words of
 *  where they are come, s: live 0.2, in the history (whose chunks are a second long) at least 1, the first `late` s after they set out. */
export function sits(kind: string, slot: string, front: number, said = .05, late = 0) {
  const thing = JSON.parse(readFileSync(new URL(`../../../content/kinds/${kind}.json`, import.meta.url), 'utf8')), s = thing.slots[slot], [ax, , az] = s.at_mm.map((v: number) => v / 1000) as number[];
  const lasts = Math.max(.6, Math.ceil(1.5 * front / 1.4 * 20) / 20), contact = IN + lasts, facing = (s.yaw_mdeg ?? 0) / 180_000 * Math.PI, way = (u: number) => [0, 0, front * (1 - ease(u))];
  const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: turn(0), at: null };
  // (a body faces along its +x, a seat along its +z)
  const body = (at: number | null, p: readonly number[], rot: number, seated = false) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, rot: turn(seated ? rot : rot - Math.PI / 2), ...(seated ? { parent: 'w.5', slot: Object.keys(thing.slots).indexOf(slot) + 1 } : { parent: 'w.0', pos: um(p) }) });
  const samples: unknown[][] = [], b = new V2Bridge({ rulesVersion: 'seats/1' }, undefined, said < 1 ? 10 : 20), got = new Map<number, (typeof b.view.takes.chunks)[number]>();
  for (let u = 0; u <= 1 + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN - 1.5 + u), ...um([0, 0, front + 1.4 * (1 - u)])]);
  for (let u = 0; u < lasts - 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN + u), ...um(way(u / lasts))]);
  samples.splice(1, Math.round(late / .05)); for (let i = late ? 2 : 1; i < samples.length;) if ((samples[i][3] as number) - (samples[i - 1][3] as number) < said * 1e6 - 1) samples.splice(i, 1); else i++;
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${thing.kind}@1`, entry: Buffer.from(JSON.stringify(thing)) }, { ...world, id: 'w.5', kind: `${thing.kind}@1`, parent: 'w.0', origin: 'e_thing', pos: um([-ax, 0, -az]) }, body(null, [0, 0, front + 1.4], Math.PI)], removed: [] } } as never);
  for (let n = 0; n * PART < (contact + 2) * 1e6; n++) {
    const a = T0 + n * PART, z = a + PART, here = (t: number) => us(t) >= a && us(t) < z;
    b.receive({ t: 'part', p: { number: n, from: a, to: z, removed: [], samples: samples.filter(([, , , t]) => (t as number) >= a && (t as number) < z),
      moves: here(IN) ? [{ body: 'b.7', name: 'souls:sit', target: 'w.5', start: us(IN), ends: [us(contact), us(contact + .6)], run: 'r.1' }] : [],
      nodes: [...(here(IN) ? [body(null, said < 1 ? way(Math.min(1, ((z - T0) / 1e6 - .05 - IN) / lasts)) : (samples.filter((x) => (x[3] as number) < z).at(-1)!.slice(4) as number[]).map((v) => v / 1e6), facing)] : []), ...(here(contact) ? [body(us(contact), [0, 0, 0], facing, true)] : [])] } } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  return { got, contact };
}
/** Where the hips are drawn, 30 pictures a second. */
export async function* hipsOf(got: ReturnType<typeof sits>['got'], look: object, from: number, to: number) {
  const all = [...got.values()], people = new TakePeople(all[0].take as unknown as Take), humans = (people as unknown as { humans: HumanViews }).humans, set = humans.setFrame.bind(humans), gait = new RecordedGaitContinuity();
  people.setTemplates([await kit.template(look as never)]); humans.setFrame = (s, ...rest) => set(s.filter((p) => p.id.includes('b_7')).map((p) => JSON.parse(JSON.stringify(p, (k, v) => k === 'bodyModel' ? undefined : v)) as SampledHuman), ...rest); // the test's own body
  try {
    for (let s = from; s < to; s += 1 / 30) {
      const tick = (T0 + s * 1e6) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick)!; people.setTake(w.take as unknown as Take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick <= w.toTick).map((x) => x.take as unknown as Take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + s);
      const [view] = [...(humans as unknown as { views: Map<string, { rig: { model: THREE.Object3D } }> }).views.values()], [l, r] = legsOf({ model: view.rig.model } as never);
      yield l.upper.getWorldPosition(new THREE.Vector3()).add(r.upper.getWorldPosition(new THREE.Vector3())).multiplyScalar(.5);
    }
  } finally { people.dispose(); }
}
const LOOKS = { plain: { frame: 'fem', hair: 'bob', height: 1.7 }, tall: { frame: 'masc', height: 1.9 } };
/** Where one stands before it, and how far its front edge is before the seat's own point (the kinds' shapes), m. */
const SEATS = [['seating/chair', 'seat', .509, .185], ['seating/sofa', 'seat_2', .74, .275]] as const;
/** How the world tells where they are: every step, every 0.2 s (live), or once a second (the history), the last time before the sit or some way into it. */
const TOLD = [['every step', .05, 0], ['live', .2, 0], ['live, a little later', .2, .1], ...[0, .2, .4, .6, .8].map((late) => [`from the history, ${late} s on`, 1, late] as const)] as const;
for (const [kind, slot, front, edge] of SEATS) for (const [who, look] of Object.entries(LOOKS)) for (const [told, said, late] of TOLD) test(`onto the ${kind.slice(8)}, ${who}, ${told}: the hips come down over the seat, not beside it`, async (ctx) => {
  const b = sits(kind, slot, front, said, late), high: number[] = []; let was: THREE.Vector3 | null = null, step = 0, beside = Infinity;
  for await (const hips of hipsOf(b.got, look, b.contact - .8, b.contact + .8)) {
    if (was) step = Math.max(step, was.distanceTo(hips)); was = hips; high.push(hips.y);
    if (Math.hypot(hips.x, hips.z) > edge + .05) beside = Math.min(beside, hips.y); // (5 cm before the edge the back of the hips is over the seat)
  }
  const sunk = (high[0] - beside) / (high[0] - high.at(-1)!); ctx.diagnostic(JSON.stringify({ kind, who, told, sunk, step, down: high[0] - high.at(-1)! }));
  assert.ok(high[0] - high.at(-1)! > .2, 'they do sit down');
  assert.ok(sunk < .12, `${(sunk * 100).toFixed(0)} % of the way down before they are over the seat`);
  assert.ok(step < .09, `${step.toFixed(3)} m at most in a picture`);
});
