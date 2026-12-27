// #11159: a wave reads as one. The world's record of a wave of the library's length goes through the page's own bridge, takes
// and people onto the real rigs, window after window as the live page draws them: the hand is up from half a second in until
// the act ends, it swings while it is up, and it goes over into whatever comes next without a jump.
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
import type { Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';

await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 60, AT = T0 + 6_000_000;
const SEAT = 'fixture:seat@1', CUP = 'fixture:cup@1', BODY = 'souls:humanoid@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
/** The library's wave: a start and a way back, µs. */
const record = JSON.parse(await readFile(new URL('../../../../content/moves/wave.json', import.meta.url), 'utf8')) as { phases: { start_up_us: number; recovery_us: number } };
const UP = record.phases.start_up_us, LASTS = UP + record.phases.recovery_us;
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'wave-reads-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}

/** When the library's move goes from one phase to the next, µs from its start. */
async function endsOf(move: string): Promise<number[]> {
  const { phases } = JSON.parse(await readFile(new URL(`../../../../content/moves/${move}.json`, import.meta.url), 'utf8')) as { phases: Record<string, number> };
  let at = 0; return ['start_up_us', 'slide_us', 'recovery_us'].filter((k) => phases[k]).map((k) => (at += phases[k]));
}
/** One wave by a hand (1 left, 2 right) `begins` µs into the world's record, and what comes at once after it. */
type Wave = { hand: 1 | 2; begins?: number; next?: string; /** how long after the wave, µs */ gap?: number; /** when that goes from one phase to the next, µs */ ends?: number[]; /** another Soul, .55 m ahead, whom it is done to, or who does it too */ other?: true; seated?: true; /** a cup in the other hand */ holds?: true; size?: string };
function takesOf(w: Wave) {
  const b = new V2Bridge({ rulesVersion: 'wave-reads/1' }), rot = [Q, 0, 0, 0] as const, at = AT + (w.begins ?? 0);
  const node = (id: string, parent: string | null, kind: string, extra = {}) => ({ id, parent, kind, pos: [0, 0, 0], slot: null as number | null, rot, at: null, ...extra });
  const worn = w.size ? { body: 'ab'.repeat(32) } : {};
  if (w.size) b.looks([{ hash: 'ab'.repeat(32), size: w.size, legacy: [{ family: 'humanoid' }], resources: [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]] }]);
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', { family }),
    node('k.1', null, 'souls:kind@1', { defines: CUP, entry: enc({ owner: 'thing', points: { grip: { role: 'grip', at_mm: [0, 40, 0] } } }) }),
    node('k.2', null, 'souls:kind@1', { defines: SEAT, entry: enc({ owner: 'thing', slots: { seat: { admits: 'body', posture: 'sit', at_mm: [0, 460, 0], yaw_mdeg: 0 } } }) }),
    ...(w.seated ? [node('t.1', 'w.0', SEAT)] : []), node('b.7', w.seated ? 't.1' : 'w.0', BODY, { ...worn, soul: 'fixture-soul', ...(w.seated ? { slot: 1, at: T0 } : {}) }),
    ...(w.other ? [node('b.8', 'w.0', BODY, { pos: [550_000, 0, 0], rot: [0, 0, Q, 0], soul: 'another-soul' })] : []),
    ...(w.holds ? [node('c.1', 'b.7', CUP, { slot: 3 - w.hand })] : [])], removed: [] } } as never);
  const hand = w.hand === 1 ? 'souls:hand-left' : 'souls:hand-right', ends = (w.ends ?? [600_000, 1_500_000]).map((us) => at + LASTS + (w.gap ?? 0) + us);
  const moves = [{ body: 'b.7', name: 'souls:wave', start: at, ends: [at + UP, at + LASTS], target: null, run: 'm1', limbs: [hand] },
    ...(w.next ? [{ body: 'b.7', name: `souls:${w.next}`, start: at + LASTS + (w.gap ?? 0), ends, target: w.other ? 'b.8' : null, run: 'm2', ...(w.next === 'wave' ? { limbs: [hand] } : {}) }] : []),
    ...(w.other ? [{ body: 'b.8', name: `souls:${w.next}`, start: at + LASTS + (w.gap ?? 0), ends, target: 'b.7', run: 'm3' }] : [])];
  for (let n = 0; n < 24; n++) {
    const from = T0 + n * PART;
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples: [], moves: moves.filter((m) => m.start >= from && m.start < from + PART), runEnds: [], nodes: [], carryChanges: [] } } as never);
  }
  const chunks = (b.view.takes.chunks as unknown as { take: Take }[]).slice().sort((x, y) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity();
  return { at, takes: chunks.map((c) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) })) };
}
/** A sample without the look its id picks, in the poses it comes from too (a pose of another look is none to come from). */
function plain<T extends object>({ bodyModel: _, ...p }: T & { bodyModel?: unknown }): T {
  const o = p as Record<string, { sample?: object; startSample?: object; history?: { sample: object }[] } | undefined>;
  for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) { const from = o[k]; if (from) o[k] = { ...from, ...(from.sample ? { sample: plain(from.sample) } : {}), ...(from.history ? { history: from.history.map((h) => ({ ...h, sample: plain(h.sample) })) } : {}) }; }
  if (o.seatGlide?.startSample) o.seatGlide = { ...o.seatGlide, startSample: plain(o.seatGlide.startSample) };
  return p as T;
}
type Frame = { s: number; activity: string; hand: 'left' | 'right'; lift: number; aside: number; palms: THREE.Vector3[]; /** how each hand is turned, in the world */ turned: THREE.Quaternion[]; /** of the raised arm */ shape: Shape };
/** An arm in the body's own axes (ahead, out to its own side, up), from its shoulder: where the palm and the elbow are, where the palm
 *  faces, and how far its middle finger is bent from the line of the hand, degrees. */
type Shape = { palm: THREE.Vector3; elbow: THREE.Vector3; faces: THREE.Vector3; bent: number };
function shapeOf(a: Arm, body: THREE.Quaternion): Shape {
  const own = body.clone().invert(), out = (v: THREE.Vector3) => { v.applyQuaternion(own); v.z *= -a.side; return v; }, at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
  const from = at(a.upper), wrist = at(a.hand), knuckle = at(a.fingers[5]), tip = at(a.fingers[7]);
  return { palm: out(a.hand.localToWorld(a.palmLocal.clone()).sub(from)), elbow: out(at(a.lower).sub(from)), faces: out(new THREE.Vector3().crossVectors(a.curlAxis!, a.palmLocal).normalize().applyQuaternion(a.hand.getWorldQuaternion(new THREE.Quaternion()))),
    bent: tip.sub(knuckle).angleTo(knuckle.clone().sub(wrist)) * 180 / Math.PI };
}
/** Every picture from 0.6 s before the wave to 2.4 s after it began, `phase` s into the idle turns. `opens`: the page opens this long
 *  after the wave began, µs, and has nothing of the world's record from before the half second it opens in. */
function play(tpl: Awaited<ReturnType<typeof template>>, w: Wave, phase = 0, opens?: number): Frame[] {
  const all = takesOf(w), at = all.at, from = opens ?? -600_000, until = 2_400_000, out: Frame[] = [], first = (at + from) / 50_000;
  const takes = opens === undefined ? all.takes : all.takes.filter((x) => x.take.startTick + x.take.ticks > first);
  const picture = () => ({ object: new THREE.Mesh(new THREE.BoxGeometry(.08, .08, .08), new THREE.MeshBasicMaterial()), grip: [0, .04, 0] as [number, number, number], bounds: { min: [-.04, 0, -.04] as [number, number, number], max: [.04, .08, .04] as [number, number, number] }, dispose() {} });
  const people = new TakePeople(takes[0].take, { heldPicture: picture as never }), views = (people as unknown as { humans: HumanViews }).humans;
  const setFrame = views.setFrame.bind(views); // (each rig in turn, whatever look the id picks)
  views.setFrame = (s, ...more) => setFrame(s.map((p) => plain(p) as never), ...more);
  people.setTemplates([tpl]);
  try {
    for (let k = 0, t = at + from; t < at + until; t = at + from + ++k * FRAME) {
      const tick = t / 50_000, { take, walked } = takes.find((x) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
      people.setTake(take, walked);
      people.setWaterHistory(takes.map((x) => x.take).filter((x) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80));
      people.show((tick - take.startTick) * 0.05, t / 1e6 + phase);
      people.heldAgain();
      const [id, bones] = Object.entries(views.bones()).find(([id]) => !id.includes('another'))!, root = views.bodyObject(id)!, arms = (bones as unknown as { arms: { side: 'left' | 'right'; palm: [number, number, number] }[] }).arms;
      root.updateMatrixWorld(true);
      const head = root.getObjectByName('Head')!.getWorldPosition(new THREE.Vector3()), palms = arms.map((a) => new THREE.Vector3(...a.palm)), up = palms.map((p) => p.y).indexOf(Math.max(...palms.map((p) => p.y)));
      const rigged = (views as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(id)!.arms;
      const across = new THREE.Vector3(0, 0, 1).applyQuaternion(root.getWorldQuaternion(new THREE.Quaternion()));
      out.push({ s: (t - at) / 1e6, activity: people.frame!.entities[id].activity!, hand: arms[up].side, lift: palms[up].y - head.y, aside: palms[up].clone().sub(head).dot(across), palms: palms.map((p) => p.clone().sub(root.position)), turned: rigged.map((a) => a.hand.getWorldQuaternion(new THREE.Quaternion())),
        shape: shapeOf(rigged[up], root.getWorldQuaternion(new THREE.Quaternion())) });
    }
  } finally { people.dispose(); }
  return out.slice(4); // (a held thing's picture is made from the second frame on)
}
/** The farthest a hand goes in one picture, m: a hand raised a metre in half a second goes 0.09 at its fastest; a jump is 0.7 and more. */
const ONE_FRAME = 0.13;
const farthest = (f: Frame[]) => Math.max(...f.slice(1).flatMap((x, i) => x.palms.map((p, k) => p.distanceTo(f[i].palms[k]))));
/** The most a hand turns in one picture, degrees: a clap that ends in a cheer turns it by 24; an arm that folds up and flips over, by 70 to 150. */
const ONE_TURN = 40;
const quickest = (f: Frame[]) => Math.max(...f.slice(1).flatMap((x, i) => x.turned.map((q, k) => q.angleTo(f[i].turned[k]) * 180 / Math.PI)));
/** While the hand is up: from half a second in until the act ends. */
const up = (f: Frame[]) => f.filter((x) => x.s >= 0.5 && x.s <= LASTS / 1e6 - 0.01);
const swing = (f: Frame[]) => { const a = up(f).map((x) => x.aside); return Math.max(...a) - Math.min(...a); };

/** What may follow a wave at once, how far a hand may go in one picture there, m, and whether two do it. (On the way to the floor the whole body goes along, 0.12 a picture.) */
const OUT_OF_A_WAVE: [string, number, true?][] = [['handshake', ONE_FRAME, true], ['high_five', ONE_FRAME, true], ['fist_bump', ONE_FRAME, true], ['hug', ONE_FRAME, true],
  ['push_ups', 0.17], ['sit_ups', 0.17], ['jumping_jacks', ONE_FRAME], ['press', ONE_FRAME], ['knock', ONE_FRAME], ['turn', ONE_FRAME], ['touch', ONE_FRAME], ['slump', ONE_FRAME]];
const FLOOR = ['push_ups', 'sit_ups'];

test('#11159: a wave of the library\'s length: the hand is over the head from half a second in until the act ends, and swings', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const hand of [1, 2] as const) for (const [how, extra] of [['standing', {}], ['seated', { seated: true }], ['with a cup in the other hand', { holds: true }]] as [string, Partial<Wave>][]) await t.test(`${name}, ${hand === 1 ? 'left' : 'right'}, ${how}`, () => {
        for (const phase of [0, 5]) {
          const f = play(tpl, { hand, ...extra }, phase), low = Math.min(...up(f).map((x) => x.lift));
          assert(low > 0.1, `the raised hand is ${(low * 100).toFixed(0)} cm over the head's joint at its lowest while the wave goes on`);
          assert(up(f).every((x) => x.hand === (hand === 1 ? 'left' : 'right')), 'on the hand the world names');
          assert(swing(f) > 0.1, `it swings ${(swing(f) * 100).toFixed(0)} cm from side to side`);
          assert(farthest(f) < ONE_FRAME, `no hand jumps: ${(farthest(f) * 100).toFixed(1)} cm in one picture`);
          assert(quickest(f) < ONE_TURN, `no hand flips: ${quickest(f).toFixed(0)} degrees in one picture`);
          for (const { s, shape } of up(f)) {
            assert(shape.faces.x > 0.85, `at ${s.toFixed(2)} s the palm faces ${shape.faces.toArray().map((x) => x.toFixed(2))}, not ahead`);
            assert(shape.bent < 30, `at ${s.toFixed(2)} s the fingers are bent by ${shape.bent.toFixed(0)} degrees`);
          }
          assert(f.at(-1)!.lift < 0.1 || phase === 0, 'and it is down again half a second after');
        }
      });
      await t.test(`${name}: the right hand waves as the left one does, on its own side`, () => {
        const left = up(play(tpl, { hand: 1 }, 5)), right = up(play(tpl, { hand: 2 }, 5)), mean = (f: Frame[], part: 'palm' | 'elbow') => f.reduce((m, x) => m.add(x.shape[part]), new THREE.Vector3()).divideScalar(f.length);
        for (const part of ['palm', 'elbow'] as const) assert(mean(left, part).distanceTo(mean(right, part)) < 0.08, `the ${part}: ${mean(left, part).toArray().map((x) => x.toFixed(2))} and ${mean(right, part).toArray().map((x) => x.toFixed(2))}`);
        assert(Math.abs(swing(left) - swing(right)) < 0.05, `it swings ${(swing(left) * 100).toFixed(0)} and ${(swing(right) * 100).toFixed(0)} cm`);
      });
      await t.test(`${name}: whenever the wave begins, it swings the same`, () => {
        for (const hand of [1, 2] as const) {
          const all = [0, 350_000, 750_000, 1_100_000, 1_500_000].map((begins) => swing(play(tpl, { hand, begins }, 5)));
          assert(Math.max(...all) - Math.min(...all) < 0.03, `${hand}: ${all.map((x) => (x * 100).toFixed(0)).join(', ')} cm`);
        }
      });
      await t.test(`${name}: what comes at once after it takes the hand over without a jump`, () => {
        for (const hand of [1, 2] as const) for (const next of ['clap', 'bow', 'nod', 'cheer', 'point', 'wave']) for (const phase of [0, 5]) {
          const f = play(tpl, { hand, next }, phase);
          assert.equal(f.find((x) => x.s > LASTS / 1e6 + 0.1)!.activity, next);
          assert(farthest(f) < ONE_FRAME, `${hand}, then ${next}: ${(farthest(f) * 100).toFixed(1)} cm in one picture`);
          assert(quickest(f) < ONE_TURN, `${hand}, then ${next}: the hand turns by ${quickest(f).toFixed(0)} degrees in one picture`);
        }
      });
      await t.test(`${name}: a raised hand goes over into a greeting, a hop, the floor or the work of one hand (#11203)`, async () => {
        const right = (f: Frame[], s: number) => f.reduce((a, b) => (Math.abs(b.s - s) < Math.abs(a.s - s) ? b : a)).palms[1];
        for (const [next, far, other] of OUT_OF_A_WAVE) {
          const ends = await endsOf(next);
          for (const own of other ? [ends, ends.map((us) => us / 2)] : [ends]) {
            const both = ([1, 2] as const).map((hand) => play(tpl, { hand, next, ends: own, other }));
            for (const [n, f] of both.entries()) {
              const over = f.filter((x) => x.s < LASTS / 1e6 + 0.45), how = `${n + 1}, then ${next} of ${own.at(-1)! / 1e6} s`; // (until it is whole: down on the floor a body goes on by itself)
              assert(farthest(over) < (own === ends ? far : 2 * far), `${how}: ${(farthest(over) * 100).toFixed(1)} cm in one picture`);
              assert(quickest(over) < (own === ends ? ONE_TURN : 2 * ONE_TURN), `${how}: the hand turns by ${quickest(over).toFixed(0)} degrees in one picture`);
            }
            // and out of the arm on its way down, a moment after the wave
            if (own === ends && !FLOOR.includes(next)) for (const gap of [100_000, 300_000]) {
              const f = play(tpl, { hand: 2, next, ends, other, gap }).filter((x) => x.s < (LASTS + gap) / 1e6 + 0.45), how = `${next}, ${gap / 1e3} ms after the wave`;
              assert(farthest(f) < far, `${how}: ${(farthest(f) * 100).toFixed(1)} cm in one picture`);
              assert(quickest(f) < ONE_TURN, `${how}: the hand turns by ${quickest(f).toFixed(0)} degrees in one picture`);
            }
            // two hands meet where they do whichever hand waved before
            if (!FLOOR.includes(next)) for (const hand of [1, 2] as const) {
              const f = play(tpl, { hand, next, ends: own, other, holds: true }).filter((x) => x.s < LASTS / 1e6 + 0.45), how = `${hand}, a cup in the other, then ${next} of ${own.at(-1)! / 1e6} s`;
              assert(farthest(f) < (own === ends ? far : 2 * far), `${how}: ${(farthest(f) * 100).toFixed(1)} cm in one picture`);
              assert(quickest(f) < (own === ends ? ONE_TURN : 2 * ONE_TURN), `${how}: the hand turns by ${quickest(f).toFixed(0)} degrees in one picture`);
            }
            if (other) { const meets = (LASTS + own[0]) / 1e6, d = right(both[0], meets).distanceTo(right(both[1], meets)); assert(d < 0.01, `${next}: ${(d * 100).toFixed(1)} cm from where it meets without a wave`); }
          }
        }
      });
    }
  } finally { setHumanGround(null); }
});

// (within a centimetre: how long it stood idle before the wave, and so the turn it comes back to, is not in a record that begins after it)
test('#11159: a page that opens in the middle of a wave, or as the arm comes down, shows what one that was there all along shows', async () => {
  setHumanGround(() => 0);
  try {
    const tpl = await template('woman');
    for (const next of [undefined, 'handshake', 'jumping_jacks']) for (const hand of [1, 2] as const) for (const opens of [600_000, 900_000, 1_300_000, 1_500_000]) {
      const w: Wave = { hand, next, ...(next ? { ends: await endsOf(next) } : {}), ...(next === 'handshake' ? { other: true } : {}) }, there = play(tpl, w, 5), late = play(tpl, w, 5, opens);
      for (const x of late.filter((x) => x.s < 1.7)) {
        const y = there.reduce((a, b) => (Math.abs(b.s - x.s) < Math.abs(a.s - x.s) ? b : a));
        if (Math.abs(y.s - x.s) > 1e-4) continue;
        const d = Math.max(...x.palms.map((p, k) => p.distanceTo(y.palms[k])));
        assert(d < 0.01, `hand ${hand}${next ? ', then ' + next : ''}, opened at ${opens / 1e6} s, ${x.s.toFixed(2)} s: ${(d * 100).toFixed(1)} cm apart`);
      }
    }
  } finally { setHumanGround(null); }
});
