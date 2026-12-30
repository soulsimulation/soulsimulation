// #12068: a dance, alone or hand in hand, begins and ends without a cut: from half a second before its first picture to well after its last, sixty
// a second, no hand goes farther in one than an arm's ordinary way from one pose into the next, and none stands out from those round it. Through
// the page's own bridge, on the kit's bodies, some of them in an idle gesture as it begins (b.44, b.5, b.31, b.2).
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

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, START = 3, END = 7;
/** How far apart the two stand, m: who dances as the entry of the partner dance says, who holds a hand as ever. */
const APART = JSON.parse(readFileSync(new URL('../../../content/kinds/together/partner_dance.json', import.meta.url), 'utf8')).roles.other.places.row_mm / 1000, HELD = .6;
/** The most a palm goes in 1/60 s (m): an arm coming down from the head into the dance, as in a dance alone. A cut was .38 to .64. */
const MOST = .15;
/** How much farther than in the picture before or after it (m): a sweep grows by 2 cm at most from one to the next. */
const OUT = .04;
const files = new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await seededLooksReady();
const us = (t: number) => T0 + Math.round(t * 1e6), turned = (rad: number) => [Math.round(Math.cos(rad / 2) * Q), 0, Math.round(Math.sin(rad / 2) * Q), 0];

/** Two, face to face, who do `move` from START to END, as the page's windows say it. */
function windows(ids: [string, string], move: string, pair: boolean): { fromTick: number; toTick: number; take: Take }[] {
  const place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: turned(0), at: null };
  const body = (i: number) => ({ ...place, id: ids[i], kind: 'souls:body@1', soul: 'soul-' + i, name: 'N' + i, rot: turned(i ? Math.PI / 2 : -Math.PI / 2), pos: [0, 0, i * Math.round((move.endsWith('dance_hand_in_hand') ? APART : HELD) * 1e6)], parent: 'w.0' });
  const bridge = new V2Bridge({ rulesVersion: 'dance/1' }, undefined, 10), got = new Map<number, { fromTick: number; toTick: number; take: Take }>();
  bridge.receive({ t: 'snapshot', s: { nodes: [place, body(0), body(1)], removed: [] } } as never);
  for (let n = 0; n * PART < (END + 5) * 1e6; n++) {
    const from = T0 + n * PART, to = from + PART, here = (t: number) => us(t) >= from && us(t) < to;
    const does = (i: number) => ({ body: ids[i], name: move, start: us(START), ends: [us(START + .6), pair ? Number.MAX_SAFE_INTEGER : us(END)], run: `r.${i}.1`, ...(pair ? { target: ids[1 - i] } : {}) });
    const moves = [...(here(START) ? [does(0), does(1)] : []), ...(pair && here(END) ? [0, 1].map((i) => ({ ...does(i), ended: { at: us(END), why: 'done' } })) : [])];
    bridge.receive({ t: 'part', p: { number: n, from, to, removed: [], samples: [], nodes: [], moves } } as never);
    for (const c of bridge.view.takes.chunks) got.set(c.fromTick, c as never);
  }
  return [...got.values()];
}

for (const [what, move, pair] of [['hand in hand', 'souls:dance_hand_in_hand', true], ['alone', 'souls:dance', false], ['no dance: a hand held', 'souls:hold_hand', true]] as const)
  for (const ids of [['b.7', 'b.9'], ['b.44', 'b.5'], ['b.12', 'b.31'], ['b.2', 'b.3']] as [string, string][]) test(`${what} (${ids.join(', ')}): no picture cuts, from before it begins to after it has ended`, async () => {
    const all = windows(ids, move, pair), people = new TakePeople(all[0].take), humans = (people as unknown as { humans: HumanViews }).humans, gait = new RecordedGaitContinuity(), set = humans.setFrame.bind(humans);
    people.setTemplates([await kit.template({ frame: 'masc', height: 1.75 } as never), await kit.template({ frame: 'fem', height: 1.65 } as never)]);
    humans.facingHold = facingHold; humans.setFrame = (s, ...rest) => set(s.map((p) => JSON.parse(JSON.stringify(p, (k, v) => k === 'bodyModel' ? undefined : v)) as SampledHuman), ...rest);   // (the two bodies given above, also where a fade starts from)
    const ways = new Map<string, number[]>(), was = new Map<string, THREE.Vector3>(), times: number[] = [], did = new Set<string>();
    try {
      for (let n = 0, t = START - .5; t < END + 4.5; t = START - .5 + ++n / 60) {
        const tick = us(t) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick); assert.ok(w, `a window at ${t}`);
        people.setTake(w.take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick <= w.toTick).map((x) => x.take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + t);
        times.push(t);
        for (const v of (humans as unknown as { views: Map<string, { activity: string; arms: Parameters<typeof palm>[0][]; rig: { holder: THREE.Object3D } }> }).views.values()) {
          v.rig.holder.updateMatrixWorld(true); did.add(v.activity);
          v.arms.forEach((a, k) => { const key = v.rig.holder.name + k, p = palm(a, new THREE.Vector3()), q = was.get(key); (ways.get(key) ?? ways.set(key, []).get(key)!).push(q ? p.distanceTo(q) : 0); was.set(key, p); });
        }
      }
    } finally { people.dispose(); }
    assert.equal(ways.size, 4); assert.equal(did.has('dance'), what !== 'no dance: a hand held');
    for (const [key, way] of ways) way.forEach((d, i) => {
      const beside = Math.max(way[i - 1] ?? 0, way[i + 1] ?? 0);
      assert.ok(d <= MOST && d - beside <= OUT, `${key}: ${(d * 100).toFixed(0)} cm in the picture at ${(times[i] - START).toFixed(2)} s (it lasts ${END - START} s), ${(beside * 100).toFixed(0)} in the one beside it`);
    });
  });
