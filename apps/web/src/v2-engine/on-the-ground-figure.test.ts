// #11275, #11290: the figure of a body that sits or lies on the ground by its own posture, from the world's records through the page's own bridge, takes and people
// onto the real rigs: it sits down, nods, falls asleep, wakes and gets up again without a jump, and is never under the ground nor over it.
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
import { type HumanViews, lapReady, napReady, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import type { Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';

await seededLooksReady();
await lapReady();
await napReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: keyof typeof CHARACTER_WIRE) {
  const loader = new GLTFLoader(); loader.register(() => ({ name: 'on-the-ground-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }) as never);
  const read = async (file: string) => { const b = await readFile(`${rigDir}/${file}`); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer, ''); };
  const mesh = await read(CHARACTER_WIRE[name].mesh); mesh.animations = (await read(CHARACTER_WIRE[name].clips)).animations;
  return templateFromGltf(name, mesh);
}
/** A sample without the look its id picks, in the poses it comes from too: each figure is drawn in turn. */
function plain<T extends object>(p: T): T {
  const { bodyModel: _, ...o } = p as Record<string, unknown>;
  for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) { const from = o[k] as { sample?: object; history?: { sample: object }[] } | undefined; if (from) o[k] = { ...from, ...(from.sample ? { sample: plain(from.sample) } : {}), ...(from.history ? { history: from.history.map((h) => ({ ...h, sample: plain(h.sample) })) } : {}) }; }
  return o as T;
}
const BODY = 'souls:humanoid@1', APPLE = 'fixture:apple@1', family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
const APPLE_ENTRY = new TextEncoder().encode(JSON.stringify({ owner: 'thing', points: { grip: { role: 'grip', at_mm: [0, 40, 0] } } }));
type Says = { posture?: string; word?: string; nods?: true; walks?: true; stops?: true; path?: true; gazes?: number; does?: string };
/** Every picture, 60 a second, of a body of which the world says this at these seconds; `holds`: the hand it has a thing in. */
function play(tpl: Awaited<ReturnType<typeof template>>, says: [number, Says][], seconds: number, phase: number, holds: number | undefined, each: (s: number, activity: string, views: HumanViews, id: string) => void) {
  const b = new V2Bridge({ rulesVersion: 'on-the-ground/1' }), rot = [Q, 0, 0, 0]; const kept = new Map<number, { take: Take }>(); let posture = 'souls:stand', windDown: object | undefined, walks = Infinity, stops = Infinity; const along = (t: number) => Math.max(0, Math.round((Math.min(t, stops) - walks) * 1.3));
  const body = () => ({ id: 'b.7', kind: BODY, soul: 'fixture-soul', parent: 'w.0', slot: null, pos: [stops < Infinity ? along(stops) : 0, 0, 0], rot, at: stops < Infinity ? stops : T0, fields: { 28: posture }, ...(windDown ? { windDown } : {}) });
  b.receive({ t: 'snapshot', s: { nodes: [{ id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null, family }, body(), ...(says.some(([, x]) => x.path) ? [{ id: 'p.1', kind: 'fixture:footpath@1', parent: 'w.0', slot: null, pos: [0, 0, 0], rot, at: null, outline: [[-3000, -3000], [3000, -3000], [3000, 3000], [-3000, 3000]] }] : []), ...(holds ? [{ id: 'k.1', kind: 'souls:kind@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null, defines: APPLE, entry: APPLE_ENTRY }, { id: 'c.1', kind: APPLE, parent: 'b.7', slot: holds, pos: [0, 0, 0], rot, at: T0 }] : [])], removed: [] } } as never);
  for (let n = 0; n < seconds * 2 + 8; n++) {
    const from = T0 + n * PART, moves: object[] = [], samples: unknown[] = []; let told = false;
    for (const [s, x] of says) if (s * 2 === n) { if (x.posture) [posture, told] = [x.posture, true]; if (x.word) [windDown, told] = [{ at: from, word: x.word }, true]; if (x.walks) walks = from; if (x.stops) stops = from; if (x.nods) moves.push({ body: 'b.7', name: 'souls:nod', start: from, ends: [from + 500_000, from + 1_500_000], target: null, run: 'n' }); if (x.does) moves.push({ body: 'b.7', name: x.does, start: from, ends: [from + 600_000, from + 3_000_000], target: null, run: 'd' }); if (x.gazes) moves.push({ body: 'b.7', name: 'souls:stargaze', start: from, ends: [from + 900_000, from + x.gazes * 1e6], target: null, run: 'g' }); }
    for (let t = from; t < from + PART; t += 50_000) if (t >= walks && t <= stops) samples.push(['b.7', 'w.0', null, t, along(t), 0, 0]);
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, nodes: told && (walks > from || stops < Infinity) ? [body()] : [], removed: [], samples, moves, runEnds: [] } } as never);
    for (const c of b.view.takes.chunks as unknown as { take: Take }[]) kept.set(c.take.startTick, c); // (the page keeps the last seconds)
  }
  const chunks = [...kept.values()].sort((x, y) => x.take.startTick - y.take.startTick), takes = chunks.map((c) => c.take), gait = new RecordedGaitContinuity(), walked = chunks.map((c) => gait.offsets(chunks as never, c as never)), people = new TakePeople(takes[0]), views = (people as unknown as { humans: HumanViews }).humans;
  const setFrame = views.setFrame.bind(views); views.setFrame = (s, ...more) => setFrame(s.map(plain), ...more); people.setTemplates([tpl]);
  if (holds) views.setHeldPictureFactory(() => { const object = new THREE.Mesh(new THREE.BoxGeometry(.08, .1, .08), new THREE.MeshBasicMaterial()); return { object, grip: [0, 0, 0], bounds: { min: [-.04, -.05, -.04], max: [.04, .05, .04] }, dispose() { object.geometry.dispose(); } } as never; });
  try {
    for (let k = 0; k < seconds * 60; k++) {
      const tick = T0 / 50_000 + k / 3, take = takes.find((x) => x.startTick <= tick && tick < x.startTick + x.ticks); if (!take) continue; // before the first window
      people.setTake(take, walked[takes.indexOf(take)]); people.setWaterHistory(takes.filter((x) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80));
      people.show((tick - take.startTick) * .05, T0 / 1e6 + k / 60 + phase);
      const id = Object.keys(views.bones())[0]; each(k / 60, people.frame!.entities[id].activity!, views, id);
    }
  } finally { people.dispose(); }
}
const bones = (views: HumanViews, id: string) => { const out = new Map<string, THREE.Vector3>(), body = views.bodyObject(id)!; body.updateMatrixWorld(true); body.traverse((o) => { if ((o as THREE.Bone).isBone && !/\d|^PT/.test(o.name)) out.set(o.name, o.getWorldPosition(new THREE.Vector3())); }); return out; };
/** Of each leg: how far its foot is from the end of its shin (it hangs on the root, not on the shin), and how high the lowest of its shoe is, m. */
const feet = (views: HumanViews, id: string) => { const body = views.bodyObject(id)!, p = new THREE.Vector3(); return ['L', 'R'].map((k) => {
  let apart = 0, low = Infinity; body.traverse((o) => { const m = o as THREE.SkinnedMesh; if (!m.isSkinnedMesh || m.userData.bodyDraw) return;
    const n = m.skeleton.bones.findIndex((b) => b.name === `Foot${k}`), { skinIndex, skinWeight, position } = m.geometry.attributes; if (n < 0) return;
    const shin = m.skeleton.bones.find((b) => b.name === `LowerLeg${k}`)!, made = m.skeleton.boneInverses[m.skeleton.bones.indexOf(shin)].clone().multiply(m.skeleton.boneInverses[n].clone().invert());
    apart = Math.max(apart, m.skeleton.bones[n].getWorldPosition(new THREE.Vector3()).distanceTo(shin.localToWorld(p.setFromMatrixPosition(made))));
    for (let i = 0; i < position.count; i++) if (skinIndex.getX(i) === n && skinWeight.getX(i) > .9) low = Math.min(low, m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld).y); });
  return { apart, low }; }); };
const lowest = (views: HumanViews, id: string) => { let y = Infinity; const p = new THREE.Vector3(); views.bodyObject(id)!.traverse((o) => { const m = o as THREE.SkinnedMesh; if (m.isSkinnedMesh && !m.userData.bodyDraw) for (let i = 0; i < m.geometry.attributes.position.count; i += 2) y = Math.min(y, m.getVertexPosition(i, p).applyMatrix4(m.matrixWorld).y); }); return y; };

/** What the world says, for how many seconds, how far into its idle turns the body is (s; an arm is up at 5), and the hand that holds a thing (1 left, 2 right).
 *  A walk less than a quarter of a second ahead takes the arm out of its turn at once, as for every act: the one case without that turn. */
const WAYS: [string, [number, Says][], number, number[]?, number?][] = [
  ['it sits, nods and gets up', [[2, { posture: 'souls:sit' }], [6, { nods: true }], [9, { posture: 'souls:stand' }]], 13],
  ['it sits, falls asleep, wakes and walks off', [[2, { posture: 'souls:sit' }], [6, { word: 'asleep' }], [11, { word: 'awake' }], [14, { walks: true, posture: 'souls:stand' }]], 17],
  ['it stands up again at once', [[2, { posture: 'souls:sit' }], [2.5, { posture: 'souls:stand' }]], 6],
  ['it falls asleep standing and wakes', [[2, { word: 'asleep' }], [7, { word: 'awake' }]], 10],
  ['it is told to go while it sits', [[2, { posture: 'souls:sit' }], [5, { walks: true, posture: 'souls:stand' }]], 8],
  ['it is told to go as it sits down', [[2, { posture: 'souls:sit' }], [3.5, { walks: true, posture: 'souls:stand' }]], 6],
  ['it is told to go just after it began to sit down', [[2, { posture: 'souls:sit' }], [3, { walks: true, posture: 'souls:stand' }]], 6, [2.5, 17.5]],
  ['it is woken right after it fell asleep', [[2, { word: 'asleep' }], [3, { word: 'awake' }]], 6],
  ['it walks up and sits down at once', [[1, { walks: true }], [3, { stops: true, posture: 'souls:sit' }]], 7],
  ['it lies down and gets up', [[2, { posture: 'souls:lie' }], [7, { posture: 'souls:stand' }]], 11],
  ['it lies down again at once and stands', [[2, { posture: 'souls:lie' }], [2.5, { posture: 'souls:stand' }]], 6],
  ['it lies down, and stands up before it lies', [[2, { posture: 'souls:lie' }], [3.5, { posture: 'souls:stand' }]], 7],
  ['it gets up, and lies down again before it stands', [[2, { posture: 'souls:lie' }], [6, { posture: 'souls:stand' }], [7, { posture: 'souls:lie' }]], 10],
  ['it sits down, and stands up before it sits', [[2, { posture: 'souls:sit' }], [3.5, { posture: 'souls:stand' }]], 7],
  ['it is told to go while it lies', [[2, { posture: 'souls:lie' }], [6, { walks: true, posture: 'souls:stand' }]], 9],
  ['it is told to go as it lies down', [[2, { posture: 'souls:lie' }], [3.5, { walks: true, posture: 'souls:stand' }]], 6],
  ['it falls asleep as it lies, and wakes', [[2, { posture: 'souls:lie' }], [6, { word: 'asleep' }], [8, { word: 'awake' }]], 10],
  ['it sits, lies down, sits up again', [[2, { posture: 'souls:sit' }], [5, { posture: 'souls:lie' }], [8, { posture: 'souls:sit' }]], 10],
  ['it walks up and lies down at once', [[1, { walks: true }], [3, { stops: true, posture: 'souls:lie' }]], 7],
  // (#11275: the hand that holds goes over into sitting, a gesture, lying and the walk like the other: it went 24 to 27 cm in one picture)
  ['it sits, nods and gets up with a thing in the left hand', [[2, { posture: 'souls:sit' }], [6, { nods: true }], [9, { posture: 'souls:stand' }]], 13, undefined, 1],
  ['it is told to go while it sits with a thing in the left hand', [[2, { posture: 'souls:sit' }], [5, { walks: true, posture: 'souls:stand' }]], 8, undefined, 1],
  ['it sits, lies down, sits up again with a thing in the right hand', [[2, { posture: 'souls:sit' }], [5, { posture: 'souls:lie' }], [8, { posture: 'souls:sit' }]], 10, undefined, 2],
  ['it is told to go while it lies with a thing in the right hand', [[2, { posture: 'souls:lie' }], [6, { walks: true, posture: 'souls:stand' }]], 9, undefined, 2],
  ['it is told to go as it gets up', [[2, { posture: 'souls:sit' }], [6, { posture: 'souls:stand' }], [7, { walks: true }]], 10],
  ['it kneels, nods and gets up', [[2, { posture: 'souls:kneel' }], [6, { nods: true }], [9, { posture: 'souls:stand' }]], 12],
  ['it kneels, and stands up before it is down', [[2, { posture: 'souls:kneel' }], [2.5, { posture: 'souls:stand' }]], 6],
  ['it is told to go while it kneels', [[2, { posture: 'souls:kneel' }], [6, { walks: true, posture: 'souls:stand' }]], 9],
  ['it walks up and kneels at once', [[1, { walks: true }], [3, { stops: true, posture: 'souls:kneel' }]], 7],
  ['it kneels, sits down, kneels again', [[2, { posture: 'souls:kneel' }], [5, { posture: 'souls:sit' }], [9, { posture: 'souls:kneel' }]], 13],
  ['it kneels, lies down, kneels again', [[2, { posture: 'souls:kneel' }], [5, { posture: 'souls:lie' }], [9, { posture: 'souls:kneel' }]], 13],
  ['it falls asleep as it kneels, and wakes', [[2, { posture: 'souls:kneel' }], [5, { word: 'asleep' }], [10, { word: 'awake' }]], 14],
  ['it kneels and gets up with a thing in the right hand', [[2, { posture: 'souls:kneel' }], [6, { posture: 'souls:stand' }]], 9, undefined, 2],
  ['it kneels and gets up with a thing in the left hand', [[2, { posture: 'souls:kneel' }], [6, { posture: 'souls:stand' }]], 9, undefined, 1],
  ['it kneels and nods before it is down with a thing in the left hand', [[2, { posture: 'souls:kneel' }], [3, { nods: true }]], 7, undefined, 1],
];
/** MOST=1: every figure, from three points of its idle turns, with the numbers. */
const MOST = !!process.env.MOST;
/** The farthest a joint goes in one picture, m, in the body's own place: an arm out of an idle turn peaks at 0.106, a foot of one told to go as it lies down at 0.111, all else at 0.08. */
const ONE_FRAME = .11, ONE_FRAME_FOOT = .115;
test('#11275, #11290: sitting or lying down on the ground, a gesture there, falling asleep, waking, getting up and walking off are drawn without a jump, on the ground', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE).filter((x) => MOST || x !== 'punk') as (keyof typeof CHARACTER_WIRE)[]) { // (that one is the casual figure in other clothes)
      const tpl = await template(name);
      for (const [what, says, seconds, turns = MOST ? [2.5, 5, 17.5] : [5], holds] of WAYS) await t.test(`${name}: ${what}`, () => {
        for (const phase of turns) {
          let last = new Map<string, THREE.Vector3>(), act = '', most = 0, down = false, since = 0; const far: string[] = [], hips = new Map<string, number>();
          play(tpl, says, seconds, phase, holds, (s, activity, views, id) => {
            const now = bones(views, id), x = views.bodyObject(id)!.position.x;
            for (const [n, p] of now) { p.x -= x; const d = last.has(n) ? p.distanceTo(last.get(n)!) : 0; most = Math.max(most, d); if (d > (n.startsWith('Foot') ? ONE_FRAME_FOOT : ONE_FRAME)) far.push(`${n} ${(d * 100).toFixed(1)} cm at ${s.toFixed(2)} s, ${act} to ${activity}`); }
            if (down || /^(get-down|sleep)$/.test(activity)) { down = true; const at = feet(views, id), still = activity === act && s - since > 1;
              if (activity !== act) since = s; for (const f of at) { if (f.apart > .02) far.push(`a foot ${(f.apart * 100).toFixed(0)} cm off its shin at ${s.toFixed(2)} s, ${activity}`); if (still && /^(sit-ground|nod)$/.test(activity) && f.low > .035) far.push(`a shoe ${(f.low * 100).toFixed(0)} cm over the ground at ${s.toFixed(2)} s, ${activity}`); }
              if (activity === 'idle' && still) down = false; }
            last = now; act = activity; hips.set(activity, now.get('Body')!.y);
            if (Math.round(s * 60) % 20 === 0) { const y = lowest(views, id); if (y < -.03 || y > (activity === 'walk' ? .07 : .04)) far.push(`${(y * 1000).toFixed(0)} mm over the ground at ${s.toFixed(2)} s, ${activity}`); }
          });
          if (MOST) console.log(name, what, phase, (most * 100).toFixed(1), [...hips].map(([a, y]) => `${a} ${y.toFixed(2)}`).join(' '));
          assert.deepEqual(far, [], `${phase} s into the idle turns`);
          if (what.startsWith('it kneels')) for (const [a, y] of hips) if (['kneel-ground', 'nod'].includes(a) && !what.includes('before')) assert.ok(y > .3 && y < .5, `${a}: its hips ${y.toFixed(2)} m up`);
          for (const [a, y] of hips) if (['sit-ground', 'lie-ground', 'nod', 'sleep'].includes(a) && !what.includes('right after') && !(a === 'nod' && what.startsWith('it kneels'))) assert.ok(y < (a === 'lie-ground' ? .17 : .12), `${a}: its hips ${y.toFixed(2)} m up`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

test('one that kneels has a knee on the ground and the other foot planted, and its hands lie still on its thighs; a hand that holds a thing keeps it', async () => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE) as (keyof typeof CHARACTER_WIRE)[]) for (const holds of [undefined, 2]) {
      const first = new Map<string, THREE.Vector3>(), far: string[] = []; let seen = 0;
      play(await template(name), [[2, { posture: 'souls:kneel' }]], 9, 5, holds, (s, activity, views, id) => {
        if (s < 5 || Math.round(s * 60) % 12) return;
        seen++; assert.equal(activity, 'kneel-ground'); const now = bones(views, id), at = (n: string) => now.get(n)!;
        const [down, up] = at('LowerLegL').y < at('LowerLegR').y ? ['L', 'R'] : ['R', 'L'];
        assert.ok(at(`LowerLeg${down}`).y < .1 && at(`LowerLeg${up}`).y > .35, `${name}: its knees ${at(`LowerLeg${down}`).y.toFixed(2)} and ${at(`LowerLeg${up}`).y.toFixed(2)} m up`);
        assert.ok(feet(views, id)[up === 'L' ? 0 : 1].low < .03, `${name}: the foot before it on the ground`);
        for (const side of ['L', 'R']) {
          const wrist = at(`Wrist${side}`), hip = at(`UpperLeg${side}`), thigh = new THREE.Line3(hip, at(`LowerLeg${side}`)), off = thigh.closestPointToPoint(wrist, true, new THREE.Vector3()).distanceTo(wrist);
          if (!(holds === 2 && side === 'R') && off > .2) far.push(`${name}: a hand ${(off * 100).toFixed(0)} cm from its thigh`);
          const was = first.get(side) ?? wrist; first.set(side, was); if (was.distanceTo(wrist) > .03) far.push(`${name}: a hand moved ${(was.distanceTo(wrist) * 100).toFixed(1)} cm`);
          // the palm on it, not the back of the hand
          const arm = (views as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(id)!.arms.find((x) => x.side === (side === 'L' ? 1 : -1))!, faces = new THREE.Vector3().crossVectors(arm.curlAxis!, arm.palmLocal).applyQuaternion(arm.hand.getWorldQuaternion(new THREE.Quaternion())).normalize(), palm = arm.hand.localToWorld(arm.palmLocal.clone()), cloth = palm.clone().sub(thigh.closestPointToPoint(palm, true, new THREE.Vector3())).normalize();
          if (!(holds === 2 && side === 'R') && faces.dot(cloth) > -.7) far.push(`${name}: a palm turned ${(Math.acos(-faces.dot(cloth)) * 180 / Math.PI).toFixed(0)} degrees off its thigh`);
        }
      });
      assert.ok(seen > 10); assert.deepEqual(far, [], holds ? 'with a thing in the right hand' : 'with empty hands');
    }
  } finally { setHumanGround(null); }
});

test('one that kneels and waves, cheers or nods takes its hands off its thighs and lays them down again without a jump', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE) as (keyof typeof CHARACTER_WIRE)[]) { const tpl = await template(name);
      for (const does of ['souls:wave', 'souls:cheer', 'souls:nod']) await t.test(`${name}: ${does}`, () => { const last = new Map<string, THREE.Quaternion>(), far: string[] = [];
        play(tpl, [[2, { posture: 'souls:kneel' }], [7, { does }]], 12, 5, undefined, (s, _, views, id) => { views.bodyObject(id)!.updateMatrixWorld(true);
          for (const arm of (views as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(id)!.arms) for (const [part, o, most] of [['hand', arm.hand, 55], ['lower arm', arm.lower, 35]] as const) { // degrees a picture
            const k = `${part} ${arm.side}`, q = o.getWorldQuaternion(new THREE.Quaternion()), d = (last.get(k)?.angleTo(q) ?? 0) * 180 / Math.PI; last.set(k, q); if (d > most) far.push(`${k}: ${d.toFixed(0)} degrees at ${s.toFixed(2)} s`); } });
        assert.deepEqual(far, []); }); }
  } finally { setHumanGround(null); }
});
/** The corners of a body's eyes that are drawn as eyes, and its palms, m. */
const eyes = (views: HumanViews, id: string) => { let n = 0; views.bodyObject(id)!.traverse((o) => { const m = o as THREE.SkinnedMesh, info = m.isSkinnedMesh && m.visible && m.geometry.getAttribute('hinfo'); if (info) for (let i = 0; i < info.count; i++) n += Number(info.getY(i) === 8); }); return n; };
test('#11883: one who falls asleep on a path stands there with the head hanging and still arms, and wakes without a jump', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE) as (keyof typeof CHARACTER_WIRE)[]) { const tpl = await template(name);
      for (const phase of [2.5, 5, 17.5]) await t.test(`${name}, ${phase} s into the idle turns`, () => {
        let last = new Map<string, THREE.Vector3>(), low = Infinity; const far: string[] = [], was = new Map<string, THREE.Vector3>(); let moved = 0;
        play(tpl, [[0, { path: true }], [3, { word: 'asleep' }], [30, { word: 'awake' }]], 36, phase, undefined, (s, activity, views, id) => {
          assert.equal(activity, 'idle'); const now = bones(views, id);
          for (const [n, p] of now) { const d = last.has(n) ? p.distanceTo(last.get(n)!) : 0; if (d > ONE_FRAME / 2) far.push(`${n} ${(d * 100).toFixed(1)} cm at ${s.toFixed(2)} s`); } last = now;
          const head = new THREE.Vector3(0, 0, 1).applyQuaternion(views.bodyObject(id)!.getObjectByName('Head')!.getWorldQuaternion(new THREE.Quaternion())).y;
          if (s > 7 && s < 30) { low = Math.min(low, head); for (const [n, p] of now) if (/^(Wrist|Head|LowerArm)/.test(n)) { if (!was.has(n)) was.set(n, p); moved = Math.max(moved, p.distanceTo(was.get(n)!)); } }
        });
        console.log(name, phase, 'head', low.toFixed(2), 'hands go', (moved * 100).toFixed(1), 'cm'); assert.deepEqual(far, []); assert.ok(moved < .06, `its hands go ${(moved * 100).toFixed(0)} cm asleep`); assert.ok(low < -.4, 'its head hangs');
      }); }
  } finally { setHumanGround(null); }
});
test('#11883: one who slept standing wakes and at once does something, or waves asleep: the head hangs once, and turns without a jump', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE) as (keyof typeof CHARACTER_WIRE)[]) { const tpl = await template(name);
      for (const [what, then] of [['waves on waking', { word: 'awake', does: 'souls:wave' }], ['waves asleep', { does: 'souls:wave' }], ['sits down on waking', { word: 'awake', posture: 'souls:sit' }], ['walks off on waking', { word: 'awake', walks: true }]] as [string, Says][]) await t.test(`${name} ${what}`, () => {
        let last: THREE.Quaternion | undefined, most = 0, when = 0; const acts = new Set<string>();
        play(tpl, [[0, { path: true }], [3, { word: 'asleep' }], [8, then]], 11, 2.5, undefined, (s, activity, views, id) => { acts.add(activity);
          const body = views.bodyObject(id)!; body.updateMatrixWorld(true); const q = body.getObjectByName('Head')!.getWorldQuaternion(new THREE.Quaternion()), turned = (last?.angleTo(q) ?? 0) * 180 / Math.PI; if (turned > most) [most, when] = [turned, s]; last = q; });
        if (!then.walks) assert.ok(acts.size > 1, `it does it: ${[...acts]}`);
        assert.ok(most < 6, `the head turns ${most.toFixed(1)} degrees in one picture, at ${when.toFixed(2)} s`);
      }); }
  } finally { setHumanGround(null); }
});
test('#11882: one who lies and looks at the sky has both arms at rest, low on the body or beside it', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE) as (keyof typeof CHARACTER_WIRE)[]) await t.test(name, async () => { let most = 0, fast = 0; const far: string[] = []; let last = new Map<string, THREE.Vector3>();
      play(await template(name), [[2, { gazes: 12 }]], 18, 5, undefined, (s, _, views, id) => { const now = bones(views, id);
        for (const [n, p] of now) { const d = last.has(n) ? p.distanceTo(last.get(n)!) : 0; if (d > ONE_FRAME_FOOT) far.push(`${n} ${(d * 100).toFixed(1)} cm at ${s.toFixed(2)} s`); if (s > 6 && s < 12 && /^(Wrist|LowerArm|Middle|Index)/.test(n)) most = Math.max(most, p.y); if (s < 12 && /^(Wrist|LowerArm|Foot|Head)/.test(n)) fast = Math.max(fast, d); } last = now; });
      console.log(name, 'highest of the arms', most.toFixed(2), 'm', far.slice(0, 4).join('; ')); assert.ok(most < .33, `an arm is ${most.toFixed(2)} m up`);
      // (lying down took 0.9 s)
      assert.ok(fast < .14, `a part goes ${(fast * 100).toFixed(1)} cm in one picture as it lies down`); });
  } finally { setHumanGround(null); }
});
