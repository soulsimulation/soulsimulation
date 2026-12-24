// A Soul that stands in an idle gesture (folded arms, a hand at the hair) and walks off lets go of it over 1.4 s, on the arms alone. The new
// engine's parts are half a second long, so its walk begins two or three parts before the gesture is gone. The world's records go through the
// page's own bridge, takes and people onto the real rigs: live, looking back, and on a page that has just opened.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { V2Bridge } from './bridge.ts';
import { seededLooksReady } from './take-bodies.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { HumanViews, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';

await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 60, OFF = T0 + 10_000_000;
const BODY = 'souls:humanoid@1', family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'gesture-out-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}
type Chunk = { fromTick: number; toTick: number; take: Take };
/** A body that has stood since the world began walks off `into` µs into a part and stops after `walks[0]` µs, stands for `walks[1]`, walks for
 *  `walks[2]` and so on. `ticks`: how long the page's own parts are (looking back: a second). */
function chunksOf(into: number, walks: readonly number[] = [6_000_000], ticks = 10): Chunk[] {
  const b = new V2Bridge({ rulesVersion: 'gesture-out/1' }, undefined, ticks), points: [number, number][] = [];
  let t = OFF + into, z = 0;
  walks.forEach((us, i) => { if (i % 2 === 0) { for (let u = 0; u <= us; u += 50_000) points.push([t + u, z - Math.round(u * 1.3)]); z -= Math.round(us * 1.3); } t += us; });
  const node = (id: string, parent: string | null, kind: string, extra = {}) => ({ id, parent, kind, pos: [0, 0, 0] as [number, number, number], slot: null as number | null, rot: [Q, 0, 0, 0] as [number, number, number, number], at: null, ...extra });
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', { family }), node('b.7', 'w.0', BODY, { soul: 'fixture-soul', at: T0 })], removed: [] } as never });
  for (let n = 0; n < 34; n++) {
    const from = T0 + n * PART, samples = points.filter(([at]) => at >= from && at < from + PART).map(([at, far]) => ['b.7', 'w.0', null, at, 0, 0, far]);
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples, nodes: [], moves: [], runEnds: [] } } as never);
  }
  return (b.view.takes.chunks as unknown as Chunk[]).slice().sort((x, y) => x.fromTick - y.fromTick);
}
type Frame = { ms: number; variety: number; palm: Record<'left' | 'right', THREE.Vector3> };
/** 60 pictures a second from `before` µs before the walk to 3 s after it began, `phase` s into the idle turns. `sees`: what the page has of the past, s. */
function play(tpl: Awaited<ReturnType<typeof template>>, chunks: Chunk[], into: number, phase: number, before = 300_000, sees: 'live' | 'all' | 'cold' = 'live', after = 3_000_000): Frame[] {
  const start = OFF + into, opens = chunks.find((c) => (start - before) / 50_000 < c.toTick)!.fromTick, gait = new RecordedGaitContinuity(), out: Frame[] = [];
  const people = new TakePeople(chunks[0].take), views = (people as unknown as { humans: HumanViews }).humans;
  const setFrame = views.setFrame.bind(views); views.setFrame = (s, ...more) => setFrame(s.map(({ bodyModel: _, ...p }) => p as never), ...more); // each rig in turn, whatever look the id picks
  people.setTemplates([tpl]);
  try {
    for (let k = 0, t = start - before; t < start + after; t = start - before + ++k * FRAME) {
      const tick = t / 50_000, own = chunks.find((c) => c.fromTick <= tick && tick < c.toTick)!;
      const held = sees === 'all' ? chunks : chunks.filter((c) => c.toTick >= tick - 80 && c.fromTick <= own.toTick && (sees === 'live' || c.fromTick >= opens));
      people.setTake(own.take, gait.offsets(held as never, own as never)); people.setWaterHistory(held.map((c) => c.take));
      people.show((tick - own.fromTick) * 0.05, t / 1e6 + phase);
      const [id, bones] = Object.entries(views.bones())[0], root = views.bodyObject(id)!, arms = (bones as unknown as { arms: { side: 'left' | 'right'; palm: [number, number, number] }[] }).arms;
      const v = [...((views as unknown as { views: Map<string, { variety?: number }> }).views?.values() ?? [])][0];
      out.push({ ms: (t - start) / 1000, variety: v?.variety ?? NaN, palm: Object.fromEntries(arms.map((a) => [a.side, new THREE.Vector3(...a.palm).sub(root.position)])) as Frame['palm'] });
    }
  } finally { people.dispose(); }
  return out;
}
/** The farthest a hand goes in one frame, m: the bound of the reaches (hand-after-a-reach.test.ts). */
const ONE_FRAME = 0.12;
/** Moments spread over the idle turns (one of 25 s, one of 37 s), s. */
const PHASES = Array.from({ length: 12 }, (_, i) => i * 185 / 12);
const farthest = (f: Frame[]) => f.slice(1).flatMap((x, i) => (['left', 'right'] as const).map((side) => ({ d: x.palm[side].distanceTo(f[i].palm[side]), side, ms: x.ms }))).reduce((a, b) => b.d > a.d ? b : a);
async function each(t: import('node:test').TestContext, run: (tpl: Awaited<ReturnType<typeof template>>) => void) {
  setHumanGround(() => 0);
  try { for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); await t.test(name, () => run(tpl)); } } finally { setHumanGround(null); }
}

test('a Soul that walks off out of an idle gesture lets go of it without a jump, wherever in a part its walk begins: live, looking back and on a page just opened', (t) => each(t, (tpl) => {
  let gestures = 0;
  for (const into of [0, 150_000, 300_000, 450_000]) { const chunks = chunksOf(into); for (const phase of PHASES) {
    const live = play(tpl, chunks, into, phase), far = farthest(live); if (live[0].variety > .5) gestures++;
    assert.ok(far.d <= ONE_FRAME, `${into / 1000} ms into a part, ${phase.toFixed(1)} s: the ${far.side} hand goes ${far.d.toFixed(2)} m in one frame, ${far.ms.toFixed(0)} ms after the walk began`);
    if (into === 300_000) for (const sees of ['all', 'cold'] as const) play(tpl, chunks, into, phase, 300_000, sees).forEach((f, i) => { for (const side of ['left', 'right'] as const) assert.ok(f.palm[side].distanceTo(live[i].palm[side]) < 1e-6, `${sees}: the same picture at ${f.ms.toFixed(0)} ms`); });
  } }
  assert.ok(gestures >= 16, `${gestures} of 48 walks begin in a gesture`);
}));

test('a Soul that stops comes into an idle gesture without a jump, wherever in a part it stopped', (t) => each(t, (tpl) => {
  let gestures = 0;
  for (const into of [0, 150_000, 300_000, 450_000]) { const chunks = chunksOf(into, [1_500_000]); for (const phase of PHASES) {
    const f = play(tpl, chunks, into, phase, -1_300_000, 'live', 4_600_000), far = farthest(f); if (f.at(-1)!.variety > .5) gestures++;
    assert.ok(far.d <= ONE_FRAME, `${into / 1000} ms into a part, ${phase.toFixed(1)} s: the ${far.side} hand goes ${far.d.toFixed(2)} m in one frame, ${(far.ms - 1500).toFixed(0)} ms after the stop`);
  } }
  assert.ok(gestures >= 16, `${gestures} of 48 stops end in a gesture`);
}));

test('a short step, two walks with a short stand between them, and a walk in parts of a second: no jump either', (t) => each(t, (tpl) => {
  const CASES: [what: string, walks: number[], ticks: number][] = [
    ['a step of half a second', [500_000], 10], ['a step of 0.65 s', [650_000], 10], ['a step of half a second, in parts of a second', [500_000], 20], ['a walk, in parts of a second', [6_000_000], 20],
    ...[400_000, 800_000, 1_200_000].flatMap((stands): [string, number[], number][] => [[`two steps, ${stands / 1e6} s between them`, [500_000, stands, 500_000], 10], [`two walks, ${stands / 1e6} s between them`, [1_000_000, stands, 1_000_000], 10]]),
  ];
  for (const [what, walks, ticks] of CASES) {
    let gestures = 0;
    for (const into of [100_000, 400_000]) { const chunks = chunksOf(into, walks, ticks); for (const phase of PHASES) {
      const f = play(tpl, chunks, into, phase, 300_000, 'live', Math.min(3_000_000, walks.reduce((a, b) => a + b) + 2_600_000)), far = farthest(f); if (f[0].variety > .5) gestures++;
      assert.ok(far.d <= ONE_FRAME, `${what}, ${into / 1000} ms into a part, ${phase.toFixed(1)} s: the ${far.side} hand goes ${far.d.toFixed(2)} m in one frame, ${far.ms.toFixed(0)} ms after the walk began`);
    } }
    assert.ok(gestures >= 8, `${what}: ${gestures} of 24 begin in a gesture`);
  }
}));
