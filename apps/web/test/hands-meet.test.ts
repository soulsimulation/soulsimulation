// #8136: two who hold a hand, in a dance or side by side: their hands are in each other when the world's record has them touch, and stay so while the two
// dance, turn and walk; and the fingers of each lie on the other's hand, not past its wrist. Through the page's own bridge, on bodies of different heights.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { HumanViews, SampledHuman } from '../src/people/humans.ts';
import * as facingHold from '../src/people/facing-hold.ts';
import { TakePeople } from '../src/replay/take-replay.ts';
import { RecordedGaitContinuity } from '../src/replay/recorded-gait-continuity.ts';
import type { Take } from '../src/replay/take/types.ts';
import { palm, type Arm } from '../src/people/rig.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { seededLooksReady } from '../src/v2-engine/take-bodies.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';

const content = (file: string) => JSON.parse(readFileSync(new URL('../../../content/' + file, import.meta.url), 'utf8'));
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, START = 2, END = 9, WALK = [4, 7], PACE = 1.1;
const files = new URL('../public-assets/modular/humanoid/', import.meta.url), IDS = ['b.7', 'b.9'];
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
await seededLooksReady();
const us = (t: number) => T0 + Math.round(t * 1e6), turned = (rad: number) => [Math.round(Math.cos(rad / 2) * Q), 0, Math.round(Math.sin(rad / 2) * Q), 0];
type Window = { fromTick: number; toTick: number; take: Take };

/** Two who do `move` with each other from START to END: face to face, or side by side and walking a part of that time. */
function windows(move: string, apart: number, faced: boolean): Window[] {
  const place = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: turned(0), at: null }, um = (m: number) => Math.round(m * 1e6);
  const body = (i: number) => ({ ...place, id: IDS[i], kind: 'souls:body@1', soul: 'soul-' + i, name: 'N' + i, rot: turned(faced ? (i ? Math.PI / 2 : -Math.PI / 2) : 0), pos: [0, 0, um(i * apart)], parent: 'w.0' });
  const bridge = new V2Bridge({ rulesVersion: 'hands/1' }, undefined, 10), got = new Map<number, Window>(), touch = content(`moves/${move}.json`).phases.start_up_us;
  bridge.receive({ t: 'snapshot', s: { nodes: [place, body(0), body(1)], removed: [] } } as never);
  for (let n = 0; n * PART < (END + 3) * 1e6; n++) {
    const from = T0 + n * PART, to = from + PART, here = (t: number) => us(t) >= from && us(t) < to;
    const does = (i: number) => ({ body: IDS[i], name: `souls:${move}`, start: us(START), ends: [us(START) + touch, Number.MAX_SAFE_INTEGER], run: `r.${i}.1`, target: IDS[1 - i] });
    const moves = [...(here(START) ? [does(0), does(1)] : []), ...(here(END) ? [0, 1].map((i) => ({ ...does(i), ended: { at: us(END), why: 'done' } })) : [])];
    const samples = faced ? [] : Array.from({ length: PART / TICK_US }, (_, k) => from + (k + 1) * TICK_US).filter((at) => at > us(WALK[0]) && at <= us(WALK[1])).flatMap((at) => IDS.map((id, i) => [id, 'w.0', null, at, um(PACE * ((at - T0) / 1e6 - WALK[0])), 0, um(i * apart)]));
    bridge.receive({ t: 'part', p: { number: n, from, to, removed: [], samples, nodes: [], moves } } as never);
    for (const c of bridge.view.takes.chunks) got.set(c.fromTick, c as never);
  }
  return [...got.values()];
}

for (const [what, move, apart, faced] of [['dance hand in hand', 'dance_hand_in_hand', content('kinds/together/partner_dance.json').roles.other.places.row_mm / 1000, true], ['hold hands and walk', 'hold_hand', .58, false], ['hold hands face to face', 'hold_hand', .6, true]] as const)
  for (const heights of [[1.75, 1.75], [1.95, 1.55], [1.55, 1.95]]) test(`two who ${what}, ${heights.join(' m and ')} m: their hands are in each other from the moment the world has them touch`, async () => {
    const all = windows(move, apart, faced), people = new TakePeople(all[0].take), humans = (people as unknown as { humans: HumanViews }).humans, gait = new RecordedGaitContinuity(), set = humans.setFrame.bind(humans);
    const bodies = new Map(await Promise.all(heights.map(async (height, i) => ['' + i, await kit.template({ frame: i ? 'fem' : 'masc', height } as never)] as const)));
    people.setTemplates([bodies.get('0')!]); people.setBodyTemplates(bodies); humans.facingHold = facingHold;
    const wears = (p: SampledHuman) => JSON.parse(JSON.stringify(p, (k, v) => k === 'bodyModel' ? undefined : v && typeof v === 'object' && 'activity' in v && 'p' in v ? { ...v, bodyModel: undefined } : v)) as SampledHuman;
    humans.setFrame = (s, ...rest) => set(s.map((p) => ({ ...wears(p), bodyModel: p.id.includes('_7') ? '0' : '1' })), ...rest);
    const touch = content(`moves/${move}.json`).phases.start_up_us / 1e6; let gap = 0, when = 0, past = Infinity, walked = 0;
    try {
      for (let n = 0, t = START - .3; t < END; t = START - .3 + ++n / 30) {
        const tick = us(t) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick)!;
        people.setTake(w.take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick <= w.toTick).map((x) => x.take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + t);
        if (t < START + touch) continue;
        const views = [...(humans as unknown as { views: Map<string, { arms: Arm[]; handHold: { hand: string }; cur: { p: number[] } }> }).views.values()];
        const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()), hands = views.map((v) => { const arm = v.arms.find((a) => (a.side > 0 ? 'left' : 'right') === v.handHold.hand)!; return { palm: palm(arm, new THREE.Vector3()), wrist: at(arm.hand), tip: at(arm.fingers[7]) }; });
        const d = hands[0].palm.distanceTo(hands[1].palm); if (d > gap) { gap = d; when = t - START; } walked = views[0].cur.p[0];
        // how far along the other's hand, from its wrist to its fingers, the middle fingertip of each lies
        [0, 1].forEach((i) => { const a = hands[i], b = hands[1 - i]; past = Math.min(past, a.tip.clone().sub(b.wrist).dot(b.palm.clone().sub(b.wrist).normalize())); });
      }
    } finally { people.dispose(); }
    if (process.env.HG_DEBUG) console.log(what, heights.join(), { gap, when, past });
    assert.ok(faced || walked > 3, `they walked ${walked.toFixed(1)} m`);
    assert.ok(gap <= .06, `the two palms are ${(gap * 100).toFixed(0)} cm apart ${when.toFixed(2)} s in; the world has them touch from ${touch} s on`);
    assert.ok(past >= 0, `a fingertip lies ${(-past * 100).toFixed(1)} cm past the other's wrist, up its arm`);
  });
