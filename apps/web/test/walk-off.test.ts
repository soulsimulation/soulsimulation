// #12094: whoever walks off as an act ends lowers their arms along an even way: from the act's last second to well into the walk, sixty pictures
// a second and none left out, through the page's own bridge, on the kit's bodies. The legs and the body's place are the walk's own.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { HumanViews, SampledHuman } from '../../../mars/viewer/app/engine-view/humans.ts';
import * as facingHold from '../../../mars/viewer/app/engine-view/facing-hold.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import { RecordedGaitContinuity } from '../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
import { palm } from '../../../mars/viewer/app/engine-view/rig.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { seededLooksReady } from '../src/v2-engine/take-bodies.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, START = 3, END = 6, LAST = 10, PACE = 1.2;
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await seededLooksReady();
const us = (t: number) => T0 + Math.round(t * 1e6);

type Act = { move?: string; pair?: boolean; sips?: boolean };
/** One (or two, hand in hand) who does an act up to END and walks off `after` seconds later (null: stays). `sips`: broken off with the cup at the mouth. */
function windows({ move, pair, sips }: Act, after: number | null): { fromTick: number; toTick: number; take: Take }[] {
  const kind = 'souls:humanoid@1', family = { kind, resources: [{ name: 'souls:hand-left', class: 2, slot: 1 }, { name: 'souls:hand-right', class: 2, slot: 2 }] };
  const place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null }, quarter = 759250125;
  const body = (id: string, z: number, rot: number[]) => ({ ...place, id, kind, soul: `soul-${id}`, name: id, parent: 'w.0', pos: [0, 0, z], rot });
  const bridge = new V2Bridge({ rulesVersion: 'walk/1' }, undefined, 10), got = new Map<number, { fromTick: number; toTick: number; take: Take }>(), samples: [string, string, null, number, number, number, number][] = [];
  if (after !== null) for (let u = 0; END + after + u < LAST; u += .05) samples.push(['b.7', 'w.0', null, us(END + after + u), 0, 0, -Math.round(PACE * u * 1e6)]);
  bridge.receive({ t: 'snapshot', s: { nodes: [{ ...place, family }, body('b.7', 0, pair ? [quarter, 0, -quarter, 0] : [Q, 0, 0, 0]), ...(pair ? [body('b.9', 600_000, [quarter, 0, quarter, 0])] : []), ...(sips ? [{ ...place, id: 'c.1', kind: 'eden:cup_of_coffee@1', parent: 'b.7', slot: 2 }] : [])], removed: [] } } as never);
  const moves = !move ? [] : sips ? [{ body: 'b.7', name: move, target: 'c.1', limbs: ['souls:hand-right', 'souls:voice'], contact: 'rim', start: us(END - 1.4), ends: [us(END - .6), us(END + .6), us(END + 1.2)], run: 'r.1' }]
    : [['b.7', 'b.9'], ...(pair ? [['b.9', 'b.7']] : [])].map(([who, other], i) => ({ body: who, name: move, start: us(START), ends: [us(START + .6), pair ? Number.MAX_SAFE_INTEGER : us(END)], run: `r.${i}`, ...(pair ? { target: other } : {}) }));
  for (let n = 0; n * PART < LAST * 1e6; n++) {
    const from = T0 + n * PART, to = from + PART, here = (at: number) => at >= from && at < to;
    bridge.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: samples.filter((s) => here(s[3])), nodes: [],
      moves: [...moves.filter((m) => here(m.start)), ...(pair || sips) && here(us(END)) ? moves.map((m) => ({ ...m, ended: { at: us(END), how: sips ? 'cancelled' : 'done' } })) : []] } } as never);
    for (const c of bridge.view.takes.chunks) got.set(c.fromTick, c as never);
  }
  return [...got.values()];
}
type Row = { t: number; act: string; hands: THREE.Vector3[]; feet: THREE.Vector3[] };
/** Every picture from half a second before the end: palms and feet from the body's own place. */
async function drawn(act: Act, after: number | null, frame = 'masc', from = END - .5, to = END + 2): Promise<Row[]> {
  const all = windows(act, after), people = new TakePeople(all[0].take), humans = (people as unknown as { humans: HumanViews }).humans, gait = new RecordedGaitContinuity(), set = humans.setFrame.bind(humans), out: Row[] = [];
  people.setTemplates([await kit.template({ frame, height: 1.7 } as never)]); humans.facingHold = facingHold;
  // (the context is one object for as long as the page keeps what it drew: copied, nothing would be kept)
  humans.setFrame = (s, ...rest) => set(s.map((p) => { const one = JSON.parse(JSON.stringify(p, (k, v) => k === 'bodyModel' ? undefined : v)) as SampledHuman; if (p.clipOrigin) one.clipOrigin!.context = p.clipOrigin.context; return one; }), ...rest);
  try {
    for (let n = 0, t = from; t < to; t = from + ++n / 60) {
      const tick = us(t) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick); assert.ok(w, `a window at ${t}`);
      people.setTake(w.take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick <= w.toTick).map((x) => x.take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + t);
      const v = (humans as unknown as { views: Map<string, { activity: string; arms: Parameters<typeof palm>[0][]; legs: { foot: THREE.Object3D }[]; rig: { holder: THREE.Object3D } }> }).views.get('v2_b_7_b')!, h = v.rig.holder; h.updateMatrixWorld(true);
      out.push({ t: t - END, act: v.activity, hands: v.arms.map((a) => h.worldToLocal(palm(a, new THREE.Vector3()))), feet: v.legs.map((l) => h.worldToLocal(l.foot.getWorldPosition(new THREE.Vector3()))) });
    }
  } finally { people.dispose(); }
  return out;
}
const steps = (rows: Row[], of: 'hands' | 'feet') => rows.slice(1).map((r, i) => Math.max(...r[of].map((p, k) => p.distanceTo(rows[i][of][k]))));

const ACTS: Record<string, Act> = { 'a dance': { move: 'souls:dance' }, 'a dance hand in hand': { move: 'souls:dance_hand_in_hand', pair: true }, 'a wave': { move: 'souls:wave' }, 'a cheer': { move: 'souls:cheer' }, 'a point': { move: 'souls:point' }, 'a stretch': { move: 'souls:stretch' } };
for (const frame of ['masc', 'fem']) for (const [name, act] of Object.entries(ACTS)) test(`${frame}: ${name}: whoever walks off as it ends lowers their arms evenly, their feet as in any walk`, async (ctx) => {
  const stays = Math.max(...steps(await drawn(act, null, frame), 'hands'));
  for (const after of frame === 'masc' ? [0, .1, .3, .5] : [0, .3]) {
    const rows = await drawn(act, after, frame), way = steps(rows, 'hands'), most = Math.max(...way), own = await drawn({}, after, frame);
    const jerk = Math.max(...way.slice(1, -1).map((d, i) => d - 1.5 * Math.max(way[i], way[i + 2]))), from = rows.findIndex((r) => r.t > after + .005);
    const feet = Math.max(...rows.slice(from).map((r, i) => Math.max(...r.feet.map((p, k) => p.distanceTo(own[from + i].feet[k])))));
    ctx.diagnostic(`${after} s after its end: ${(most * 100).toFixed(1)} cm in a picture, ${(stays * 100).toFixed(1)} for one who stays; jerk ${(jerk * 100).toFixed(1)}; feet ${(feet * 100).toFixed(1)} off a plain walk's`);
    assert.ok(rows.some((r) => r.act === 'walk'), 'it walks');
    assert.ok(most <= Math.max(.12, stays * 1.05), `${after}: ${most} m in a picture, ${stays} for one who stays`);
    assert.ok(jerk < .02, `${after}: one picture ${jerk} m beyond those beside it`);
    // (straight out of a dance or a cheer the walk's own start still has a little of their legs)
    if (rows.some((r) => r.act === 'idle')) assert.ok(feet < .002, `${after}: feet ${feet} m off a plain walk's`);
  }
});
