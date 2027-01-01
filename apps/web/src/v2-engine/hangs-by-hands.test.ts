// #12300: a Soul at a pull-up bar does pull-ups. The world's record of the move goes through the page's own bridge, takes and people onto
// every real rig: both palms are at the bar from the move's contact until it lets go, the feet are off the ground, the
// body goes up and down in whole repetitions, and no hand jumps on the way there or back, also when it is broken off.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { V2Bridge } from './bridge.ts';
import { seededLooksReady } from './take-bodies.ts';
import type { Take } from '../replay/take/types.ts';
import { CHARACTER_WIRE } from '../people/character-wire.ts';
import { HumanViews, setHumanGround } from '../people/humans.ts';
import { templateFromGltf } from '../people/people.ts';
import { RecordedGaitContinuity } from '../replay/recorded-gait-continuity.ts';
import { TakePeople } from '../replay/take-replay.ts';

await seededLooksReady();
const content = async (path: string) => JSON.parse(await readFile(new URL(`../../../../content/${path}.json`, import.meta.url), 'utf8'));
const { phases } = await content('moves/pull_up') as { phases: { start_up_us: number; slide_us: number; recovery_us: number } };
const entry = await content('kinds/play/pull_up_bar') as { points: { under: { at_mm: number[] }; bar: { at_mm: number[] } } };
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 60, AT = T0 + 2_000_000, BODY = 'souls:humanoid@1', BAR = 'fixture:bar@1';
const UP = phases.start_up_us, LETS_GO = UP + phases.slide_us, END = LETS_GO + phases.recovery_us, AHEAD = entry.points.under.at_mm[2] / 1000, HIGH = entry.points.bar.at_mm[1] / 1000;
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public-assets/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'hangs-by-hands-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}
type Frame = { s: number; palms: THREE.Vector3[]; feet: number; head: number };
/** Every picture from half a second before the move to one after it; `cut`: the world ends it there, µs after its start. */
function play(tpl: Awaited<ReturnType<typeof template>>, cut?: number): Frame[] {
  const b = new V2Bridge({ rulesVersion: 'hangs-by-hands/1' }), rot = [Q, 0, 0, 0] as const;
  const node = (id: string, parent: string | null, kind: string, extra = {}) => ({ id, parent, kind, pos: [0, 0, 0], slot: null as number | null, rot, at: null, ...extra });
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', { family }), node('k.1', null, 'souls:kind@1', { defines: BAR, entry: new TextEncoder().encode(JSON.stringify(entry)) }),
    node('t.1', 'w.0', BAR, { pos: [AHEAD * 1e6, 0, 0] }), node('b.7', 'w.0', BODY, { soul: 'fixture-soul' })], removed: [] } } as never);
  const move = { body: 'b.7', name: 'eden:pull_up@1', start: AT, ends: [AT + UP, AT + LETS_GO, AT + END], target: 't.1', contact: 'bar', run: 'm1', limbs: ['souls:hand-left', 'souls:hand-right'] };
  for (let n = 0; n < 28; n++) { const from = T0 + n * PART, here = (t: number) => t >= from && t < from + PART;
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples: [], moves: here(AT) ? [move] : [], runEnds: cut !== undefined && here(AT + cut) ? [{ body: 'b.7', run: 'm1', at: AT + cut }] : [], nodes: [], carryChanges: [] } } as never); }
  const chunks = (b.view.takes.chunks as unknown as { take: Take }[]).slice().sort((x, y) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity(), takes = chunks.map((c) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) }));
  const people = new TakePeople(takes[0].take, {}), views = (people as unknown as { humans: HumanViews }).humans, setFrame = views.setFrame.bind(views), out: Frame[] = [];
  views.setFrame = (s, ...more) => setFrame(s.map(({ bodyModel: _, ...p }: { bodyModel?: unknown }) => p as never), ...more); // (each rig in turn, whatever look the id picks)
  people.setTemplates([tpl]);
  try { for (let k = 0, t = AT - 500_000; t < AT + (cut ?? END) + 1_000_000; t = AT - 500_000 + ++k * FRAME) {
    const tick = t / 50_000, { take, walked } = takes.find((x) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
    people.setTake(take, walked); people.setWaterHistory(takes.map((x) => x.take).filter((x) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80)); people.show((tick - take.startTick) * 0.05, t / 1e6);
    const [id, bones] = Object.entries(views.bones())[0], root = views.bodyObject(id)!; root.updateMatrixWorld(true);
    const y = (name: string) => root.getObjectByName(name)!.getWorldPosition(new THREE.Vector3()).y;
    out.push({ s: (t - AT) / 1e6, palms: (bones as unknown as { arms: { palm: [number, number, number] }[] }).arms.map((a) => new THREE.Vector3(...a.palm)), feet: root.position.y, head: y('Head') });
  } } finally { people.dispose(); }
  return out.slice(4);
}
/** The farthest a hand goes in one picture, from the move's first picture on, m (the step from standing about into any act is none of this move's). */
const MOST = 0.13;
/** How far a palm is from the bar, which goes from side to side, m. */
const off = (p: THREE.Vector3) => Math.hypot(p.x - AHEAD, p.y - HIGH);
const jump = (all: Frame[]) => { const f = all.filter((x) => x.s >= 0); return Math.max(...f.slice(1).flatMap((x, i) => x.palms.map((p, k) => p.distanceTo(f[i].palms[k])))); };

test('#12300: pull-ups: both hands are on the bar while the body hangs, and it goes up and down', async (t) => {
  setHumanGround(() => 0);
  try { for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name);
    await t.test(name, () => {
      const f = play(tpl), on = f.filter((x) => x.s > UP / 1e6 + 0.02 && x.s < LETS_GO / 1e6 - 0.02), worst = Math.max(...on.flatMap((x) => x.palms.map(off)));
      const low = Math.min(...on.map((x) => x.feet)), high = Math.max(...on.map((x) => x.feet)), mid = (low + high) / 2, head = Math.max(...on.map((x) => x.head));
      assert(worst < 0.05, `a palm is ${(worst * 100).toFixed(1)} cm off the bar`);
      assert(low > 0.05, `the feet are ${(low * 100).toFixed(0)} cm off the ground at the lowest`);
      assert(high - low > 0.25, `it goes up ${((high - low) * 100).toFixed(0)} cm`);
      assert(head > HIGH, `the head's joint comes to ${head.toFixed(2)} m, the bar is at ${HIGH} m`);
      assert.equal(on.slice(1).filter((x, i) => on[i].feet < mid && x.feet >= mid).length, 3, 'three whole pull-ups');
      assert(jump(f) < MOST, `a hand goes ${(jump(f) * 100).toFixed(1)} cm in one picture`);
      assert(Math.abs(f.at(-1)!.feet) < 0.01, 'it stands on the ground again');
    });
    await t.test(`${name}, broken off half way up`, () => { const f = play(tpl, UP + 700_000); assert(jump(f) < MOST, `a hand goes ${(jump(f) * 100).toFixed(1)} cm in one picture`); assert(Math.abs(f.at(-1)!.feet) < 0.01, 'it stands on the ground again'); });
  } } finally { setHumanGround(null as never); }
});
