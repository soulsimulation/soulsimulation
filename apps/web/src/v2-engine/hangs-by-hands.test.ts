// #12300: a Soul at a pull-up bar does pull-ups, and between two bars dips, a hand on each. The world's record of the move goes through the page's own bridge, takes and people onto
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
const dip = { phases: (await content('moves/dip') as { phases: typeof phases }).phases, entry: await content('kinds/play/dip_bars') as { points: Record<string, { role: string; at_mm: number[] }> } };
/** Between the bars, which run the way it looks: the body of these tests looks along x. */
const DIPS = { name: 'eden:dip@1', contact: 'left_bar', entry: dip.entry, ends: [dip.phases.start_up_us, dip.phases.start_up_us + dip.phases.slide_us, dip.phases.start_up_us + dip.phases.slide_us + dip.phases.recovery_us], pos: [0, 0, 0], rot: [Math.SQRT1_2, 0, Math.SQRT1_2, 0].map((v) => Math.round(v * 2 ** 30)) };
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 60, AT = T0 + 2_000_000, BODY = 'souls:humanoid@1', BAR = 'fixture:bar@1';
const UP = phases.start_up_us, LETS_GO = UP + phases.slide_us, END = LETS_GO + phases.recovery_us, AHEAD = entry.points.under.at_mm[2] / 1000, HIGH = entry.points.bar.at_mm[1] / 1000;
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../public-assets/modular/environment/', import.meta.url));
async function template(name: string, height?: number) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'hangs-by-hands-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  if (height) mesh.scene.userData.humanoid = { look: { height } };
  return templateFromGltf(name, mesh);
}
const PULL_UPS = { name: 'eden:pull_up@1', contact: 'bar', entry: entry as unknown as typeof DIPS.entry, ends: [UP, LETS_GO, END], pos: [AHEAD * 1e6, 0, 0], rot: [Q, 0, 0, 0] };
type Frame = { s: number; palms: THREE.Vector3[]; feet: number; head: number; x: number; shoulder: number };
/** Every picture from `from` (half a second before the move) to one after it; `cut`: the world ends it there, µs after its start; `walk`: the body
 *  walks away from there on for a second, at 1.4 m/s; `next`: another move it makes from its end. */
function play(tpl: Awaited<ReturnType<typeof template>>, { cut, walk, next, from: first = -500_000, does = PULL_UPS }: { does?: typeof PULL_UPS; cut?: number; walk?: number; next?: string; from?: number } = {}): Frame[] {
  const b = new V2Bridge({ rulesVersion: 'hangs-by-hands/1' }), rot = [Q, 0, 0, 0] as const;
  const node = (id: string, parent: string | null, kind: string, extra = {}) => ({ id, parent, kind, pos: [0, 0, 0], slot: null as number | null, rot, at: null, ...extra });
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', { family }), node('k.1', null, 'souls:kind@1', { defines: BAR, entry: new TextEncoder().encode(JSON.stringify(does.entry)) }),
    node('t.1', 'w.0', BAR, { pos: does.pos, rot: does.rot }), node('b.7', 'w.0', BODY, { soul: 'fixture-soul' })], removed: [] } } as never);
  const move = { body: 'b.7', name: does.name, start: AT, ends: does.ends.map((e) => AT + e), target: 't.1', contact: does.contact, run: 'm1', limbs: ['souls:hand-left', 'souls:hand-right'] };
  for (let n = 0; n < 28; n++) { const from = T0 + n * PART, here = (t: number) => t >= from && t < from + PART;
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], moves: [...here(AT) ? [move] : [], ...next && here(AT + cut!) ? [{ body: 'b.7', name: next, start: AT + cut!, ends: [AT + cut! + 800_000, AT + cut! + 1_500_000], run: 'm2', limbs: ['souls:hand-right'] }] : []],
      samples: walk === undefined ? [] : Array.from({ length: 10 }, (_, k) => from + (k + 1) * 50_000).filter((t) => t >= AT + walk && t <= AT + walk + 1_000_000).map((t) => ['b.7', 'w.0', null, t, -Math.round((t - AT - walk) * 1.4), 0, 0]),
      runEnds: cut !== undefined && here(AT + cut) ? [{ body: 'b.7', run: 'm1', at: AT + cut }] : [], nodes: [], carryChanges: [] } } as never); }
  const chunks = (b.view.takes.chunks as unknown as { take: Take }[]).slice().sort((x, y) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity(), takes = chunks.map((c) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) }));
  const people = new TakePeople(takes[0].take, {}), views = (people as unknown as { humans: HumanViews }).humans, setFrame = views.setFrame.bind(views), out: Frame[] = [];
  views.setFrame = (s, ...more) => setFrame(s.map(({ bodyModel: _, ...p }: { bodyModel?: unknown }) => p as never), ...more); // (each rig in turn, whatever look the id picks)
  people.setTemplates([tpl]);
  try { for (let k = 0, t = AT + first; t < AT + (cut ?? does.ends[2]) + 1_000_000; t = AT + first + ++k * FRAME) {
    const tick = t / 50_000, { take, walked } = takes.find((x) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
    people.setTake(take, walked); people.setWaterHistory(takes.map((x) => x.take).filter((x) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80)); people.show((tick - take.startTick) * 0.05, t / 1e6);
    const [id, bones] = Object.entries(views.bones())[0], root = views.bodyObject(id)!; root.updateMatrixWorld(true);
    const y = (name: string) => root.getObjectByName(name)!.getWorldPosition(new THREE.Vector3()).y;
    out.push({ s: (t - AT) / 1e6, palms: (bones as unknown as { arms: { palm: [number, number, number] }[] }).arms.map((a) => new THREE.Vector3(...a.palm)), feet: root.position.y, head: y('Head'), x: root.position.x, shoulder: y('UpperArmL') });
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
    await t.test(`${name}, broken off half way up`, () => { const f = play(tpl, { cut: UP + 700_000 }); assert(jump(f) < MOST, `a hand goes ${(jump(f) * 100).toFixed(1)} cm in one picture`); assert(Math.abs(f.at(-1)!.feet) < 0.01, 'it stands on the ground again'); });
  } } finally { setHumanGround(null as never); }
});

/** A body let go at `s` comes down as it would fall: in no picture further than that, and it is where the world has it all the while. */
function falls(f: Frame[], s: number, said: string) {
  const at = f.findIndex((x) => x.s >= s - 1e-6), high = f[at - 1].feet, fast = Math.sqrt(2 * 9.81 * high) / 60 + 0.01;
  assert(high > 0.2, `${said}: it hung ${(high * 100).toFixed(0)} cm up`);
  for (let i = at; i < f.length; i++) { const d = f[i - 1].feet - f[i].feet; assert(d <= fast && d > -0.01, `${said}: ${(d * 100).toFixed(1)} cm down in one picture, ${(f[i].s - s).toFixed(2)} s after it let go`); }
  const down = f.slice(at).find((x) => x.feet < 0.01)!.s - s;
  assert(down > 0.2 && down < 0.5, `${said}: down after ${down.toFixed(2)} s`);
}
test('#12300: whoever hangs and is told to walk, or begins another act, comes down as they would fall', async (t) => {
  setHumanGround(() => 0);
  try { for (const tall of [1.5, 1.8]) { const tpl = await template('casual', tall);
    for (const walk of [1_000_000, 2_150_000, 5_000_000, 8_700_000]) await t.test(`${tall} m, walks off at ${walk / 1e6} s`, () => {
      // (the world writes the end of the move at its next phase)
      const f = play(tpl, { cut: LETS_GO, walk }); falls(f, walk / 1e6, 'walks off');
      for (const x of f) { const gone = Math.max(0, Math.min(1, x.s - walk / 1e6)) * 1.4; assert(Math.abs(x.x + gone) < 0.02, `at ${x.s.toFixed(2)} s it is ${((x.x + gone) * 100).toFixed(1)} cm from where the world has it`); }
      assert(f.filter((x) => x.s > walk / 1e6 + 0.5).every((x) => x.feet < 0.01), 'it does not hang again after its walk');
      // a page that opens, or is wound back, in the middle of the fall shows the same
      const late = play(tpl, { cut: LETS_GO, walk, from: walk + 100_000 }), same = f.find((x) => Math.abs(x.s - late[0].s) < 0.009)!;
      assert(Math.abs(same.feet - late[0].feet) < 0.05, `opened there: ${(late[0].feet * 100).toFixed(1)} cm up, else ${(same.feet * 100).toFixed(1)}`);
    });
    for (const next of ['eden:press@1', 'eden:wave@1', 'eden:clap@1']) await t.test(`${tall} m, ${next} as it hangs`, () => falls(play(tpl, { cut: UP, next }), UP / 1e6, next));
    await t.test(`${tall} m pulls itself up to the chin`, () => { const top = play(tpl).reduce((a, x) => (x.feet > a.feet ? x : a)); assert(Math.abs(top.shoulder - HIGH) < 0.06, `its shoulders come to ${top.shoulder.toFixed(2)} m, the bar is at ${HIGH} m`); });
  } } finally { setHumanGround(null as never); }
});

test('#12300: dips: each hand is on its own bar while the arms carry the body, and it goes down and up', async (t) => {
  setHumanGround(() => 0);
  const bars = Object.values(dip.entry.points).filter((p) => p.role === 'contact').map((p) => p.at_mm.map((v) => v / 1000)), on = (p: THREE.Vector3, [x, y]: number[]) => Math.hypot(Math.abs(p.z) - Math.abs(x), p.y - y);
  const [up, lets] = DIPS.ends.map((e) => e / 1e6);
  try { for (const [name, tall] of [...Object.keys(CHARACTER_WIRE).map((n) => [n] as const), ['casual', 1.5], ['casual', 1.95]] as [string, number?][]) { const tpl = await template(name, tall), said = tall ? `${name}, ${tall} m` : name;
    await t.test(said, () => {
      const f = play(tpl, { does: DIPS }), held = f.filter((x) => x.s > up + 0.02 && x.s < lets - 0.02), worst = Math.max(...held.flatMap((x) => x.palms.map((p) => on(p, bars[0]))));
      assert.equal(bars.length, 2); assert(held.every((x) => x.palms[0].z * x.palms[1].z < 0), 'a hand on either side');
      assert(worst < 0.05, `a palm is ${(worst * 100).toFixed(1)} cm off its bar`);
      const low = Math.min(...held.map((x) => x.feet)), high = Math.max(...held.map((x) => x.feet)), mid = (low + high) / 2;
      assert(low > 0.02, `the feet are ${(low * 100).toFixed(0)} cm off the ground at the lowest`); assert(high - low > 0.15, `it goes ${((high - low) * 100).toFixed(0)} cm down`);
      assert.equal(held.slice(1).filter((x, i) => held[i].feet >= mid && x.feet < mid).length, 3, 'three whole dips');
      assert(jump(f) < MOST, `a hand goes ${(jump(f) * 100).toFixed(1)} cm in one picture`); assert(Math.abs(f.at(-1)!.feet) < 0.01, 'it stands on the ground again');
    });
    await t.test(`${said}, broken off at the top`, () => { const f = play(tpl, { does: DIPS, cut: DIPS.ends[0] + 100_000 }); falls(f, up + 0.1, 'broken off'); assert(jump(f) < MOST, `a hand goes ${(jump(f) * 100).toFixed(1)} cm in one picture`); });
    for (const walk of [1_300_000, 5_200_000]) await t.test(`${said}, walks off at ${walk / 1e6} s`, () => { const f = play(tpl, { does: DIPS, cut: DIPS.ends[1], walk }), at = f.findIndex((x) => x.s >= walk / 1e6), fast = Math.sqrt(2 * 9.81 * Math.max(0.01, f[at - 1].feet)) / 60 + 0.01; assert(f.slice(at).every((x, i) => f[at + i - 1].feet - x.feet < fast), 'it falls, it does not jump down'); assert(f.filter((x) => x.s > walk / 1e6 + 0.5).every((x) => x.feet < 0.01), 'it does not go up again after its walk'); });
  } } finally { setHumanGround(null as never); }
});

test('#12300: the dip bars leave room for a body, and one who stands beside them is not drawn in the air', async () => {
  const shapes = ((dip.entry as unknown as { looks: { shape: { shapes: { kind: string; at: number[]; r?: number; collide?: boolean }[] } } }).looks.shape.shapes).filter((s) => s.collide !== false), stand = Object.values(dip.entry.points).find((p) => p.role === 'stand')!.at_mm;
  assert(shapes.length && shapes.every((s) => s.kind === 'cyl')); // (280 mm: the standard body's radius in the world, kinds/sizes.rs; it comes in along the bars)
  assert(shapes.every((s) => Math.abs(s.at[0] - stand[0]) - s.r! >= 280), 'a body does not fit between the posts');
  setHumanGround(() => 0);
  try { const f = play(await template('casual'), { does: { ...DIPS, pos: [0, 0, 700_000] } }); assert(f.every((x) => Math.abs(x.feet) < 0.01), 'it stays on the ground'); } finally { setHumanGround(null as never); }
});
