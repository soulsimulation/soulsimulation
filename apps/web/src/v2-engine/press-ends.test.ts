// #11307: who presses a thing beside or behind them turns to it and back as fast as any standing body turns, never in one picture, whatever
// small gesture of standing idle they are in. The world's records go through the page's own bridge, takes and people onto the drawn
// bodies, as the live page draws them.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { V2Bridge } from './bridge.ts';
import { TURN_RATE } from './takes.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { HumanViews, setHumanGround, type SampledHuman } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';
import { HumanoidKit } from '../humanoid/compose.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, rot = [Q, 0, 0, 0] as const, FIRST = 3, EVERY = 0.7;
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
const phases = (move: string) => { let at = 0; return Object.values((JSON.parse(readFileSync(new URL(`../../../../content/moves/${move}.json`, import.meta.url), 'utf8')) as { phases: Record<string, number> }).phases).map((us) => at += us); };
const thing = { format: 'souls-entry/1', kind: 'fixture:panel', owner: 'thing', points: { button: { role: 'grip', at_mm: [0, 1000, 0] } } };

/** Where the thing stands, m: an arm's length off, turned `side` rad from where the body faces. */
const placeOf = (side: number) => new THREE.Vector3(0.45 * Math.cos(side), 0, 0.45 * Math.sin(side));
/** The takes of one who stands idle since T0 and does `move` at the thing, `begins` s later, with a hand (1 left, 2 right). */
function takesOf(move: string, begins: number, hand: 1 | 2, side: number) {
  const b = new V2Bridge({ rulesVersion: 'press-ends/1' }), node = (id: string, parent: string | null, kind: string, extra = {}) => ({ id, parent, kind, pos: [0, 0, 0], slot: null, rot, at: null, ...extra }), start = T0 + Math.round(begins * 1e6);
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1'), node('w.k', null, 'souls:kind@1', { defines: 'fixture:panel@1', entry: new TextEncoder().encode(JSON.stringify(thing)) }),
    node('t.1', 'w.0', 'fixture:panel@1', { pos: placeOf(side).toArray().map((v) => Math.round(v * 1e6)), origin: 'e_panel' }), node('b.7', 'w.0', 'souls:body@1', { soul: 'soul-7', name: 'Ada' })], removed: [] } } as never);
  const got = new Map<number, Take>();
  for (let n = 0; n < 2 * (begins + 4); n++) {
    const from = T0 + n * PART, here = start >= from && start < from + PART;
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples: [], nodes: [], moves: here ? [{ body: 'b.7', name: `souls:${move}`, start, ends: phases(move).map((us) => start + us), target: 't.1', contact: 'button', run: 'm1', limbs: [hand === 1 ? 'souls:hand-left' : 'souls:hand-right'] }] : [] } } as never);
    for (const c of b.view.takes.chunks as unknown as { fromTick: number; take: Take }[]) got.set(c.fromTick, c.take);
  }
  return [...got.values()].sort((x, y) => x.startTick - y.startTick);
}
/** The farthest a hand goes in one picture once it has touched, m, 60 a second, to well after the move, and when, s after it began; how near the thing it came. */
function farthest(template: Awaited<ReturnType<typeof kit.template>>, move: string, begins: number, hand: 1 | 2, side: number) {
  const button = placeOf(side).setY(1), out = phases(move)[0] / 1e6, takes = takesOf(move, begins, hand, side), people = new TakePeople(takes[0]), views = (people as unknown as { humans: HumanViews }).humans, set = views.setFrame.bind(views);
  views.setFrame = (s, ...rest) => set(s.map(({ bodyModel: _, ...p }) => p as SampledHuman), ...rest); people.setTemplates([template]);
  let most = 0, when = 0, near = 9, was: THREE.Vector3[] = [];
  try {
    for (let s = begins - 0.3; s < begins + 2.5; s += 1 / 60) {
      const tick = (T0 + s * 1e6) / 50_000, take = takes.find((x) => x.startTick <= tick && tick < x.startTick + x.ticks)!;
      people.setTake(take); people.setWaterHistory(takes.filter((x) => x.startTick < take.startTick)); people.show((tick - take.startTick) * 0.05, T0 / 1e6 + s);
      const palms = (Object.values(views.bones())[0] as unknown as { arms: { palm: [number, number, number] }[] }).arms.map((a) => new THREE.Vector3(...a.palm));
      palms.forEach((p, i) => { near = Math.min(near, p.distanceTo(button)); if (was[i] && s > begins + out && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s - begins]; }); was = palms;
    }
  } finally { people.dispose(); }
  return { most, when, near };
}
/** How far off the thing stands from where the body faces, rad: ahead, beside and behind. */
const SIDES = [0, 1.1, -1.1, 2, -2.8];
/** The farthest a hand goes in one picture, m, as in wave-reads.test.ts. */
const ONE_FRAME = 0.13;
for (const [size, look] of [['small', { frame: 'fem', hair: 'short', height: 1.5 }], ['tall', { frame: 'masc', height: 1.95 }]] as const) for (const move of ['press', 'slide']) test(`#11307: ${size}, ${move}: the hand comes back without a jump, whatever idle gesture it finds and however far the body turned`, async () => {
  setHumanGround(() => 0);
  try {
    const template = await kit.template(look), all = Array.from({ length: 20 }, (_, i) => FIRST + i * EVERY).map((begins, i) => ({ begins, side: SIDES[i % SIDES.length], ...farthest(template, move, begins, i % 2 ? 1 : 2, SIDES[i % SIDES.length]) }));
    if (process.env.SHOW) for (const x of all) console.log(size, move, x.begins.toFixed(1), 'side', x.side, 'most', x.most.toFixed(3), 'at', x.when.toFixed(2), 'near', x.near.toFixed(2));
    assert(all.every((x) => x.near < 0.2), 'the hand is at the thing'); const worst = all.reduce((a, b) => (b.most > a.most ? b : a));
    assert(worst.most < ONE_FRAME, `begun after ${worst.begins.toFixed(1)} s of standing, the hand goes ${(worst.most * 100).toFixed(0)} cm in one picture, ${worst.when.toFixed(2)} s into the ${move}`);
  } finally { setHumanGround(null); }
});
/** The most a body turns in one tick of the page's records, rad: an eased turn at its middle (takes.ts), a little over for the grid. */
const ONE_TICK = 1.5 * TURN_RATE * 0.05 + 0.02;
for (const side of [1.1, 2, -2.8]) test(`#11307: who slides a thing ${side} rad beside them faces it as the hand touches, and turns neither way in one tick`, () => {
  const begins = 4, takes = takesOf('slide', begins, 2, side), touches = phases('slide')[0] / 1e6, apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b)));
  const yaw = Array.from({ length: 120 }, (_, k) => { const tick = T0 / 50_000 + k, x = takes.find((q) => q.startTick <= tick && tick < q.startTick + q.ticks)!; return Object.values(sampleTake(x, (tick - x.startTick) * 0.05).entities)[0].yaw as number; });
  const contact = Math.ceil((begins + touches) * 20), step = yaw.map((y, k) => k ? apart(y, yaw[k - 1]) : 0);
  assert(apart(yaw[contact], side) < 0.02, 'it faces the thing when the hand is there'); assert(apart(yaw.at(-1)!, 0) < 0.02, 'and stands as before in the end');
  const out = Math.max(...step.slice(0, contact + 1)), back = Math.max(...step.slice(contact + 1)), hurried = Math.max(1, Math.abs(side) / touches / TURN_RATE);
  assert(back < ONE_TICK, `it turns back ${back.toFixed(2)} rad in one tick`); assert(out < ONE_TICK * hurried, `it turns to it ${out.toFixed(2)} rad in one tick`);
});
