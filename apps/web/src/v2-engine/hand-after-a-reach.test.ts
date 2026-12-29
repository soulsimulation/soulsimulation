// #8856: the hands of a standing body around a take and a put. The world's records go through the page's own bridge,
// takes and people onto the real rigs, window after window as the live page draws them. Whatever idle turn the body was in
// (folded arms, a hand at the hair) and whatever cuts the reach short, neither hand jumps, and the thing stays in the hand.
// No kind is named in the code under test.
import test from 'node:test';
import assert from 'node:assert/strict';
import { globSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { V2Bridge } from './bridge.ts';
import { seededLooksReady } from './take-bodies.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { HumanViews, REACH_LEAN_OUT, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';
import { palm, type Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { CONTACT_FADE, WorldIdleLife, type IdleSoul } from '../WorldIdleLife.ts';
import { WorldMotionHistory } from '../WorldMotionHistory.ts';

await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 60, AT = T0 + 6_000_000;
const TABLE = 'fixture:table@1', CUP = 'fixture:cup@1', BODY = 'souls:humanoid@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'hand-after-a-reach-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}

/** A take or a put by a standing body: the hand (1 left, 2 right), how far ahead and to the right the thing is (mm), and what cuts the reach
 *  short, µs after the world's moment: a walk, another move, sitting down, or the next reach. */
type Reach = { mode: 'take' | 'put'; hand: 1 | 2; ahead?: number; aside?: number; walk?: number; move?: [name: string, after: number, lasts: number]; /** How high the first thing's grip lies, mm; 800 if not said. */ high?: number;
  /** It sits all along (with a second thing or `faces`, facing them); it begins to sit down this long after; this long after it takes (or puts) a second thing, with the other hand, so far ahead and aside. */
  seated?: true; faces?: true; sitsDown?: number; then?: { after: number; ahead: number; aside: number; mode?: 'put'; /** with the same hand */ own?: true };
  /** #9685: and this long after the first moment the hand that took the first thing (the second, where the first is laid down) lays it down, so far ahead and aside. */
  lays?: { after: number; ahead: number; aside: number };
  /** #11415: it sits on the ground all along. */
  onGround?: true;
  /** #11242: another who stands before it gives it the first thing, and is given it back where it `lays` it: no table. */
  given?: true;
  /** #9788: and this long after the first moment it takes hold of a load at its feet with both hands (known 0.7 s before). */
  loads?: number;
  /** #9685: and this long after it laid the first thing down that hand takes it up again. */
  again?: number;
  /** #9637: it walks up to its place this way (degrees; 0 is straight on), and the world ends the walk, turns it to the thing and
   *  hands the thing over in one tick (the walk's last sample is dated the tick after). */
  walksIn?: number;
  /** After that: this long after the moment the world turns it to face this way (degrees); a second thing taken (`then`) turns it too.
   *  The body's size class. All of it is on a thing that moves along its course, this far a second (mm). */
  turns?: { after: number; to: number }; size?: string; rides?: number; /** The take falls this long after the start of a part of the world's record, µs. */ into?: number;
  /** What the first thing is, and where its grip is on it (mm); a cup held at 40 mm if not said. */ thing?: { kind: string; grip: [number, number, number]; /** its kind's size, mm */ size?: [number, number, number]; /** a point its kind names on its rim, mm */ rim?: [number, number, number]; /** what it takes up, m */ box?: { min: [number, number, number]; max: [number, number, number] };
    /** #11415: how it stands turned on the table, degrees (its handle ahead of the body at 0) */ turned?: number } };
const alongAt = (r: Reach, t: number) => (t - T0) / 1e6 * (r.rides ?? 0) / 1000;
const DEG = Math.PI / 180;
function takesOf(r: Reach) {
  const b = new V2Bridge({ rulesVersion: 'hand-after-a-reach/1' }), rot = [Q, 0, 0, 0] as const;
  const worn = { ...(r.size ? { body: 'ab'.repeat(32) } : {}), ...(r.onGround ? { fields: { 28: 'souls:sit' } } : {}) }, node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos, slot: null as number | null, rot, at: null, ...extra });
  const lies = r.thing?.turned ? [Math.round(Math.cos(r.thing.turned * DEG / 2) * Q), 0, Math.round(Math.sin(r.thing.turned * DEG / 2) * Q), 0] : rot, onTable = { parent: 't.1', slot: 2, pos: [0, 0, 0], rot: lies }, inHand = { parent: 'b.7', slot: r.hand, pos: [0, 0, 0], rot }, theirs = { ...inHand, parent: 'b.8' }, cup = node('c.1', r.given ? 'b.8' : 't.1', r.thing?.kind ?? CUP, [0, 0, 0], { slot: r.given ? r.hand : 2, rot: r.given ? rot : lies });
  const to = r.mode === 'take' ? inHand : onTable, sits = node('b.7', 't.1', BODY, [0, 0, 0], { ...worn, soul: 'fixture-soul', slot: 1, at: r.seated ? T0 : null }), puts = r.then?.mode === 'put', inOther = { ...inHand, slot: r.then?.own ? r.hand : 3 - r.hand }, second = node('c.2', puts ? 'b.7' : 't.1', CUP, [0, 0, 0], { slot: puts ? 3 - r.hand : 3 }), other = puts ? { ...onTable, slot: 3 } : inOther;
  const way = (r.walksIn ?? 0) * Math.PI / 180, faces = Math.atan2(r.aside ?? 0, r.ahead ?? 450), stops = AT + 50_000, facing = (a: number) => [Math.round(Math.cos(a / 2) * Q), 0, Math.round(-Math.sin(a / 2) * Q), 0];
  const floor = r.rides === undefined ? 'w.0' : 'r.1', turned = r.turns ? AT + r.turns.after : r.then && r.walksIn !== undefined ? AT + r.then.after : Infinity, turnedTo = r.turns ? r.turns.to * DEG : Math.atan2(r.then?.aside ?? 0, r.then?.ahead ?? 450);
  if (r.size) b.looks([{ hash: 'ab'.repeat(32), size: r.size, legacy: [{ family: 'humanoid' }], resources: [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]] }]);
  if (r.rides !== undefined) b.courseAt = (_f, t) => [0n, 0n, BigInt(Math.round(alongAt(r, Number(t)) * 1e6)), 0n, 0n, BigInt(r.rides! * 1000)];
  const walked = (t: number) => -Math.max(0, stops - t) * 1.35, walker = r.walksIn === undefined ? {} : { rot: facing(way) };
  const lays = r.lays ? AT + r.lays.after : Infinity, then = r.then ? AT + r.then.after : Infinity, sat = r.sitsDown === undefined ? Infinity : AT + r.sitsDown + 500_000;
  b.receive({ t: 'snapshot', s: { nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family }), ...(r.rides === undefined ? [] : [node('r.1', 'w.0', 'fixture:ride@1', [0, 0, 0], { course: new Uint8Array([1]) })]),
    node('k.1', null, 'souls:kind@1', [0, 0, 0], { defines: CUP, entry: enc({ owner: 'thing', points: { grip: { role: 'grip', at_mm: [0, 40, 0] } } }) }),
    ...(r.thing ? [node('k.3', null, 'souls:kind@1', [0, 0, 0], { defines: r.thing.kind, entry: enc({ owner: 'thing', ...(r.thing.size ? { geometry: { bounds_mm: r.thing.size } } : {}), points: { grip: { role: 'grip', at_mm: r.thing.grip }, ...(r.thing.rim ? { rim: { role: 'contact', at_mm: r.thing.rim } } : {}) } }) })] : []),
    node('k.2', null, 'souls:kind@1', [0, 0, 0], { defines: TABLE, entry: enc({ owner: 'thing', slots: r.seated || r.sitsDown !== undefined ? { seat: { admits: 'body', posture: 'sit', at_mm: [0, 460, 0], yaw_mdeg: r.seated && (r.then || r.faces) ? 90_000 : 0 } } : {} }) }), node('t.1', floor, TABLE, [0, 0, 0], { slots: [[1, 0, 460, 0, r.seated && (r.then || r.faces) ? 90_000 : 0, 1], [2, r.ahead ?? 450, (r.high ?? 800) - 40, r.aside ?? 0, 0, 1], [3, r.then?.ahead ?? 450, (r.high ?? 800) - 40, r.then?.aside ?? 0, 0, 1], ...(r.lays ? [[4, r.lays.ahead, (r.high ?? 800) - 40, r.lays.aside, 0, 1]] : [])] }), ...(r.then ? [second] : []),
    r.seated ? sits : node('b.7', floor, BODY, r.walksIn === undefined ? [0, 0, 0] : [Math.round(Math.cos(way) * walked(AT - 2_500_000)), 0, Math.round(Math.sin(way) * walked(AT - 2_500_000))], { ...worn, soul: 'fixture-soul', ...walker }), r.mode === 'put' ? { ...cup, parent: 'b.7', slot: r.hand, rot } : cup,
    // (so far off that the hands meet `ahead` and `aside` of it)
    ...(r.given ? [node('b.8', floor, BODY, [(r.ahead ?? 450) * 2_180, 0, (r.aside ?? 0) * 2_180], { soul: 'fixture-soul-8', rot: facing(faces + Math.PI) })] : [])], removed: [] } } as never);
  const moves = r.move ? [{ body: 'b.7', name: r.move[0], start: AT + r.move[1], ends: [AT + r.move[1] + r.move[2] / 2, AT + r.move[1] + r.move[2]], target: null as string | null, run: 'm' }] : [];
  if (r.sitsDown !== undefined) moves.push({ body: 'b.7', name: 'souls:sit', start: sat - 500_000, ends: [sat, sat + 300_000], target: 't.1', run: 's' });
  for (let n = 0; n < 20; n++) {
    const from = T0 + n * PART - (r.into ?? 0), here = (t: number) => t >= from && t < from + PART, samples: unknown[] = [];
    if (r.walk !== undefined) for (let t = AT + r.walk; t <= AT + r.walk + 3_000_000; t += 50_000) if (here(t)) samples.push(['b.7', floor, null, t, 0, 0, -Math.round((t - AT - r.walk) * 1.3)]);
    if (r.walksIn !== undefined) for (let t = AT - 2_500_000; t <= stops; t += 50_000) if (here(t)) samples.push(['b.7', floor, null, t, Math.round(Math.cos(way) * walked(t)), 0, Math.round(Math.sin(way) * walked(t))]);
    samples.sort((x, y) => (x as number[])[3] - (y as number[])[3]);
    b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples, moves: moves.filter((m) => here(m.start)), runEnds: [],
      nodes: [...(r.walksIn !== undefined && here(stops) ? [node('b.7', floor, BODY, [0, 0, 0], { ...worn, soul: 'fixture-soul', rot: facing(faces) })] : []), ...(r.walksIn !== undefined && r.walk !== undefined && here(AT + r.walk) ? [node('b.7', floor, BODY, [0, 0, -Math.round((from + PART - AT - r.walk) * 1.3)], { ...worn, soul: 'fixture-soul', rot: facing(-Math.PI / 2) })] : []), ...(here(turned) ? [node('b.7', floor, BODY, [0, 0, 0], { ...worn, soul: 'fixture-soul', rot: facing(turnedTo) })] : []), ...(here(AT) || here(lays) && r.mode === 'take' ? [{ ...cup, parent: here(lays) ? r.given ? 'b.8' : 't.1' : to.parent, slot: here(lays) ? r.given ? r.hand : 4 : to.slot, rot: here(lays) ? cup.rot : to.rot }] : []), ...(here(sat) ? [sits] : []), ...(here(then) ? [{ ...second, parent: other.parent, slot: other.slot }] : []), ...(here(lays) && r.mode === 'put' ? [{ ...second, parent: 't.1', slot: 4 }] : []), ...(r.again !== undefined && here(AT + r.again) ? [{ ...cup, parent: 'b.7', slot: r.hand }] : [])],
      carryChanges: [...(here(AT) ? [{ at: AT, node: 'c.1', pose: to }] : []), ...(here(then) ? [{ at: then, node: 'c.2', pose: other }] : []), ...(here(lays) ? [{ at: lays, node: r.mode === 'put' ? 'c.2' : 'c.1', pose: r.given ? theirs : { ...onTable, slot: 4 } }] : []), ...(r.again !== undefined && here(AT + r.again) ? [{ at: AT + r.again, node: 'c.1', pose: inHand }] : [])] } } as never);
  }
  const chunks = (b.view.takes.chunks as unknown as { take: Take }[]).slice().sort((x, y) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity();
  return chunks.map((c) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never), chunk: c as unknown as Chunk }));
}
type Chunk = Parameters<WorldMotionHistory['history']>[1];
type Frame = { ms: number; activity: string; palm: Record<'left' | 'right', THREE.Vector3>; holds: boolean; body: HumanViews; root: THREE.Object3D };
/** A sample without the look its id picks, in the poses it comes from too (a pose of another look is none to come from). */
function plain<T extends object>({ bodyModel: _, ...p }: T & { bodyModel?: unknown }): T {
  const o = p as Record<string, { sample?: object; startSample?: object; history?: { sample: object }[] } | undefined>;
  for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) { const from = o[k]; if (from) o[k] = { ...from, ...(from.sample ? { sample: plain(from.sample) } : {}), ...(from.history ? { history: from.history.map((h) => ({ ...h, sample: plain(h.sample) })) } : {}) }; }
  if (o.seatGlide?.startSample) o.seatGlide = { ...o.seatGlide, startSample: plain(o.seatGlide.startSample) };
  return p as T;
}
/** Every picture from `before` µs before the world's moment (0.6 s) to 2.4 s after it, at 60 a second, `phase` s into the idle turns.
 *  `elsewhere`: looking back from a time when the things lie somewhere again, so the page has no picture of them for the hand.
 *  `cold`: the page opens with the first of these pictures, and its stream begins with the part that one lies in (#10441). */
function play(tpl: Awaited<ReturnType<typeof template>>, r: Reach, phase: number, each?: (f: Frame) => void, before = 600_000, elsewhere = false, cold = false): Frame[] {
  const takes = takesOf(r), stream = new WorldMotionHistory(null, new AbortController().signal), gait = new RecordedGaitContinuity(), first = takes.find((x) => (AT - before) / 50_000 < x.take.startTick + x.take.ticks)!.take.startTick; let inLayer = true;
  const picture = (_entry?: unknown, mode?: string) => { if (mode !== 'probe' && (inLayer || elsewhere)) return null; const object = new THREE.Mesh(new THREE.BoxGeometry(.08, .08, .08), new THREE.MeshBasicMaterial()); return { object, grip: r.thing?.box ? r.thing.grip.map((n) => n / 1000) as [number, number, number] : [0, .04, 0] as [number, number, number], bounds: r.thing?.box ?? { min: [-.04, 0, -.04] as [number, number, number], max: [.04, .08, .04] as [number, number, number] }, dispose() { object.geometry.dispose(); } }; };
  const people = new TakePeople(takes[0].take, { heldPicture: picture as never }), views = (people as unknown as { humans: HumanViews }).humans, out: Frame[] = [];
  let until = Infinity; // (until it takes hold of the load, s)
  const load = { hands: { left: [.45, .25, -.25], right: [.45, .25, .25] }, at: { p: [0, 0, 0], yaw: 0 }, known: .7 }, stoop = () => until >= 0 && until <= .7 ? { stoop: { down: { ...load, before: until } } } : {};
  const setFrame = views.setFrame.bind(views); views.setFrame = (s, ...more) => setFrame(s.map((p) => ({ ...plain(p), ...stoop() }) as never), ...more); // each rig in turn, whatever look the id picks
  people.setTemplates([tpl]);
  try {
    for (let k = 0, t = AT - before; t < AT + 2_400_000; t = AT - before + ++k * FRAME) {
      const tick = t / 50_000, { take, walked } = takes.find((x) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
      if (r.loads !== undefined) until = (AT + r.loads - t) / 1e6;
      if (cold) {
        const live = takes.map((x) => x.chunk).filter((c) => c.fromTick >= first && c.toTick <= tick + 40), own = live.find((c) => c.take === take)!;
        void stream.start(live, tick + 30, 30, 'same', () => 'same');
        people.setTake(take, gait.offsets(live as never, own as never)); people.setWaterHistory(stream.history(live, own, tick).map((c) => c.take));
      } else { people.setTake(take, walked); people.setWaterHistory(takes.map((x) => x.take).filter((x) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80)); } // the windows the live page keeps (WorldMotionHistory)
      people.show((tick - take.startTick) * 0.05, t / 1e6 + phase);
      inLayer = !people.heldEntriesOf(Object.keys(views.bones())[0])?.entries.length; people.heldAgain();
      const [id, bones] = Object.entries(views.bones())[0], root = views.bodyObject(id)!, arms = (bones as unknown as { arms: { side: 'left' | 'right'; palm: [number, number, number] }[] }).arms;
      const held = (views as unknown as { heldPictures: Map<string, Map<string, unknown>> }).heldPictures.get(id);
      const f = { ms: (t - AT) / 1000, activity: people.frame!.entities[id].activity!, palm: Object.fromEntries(arms.map((a) => [a.side, new THREE.Vector3(...a.palm).sub(root.position)])) as Frame['palm'], holds: !!held?.size, body: views, root };
      out.push(f); each?.(f);
    }
  } finally { people.dispose(); }
  return out.slice(4); // (a held thing's picture is made from the second frame on)
}
/** The farthest a hand goes in one frame, m. Lowered out of the hair into a reach, a hand peaks at 0.11; the jumps were 0.25 to 0.91. */
const ONE_FRAME = 0.12;
const REACHES: [string, Reach][] = [['a take with the left hand', { mode: 'take', hand: 1 }], ['a take with the right hand', { mode: 'take', hand: 2 }], ['a put', { mode: 'put', hand: 1 }],
  ['a take a walk cuts short', { mode: 'take', hand: 1, walk: 100_000 }], ['a put a walk cuts short', { mode: 'put', hand: 1, walk: 400_000 }],
  ['a take a wave cuts short', { mode: 'take', hand: 1, move: ['souls:wave', 400_000, 2_000_000] }], ['a nod just after a take', { mode: 'take', hand: 1, move: ['souls:nod', 900_000, 1_500_000] }],
  // beyond the arm, the body leans over for it (below): in, out, and straightening when cut short
  ['a far take', { mode: 'take', hand: 1, ahead: 900, aside: 350 }], ['a far put', { mode: 'put', hand: 2, ahead: 900, aside: 350 }], ['a far take a walk cuts short', { mode: 'take', hand: 1, ahead: 900, walk: 100_000 }],
  ['a far take a wave cuts short', { mode: 'take', hand: 1, ahead: 900, move: ['souls:wave', 400_000, 2_000_000] }]];

test('#8856: around a standing take or put neither hand jumps, whatever the body did before and does next, and the thing stays in the hand', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES) await t.test(`${name}: ${what}`, () => {
        for (const phase of [0, 2.5, 5, 10, 17.5]) {
          const f = play(tpl, r, phase), far: string[] = [];
          for (let i = 1; i < f.length; i++) for (const side of ['left', 'right'] as const) { const d = f[i].palm[side].distanceTo(f[i - 1].palm[side]); if (d > ONE_FRAME) far.push(`${side} ${d.toFixed(2)} m at ${f[i].ms.toFixed(0)} ms, ${f[i - 1].activity} to ${f[i].activity}`); }
          assert.deepEqual(far, [], `${phase} s into the idle turns`);
          for (const x of f) if (Math.abs(x.ms) > 1) assert.equal(x.holds, r.mode === 'take' ? x.ms > 0 : x.ms < 0, `${x.ms.toFixed(0)} ms: the thing in the hand or not`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

/** At one moment, in the body's own frame (m, rad): the palm from the thing's grip, how far the chest is bent forward, where the
 *  head is and how far it looks from the thing, and the feet. */
function stance(f: Frame, grip: THREE.Vector3) {
  const v = [...(f.body as unknown as { views: Map<string, { spine: { body: THREE.Object3D; torso: THREE.Object3D; head: THREE.Object3D }; legs: { foot: THREE.Object3D }[] }> }).views.values()][0];
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()).sub(f.root.position), head = at(v.spine.head), hips = at(v.spine.body);
  const faces = new THREE.Vector3(0, 0, 1).applyQuaternion(v.spine.head.getWorldQuaternion(new THREE.Quaternion()));
  return { short: f.palm.left.distanceTo(grip), bent: Math.atan2(head.x - hips.x, head.y - hips.y), hips, looksOff: faces.angleTo(grip.clone().sub(head)), feet: v.legs.map((l) => at(l.foot)) };
}
test('#8856: a standing body leans over for a thing beyond its arm, its feet where they were and its eyes on it, and hardly for a near one', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      const lean = (ahead: number, aside: number) => {
        const grip = new THREE.Vector3(ahead / 1000, 0.8, aside / 1000), seen: { ms: number; s: ReturnType<typeof stance> }[] = [];
        play(tpl, { mode: 'take', hand: 1, ahead, aside }, 17.5, (f) => seen.push({ ms: f.ms, s: stance(f, grip) }));
        const near = (ms: number) => seen.reduce((a, b) => (Math.abs(b.ms - ms) < Math.abs(a.ms - ms) ? b : a)).s;
        return { before: near(-500), out: near(0), after: near(1_000), seen };
      };
      await t.test(`${name}: 0.97 m away`, () => {
        const { before, out, after, seen } = lean(900, 350);
        assert.ok(out.bent > 35 * DEG && out.bent < 60 * DEG, `bent ${(out.bent / DEG).toFixed(0)} degrees`);
        assert.ok(out.short < 0.3, `the palm ${out.short.toFixed(2)} m short of it`); // 0.49 to 0.50 before: the rest is for the world, which lets a thing be taken from here
        assert.ok(out.looksOff < 0.35, `the head looks ${(out.looksOff / DEG).toFixed(0)} degrees past it`);
        assert.ok(out.hips.x < before.hips.x && before.hips.y - out.hips.y < 0.03, 'the hips go back, not down');
        for (const { ms, s } of seen) s.feet.forEach((foot, i) => assert.ok(foot.distanceTo(before.feet[i]) < 0.02, `${ms.toFixed(0)} ms: a foot ${(foot.distanceTo(before.feet[i]) * 1000).toFixed(0)} mm from where it stood`));
        for (let i = 1; i < seen.length; i++) assert.ok(Math.abs(seen[i].s.bent - seen[i - 1].s.bent) < 6 * DEG, `${seen[i].ms.toFixed(0)} ms: the body bends ${((seen[i].s.bent - seen[i - 1].s.bent) / DEG).toFixed(0)} degrees in one frame`);
        assert.ok(Math.abs(after.bent - before.bent) < 3 * DEG, 'upright again');
      });
      await t.test(`${name}: within the arm`, () => {
        const { out } = lean(350, -100);
        assert.ok(out.short < 0.03, `the palm ${out.short.toFixed(2)} m from it`);
        assert.ok(out.bent < 15 * DEG, `bent ${(out.bent / DEG).toFixed(0)} degrees`);
      });
    }
  } finally { setHumanGround(null); }
});

/** The farthest a knee goes in one frame of a reach, m: a far lean moves them by 0.018 at most; turned aside at once they went 0.08. */
const KNEE_FRAME = 0.025;
test('#8856: the knees go with the lean of a reach, in no frame at once, from its first to its last', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES.filter(([, r]) => r.walk === undefined && r.move?.[0] !== 'souls:nod')) await t.test(`${name}: ${what}`, () => { // (a walk and a nod move the knees by themselves, as they did)
        for (const phase of [0, 5, 17.5]) {
          const far: string[] = []; let was: THREE.Vector3[] | null = null;
          play(tpl, r, phase, (f) => {
            const legs = [...(f.body as unknown as { views: Map<string, { legs: { lower: THREE.Object3D }[] }> }).views.values()][0].legs, now = legs.map((l) => l.lower.getWorldPosition(new THREE.Vector3()).sub(f.root.position));
            now.forEach((knee, i) => { const d = was ? knee.distanceTo(was[i]) : 0; if (d > KNEE_FRAME) far.push(`${i ? 'right' : 'left'} knee ${(d * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`); }); was = now;
          });
          assert.deepEqual(far, [], `${phase} s into the idle turns`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

/** How far a knee's step in one frame may stand out from the larger of the steps beside it, m: 0.015 to 0.019 when the feet were let go at the world's moment. */
const KNEE_HITCH = 0.004;
test('#8856: the knees do not hitch in the frame the thing comes to the hand or leaves it', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES.filter(([, r]) => r.walk === undefined && !r.move)) await t.test(`${name}: ${what}`, () => {
        for (const phase of [0, 5, 17.5]) {
          const at: { ms: number; activity: string; knees: THREE.Vector3[] }[] = [], hitches: string[] = [];
          play(tpl, r, phase, (f) => at.push({ ms: f.ms, activity: f.activity, knees: [...(f.body as unknown as { views: Map<string, { legs: { lower: THREE.Object3D }[] }> }).views.values()][0].legs.map((l) => l.lower.getWorldPosition(new THREE.Vector3()).sub(f.root.position)) }));
          const step = (i: number, knee: number) => at[i].knees[knee].distanceTo(at[i - 1].knees[knee]);
          for (let i = 2; i < at.length - 1; i++) if (at[i - 1].activity === 'reach' && at[i].activity === 'reach') for (const knee of [0, 1]) {
            const out = step(i, knee) - Math.max(step(i - 1, knee), step(i + 1, knee));
            if (out > KNEE_HITCH) hitches.push(`${knee ? 'right' : 'left'} knee ${(step(i, knee) * 1000).toFixed(0)} mm at ${at[i].ms.toFixed(0)} ms, ${(out * 1000).toFixed(0)} more than beside it`);
          }
          assert.deepEqual(hitches, [], `${phase} s into the idle turns`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

// #8874: nor in the frame a wave or a nod cuts the reach short, or while its feet are let go after it (over a while, not at once)
test('#8874: the knees do not hitch in the frame a wave or a nod cuts a reach short, nor as its feet are let go', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of REACHES.filter(([, r]) => r.move)) await t.test(`${name}: ${what}`, () => {
        for (const phase of [0, 5, 17.5]) {
          const at: { ms: number; activity: string; knees: THREE.Vector3[] }[] = [], hitches: string[] = [];
          play(tpl, r, phase, (f) => at.push({ ms: f.ms, activity: f.activity, knees: [...(f.body as unknown as { views: Map<string, { legs: { lower: THREE.Object3D }[] }> }).views.values()][0].legs.map((l) => l.lower.getWorldPosition(new THREE.Vector3()).sub(f.root.position)) }));
          const step = (i: number, knee: number) => at[i].knees[knee].distanceTo(at[i - 1].knees[knee]);
          const cut = at.findIndex((f, i) => i > 0 && at[i - 1].activity === 'reach' && f.activity !== 'reach');
          for (let i = Math.max(cut, 2); cut > 0 && i < at.length - 1 && at[i].ms <= at[cut].ms + REACH_LEAN_OUT * 1000 + 100; i++) for (const knee of [0, 1]) {
            const out = step(i, knee) - Math.max(step(i - 1, knee), step(i + 1, knee));
            if (out > KNEE_HITCH) hitches.push(`${knee ? 'right' : 'left'} knee ${(step(i, knee) * 1000).toFixed(0)} mm at ${at[i].ms.toFixed(0)} ms (${at[i].activity}), ${(out * 1000).toFixed(0)} more than beside it`);
          }
          assert.deepEqual(hitches, [], `${phase} s into the idle turns`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

/** The farthest the chest turns in one frame, degrees: 6 in a far lean's own swing, 8 as a body sits down out of it (main, which has
 *  no lean, 8 too); the lean dropped at once was 20 to 58, and the next place's taken at once 25 to 60. */
const TORSO_FRAME = 10;
/** The farthest a hand goes in one frame, m, as a body turns round and sits down out of a far lean: 0.128, 0.130 and 0.129 one after the other, no jump (#9684: those were 0.35 to 0.38). It was 0.121 while the body sank evenly on the way to the seat; since #11713 it stays up longer and the hand has farther to come. */
const SITS_DOWN = 0.131;
const GOES_ON: [string, Reach][] = [...[100_000, 300_000, 600_000].map((at): [string, Reach] => [`sits down ${at / 1e6} s after a far take`, { mode: 'take', hand: 1, ahead: 900, sitsDown: at }]), ['sits down 0.3 s after a far put', { mode: 'put', hand: 2, ahead: 900, aside: 350, sitsDown: 300_000 }],
  ...[500_000, 900_000, 1_300_000].map((after): [string, Reach] => [`takes a near thing with the other hand ${after / 1e6} s after a far one`, { mode: 'take', hand: 1, ahead: 900, aside: -200, then: { after, ahead: 400, aside: 200 } }]),
  ['takes a far thing with the other hand 0.5 s after a near one', { mode: 'take', hand: 2, ahead: 400, aside: 200, then: { after: 500_000, ahead: 900, aside: -200 } }], ['takes two far things, one with each hand', { mode: 'take', hand: 1, ahead: 900, aside: -300, then: { after: 500_000, ahead: 900, aside: 300 } }]];
test('#8856: a body that sits down out of the lean of a reach, or goes on to another place, goes over to it and does not change in one frame', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of GOES_ON) await t.test(`${name}: ${what}`, () => {
        const far: string[] = []; let was: { torso: THREE.Quaternion; palm: Frame['palm'] } | null = null;
        play(tpl, r, 8, (f) => {
          const v = [...(f.body as unknown as { views: Map<string, { spine: { torso: THREE.Object3D } }> }).views.values()][0], now = { torso: v.spine.torso.getWorldQuaternion(new THREE.Quaternion()), palm: f.palm };
          if (was) {
            const turned = now.torso.angleTo(was.torso) / DEG; if (turned > TORSO_FRAME) far.push(`the chest ${turned.toFixed(0)} degrees at ${f.ms.toFixed(0)} ms`);
            if (f.ms > -500) for (const side of ['left', 'right'] as const) { const d = now.palm[side].distanceTo(was.palm[side]); if (d > (r.then ? ONE_FRAME : SITS_DOWN)) far.push(`the ${side} hand ${d.toFixed(2)} m at ${f.ms.toFixed(0)} ms`); }
          }
          was = now;
        });
        assert.deepEqual(far, []);
      });
    }
  } finally { setHumanGround(null); }
});
test('#8856, #9684: a seated body reaches without the lean of one on its feet, and only the hand that reached goes from there to what comes next', async () => {
  setHumanGround(() => 0);
  try {
    const tpl = await template('casual');
    for (const move of [undefined, ['souls:nod', 900_000, 1_500_000], ['souls:wave', 400_000, 2_000_000]] as Reach['move'][]) for (const mode of ['take', 'put'] as const) {
      let faded = 0;
      const frames = play(tpl, { mode, hand: 1, ahead: 400, seated: true, move }, 8, (f) => {
        const v = [...(f.body as unknown as { views: Map<string, { base: string; prevReach?: { sits?: boolean }[]; heldArmOrigin?: { hands: string[]; sample: { stood?: boolean } } }> }).views.values()][0];
        assert.equal(v.base, 'sit'); assert.ok(!v.prevReach?.some((left) => !left.sits), 'nothing it left leans');
        if (v.heldArmOrigin) { faded++; assert.deepEqual(v.heldArmOrigin.hands, ['left'], `${f.ms.toFixed(0)} ms: the hand that never held gives up nothing`); }
      });
      assert.ok(frames.some((f) => f.activity === 'reach') && faded > 0, 'it reaches, and its holding hand fades');
    }
  } finally { setHumanGround(null); }
});

/** The hand that holds, as it is drawn: how far the middle of its palm (between the wrist and the middle knuckle, not the
 *  rig's fixed palm point) is from the thing's grip, m, and how far the hand is bent against the forearm, rad. */
function grasp(f: Frame, side: 'left' | 'right') {
  type ArmBones = { side: number; lower: THREE.Object3D; hand: THREE.Object3D; fingers: THREE.Object3D[] };
  const inner = f.body as unknown as { views: Map<string, { arms: ArmBones[] }>; heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> };
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()), arm = [...inner.views.values()][0].arms.find((a) => (a.side > 0 ? 'left' : 'right') === side)!;
  const thing = [...[...inner.heldPictures.values()][0].values()][0].picture.object, grip = thing.localToWorld(new THREE.Vector3(0, .04, 0));
  const wrist = at(arm.hand), knuckle = at(arm.fingers[5]);
  return { off: wrist.clone().lerp(knuckle, .5).distanceTo(grip), bent: wrist.clone().sub(at(arm.lower)).angleTo(knuckle.clone().sub(wrist)) };
}
test('#8856: from the moment of a take the grip of the thing is at the middle of the hand as it is drawn, and the wrist stays straight, whatever the idle turn does with the arms', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['the left hand', { mode: 'take', hand: 1 }], ['the right hand', { mode: 'take', hand: 2 }], ['the left hand, far', { mode: 'take', hand: 1, ahead: 900, aside: 350 }]] as [string, Reach][]) await t.test(`${name}: ${what}`, () => {
        // the idle turns at these moments: none, folded arms, looking round (a hand at the hair), hands on the hips
        for (const phase of [8, 36, 76, 1]) {
          const off: string[] = [], bent: string[] = [];
          play(tpl, r, phase, (f) => {
            if (f.ms < 1 || !f.holds) return;
            const g = grasp(f, r.hand === 1 ? 'left' : 'right');
            if (g.off > 0.015) off.push(`${(g.off * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`);
            if (f.ms > 800 && g.bent > 20 * DEG) bent.push(`${(g.bent / DEG).toFixed(0)} degrees at ${f.ms.toFixed(0)} ms`); // (over the table the hand lies level)
          });
          assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the thing beside the palm`);
          assert.deepEqual([bent.length, bent[0], bent.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the wrist`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

/** #8876: the page moves a posed body once more before the draw (idle life: breathing, a turn to the Soul it talks to, a
 *  shift of weight, a look round) and puts it back after. Each frame here does what the page does then (LiveWorld): idle
 *  life, then `followHands`. Returns, m, how far the thing's grip is from the palm that holds it, as drawn, before and
 *  after `followHands`; how far idle life moved each palm (m, world); and whether the world says a hand of the body touches
 *  a place (`handAt`, `otherAt`; the page reads the same fields of the world's frame). `near`: a Soul 1 m off to the side,
 *  which the body talks to (standing) or which faces it (seated). */
function afterIdleLife(f: Frame, life: WorldIdleLife, seconds: number, r: Reach, near: boolean) {
  const inner = f.body as unknown as { views: Map<string, { arms: (Arm & { side: number })[]; handAt?: unknown; otherAt?: unknown; prop?: { obj: THREE.Object3D } }>; heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D; grip: readonly number[] }; hand: 'left' | 'right' }>> };
  const [id, view] = [...inner.views][0], root = f.root, p = root.position.toArray() as [number, number, number];
  const yaw = -new THREE.Euler().setFromQuaternion(root.quaternion, 'YXZ').y, side = yaw + 1.0, seated = !!r.seated;
  const handContact = !!(view.handAt || view.otherAt), sideOf = (a: { side: number }) => (a.side > 0 ? 'left' : 'right');
  const self: IdleSoul = { id, root, p, yaw, activity: f.activity, speaking: false, seated, attention: near && !seated ? ['near'] : undefined, handContact };
  const at: [number, number, number] = [p[0] + Math.cos(side), p[1], p[2] + Math.sin(side)];
  const other: IdleSoul = { id: 'near', root: null, p: at, yaw: Math.atan2(p[2] - at[2], p[0] - at[0]), activity: 'idle', speaking: true };
  const off = () => {
    let most = 0;
    for (const { picture, hand } of inner.heldPictures.get(id)?.values() ?? []) {
      const arm = view.arms.find((a) => (a.side > 0 ? 'left' : 'right') === hand)!;
      most = Math.max(most, picture.object.localToWorld(new THREE.Vector3(...picture.grip)).distanceTo(palm(arm, new THREE.Vector3())));
    }
    // one thing is drawn in place of all a body holds that the page has no picture of: with two it is in one of the hands
    if (view.prop?.obj.visible) { root.updateMatrixWorld(true); most = Math.min(...view.arms.filter((a) => r.then || sideOf(a) === (r.hand === 1 ? 'left' : 'right')).map((a) => view.prop!.obj.getWorldPosition(new THREE.Vector3()).distanceTo(palm(a, new THREE.Vector3())))); }
    return most;
  };
  const posed = view.arms.map((a) => palm(a, new THREE.Vector3()));
  life.apply(near ? [self, other] : [self], seconds, 1 / 60);
  root.updateMatrixWorld(true);
  const moved = Object.fromEntries(view.arms.map((a, i) => [sideOf(a), palm(a, new THREE.Vector3()).sub(posed[i])])) as Record<'left' | 'right', THREE.Vector3>;
  const before = off();
  f.body.followHands();
  const after = off();
  life.restore();
  root.updateMatrixWorld(true);
  return { before, after, moved, handContact };
}
test('#8876: a thing in the hand stays at the palm after idle life turns the body and shifts its weight, alone or with a Soul near, standing and seated', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['standing, the left hand', { mode: 'take', hand: 1 }], ['standing, the right hand', { mode: 'take', hand: 2 }], ['standing, far', { mode: 'take', hand: 1, ahead: 900, aside: 350 }],
        ['seated, the left hand', { mode: 'take', hand: 1, ahead: 400, seated: true }], ['seated, the right hand', { mode: 'take', hand: 2, ahead: 400, seated: true }]] as [string, Reach][])
        for (const near of [false, true]) await t.test(`${name}: ${what}, ${near ? 'a Soul near' : 'nobody near'}`, () => {
          for (const phase of [8, 36]) {
            const life = new WorldIdleLife(), off: string[] = [];
            let before = 0, frames = 0;
            play(tpl, r, phase, (f) => {
              if (f.ms < 1 || !f.holds) return;
              const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + phase, r, near);
              frames++; before = Math.max(before, d.before);
              if (d.after > 0.01) off.push(`${(d.after * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms, ${f.activity}`);
            });
            const key = `${what}, ${near ? 'near' : 'alone'}`; most[key] = Math.max(most[key] ?? 0, before);
            assert(frames > 60, 'the thing is held');
            assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the grip off the palm`);
          }
        });
    }
  } finally { setHumanGround(null); t.diagnostic(`without followHands, the most mm: ${JSON.stringify(Object.fromEntries(Object.entries(most).map(([k, v]) => [k, Math.round(v * 1000)])))}`); }
});
test('#8876: a thing in the hand still follows the hand when the body walks off or sits down with it', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['walks off', { mode: 'take', hand: 1, walk: 100_000 }], ['walks off after a far take', { mode: 'take', hand: 1, ahead: 900, walk: 100_000 }], ['sits down', { mode: 'take', hand: 1, ahead: 900, sitsDown: 300_000 }]] as [string, Reach][])
        for (const near of [false, true]) await t.test(`${name}: ${what}, ${near ? 'a Soul near' : 'nobody near'}`, () => {
          const life = new WorldIdleLife(), off: string[] = [], seen = new Set<string>();
          let frames = 0;
          play(tpl, r, 8, (f) => {
            if (f.ms < 1 || !f.holds) return;
            const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + 8, r, near);
            frames++; seen.add(f.activity);
            if (d.after > 0.01) off.push(`${(d.after * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms, ${f.activity}`);
          });
          assert(frames > 60, 'the thing is held');
          assert(seen.has(r.walk !== undefined ? 'walk' : 'sit'), `it ${what}: ${[...seen]}`);
          assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], 'the grip off the palm');
        });
    }
  } finally { setHumanGround(null); }
});
/** The most idle life may move a hand in one frame, m: as it starts to turn a body to a Soul 1 m away, about 0.02. */
const IDLE_STEP = 0.04;
test('#8876: while the world says a hand touches a place, idle life does not move that hand, and lets it go and takes it up again without a step', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number> = {}, steps: Record<string, number> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['a take', { mode: 'take', hand: 1 }], ['a far take', { mode: 'take', hand: 1, ahead: 900, aside: 350 }], ['a put', { mode: 'put', hand: 2 }], ['a seated take', { mode: 'take', hand: 1, ahead: 400, seated: true }]] as [string, Reach][])
        for (const near of [false, true]) await t.test(`${name}: ${what}, ${near ? 'a Soul near' : 'nobody near'}`, () => {
          for (const phase of [8, 36]) {
            const life = new WorldIdleLife(), side = r.hand === 1 ? 'left' : 'right', moved: string[] = [], stepped: string[] = [];
            let since: number | undefined, last: Record<'left' | 'right', THREE.Vector3> | undefined, touched = 0;
            play(tpl, r, phase, (f) => {
              const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + phase, r, near), key = `${what}, ${near ? 'near' : 'alone'}`;
              since = d.handContact ? since ?? f.ms : undefined;
              if (since !== undefined && f.ms - since >= CONTACT_FADE * 1000) { touched++; most[key] = Math.max(most[key] ?? 0, d.moved[side].length()); if (d.moved[side].length() > 0.001) moved.push(`${(d.moved[side].length() * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`); }
              if (last) for (const s of ['left', 'right'] as const) { const step = d.moved[s].distanceTo(last[s]); steps[key] = Math.max(steps[key] ?? 0, step); if (step > IDLE_STEP) stepped.push(`${s} ${(step * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms`); }
              last = d.moved;
            });
            assert(touched > 20, 'the world says the hand touches the place');
            assert.deepEqual([moved.length, moved[0], moved.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: the touching hand moved by idle life`);
            assert.deepEqual([stepped.length, stepped[0], stepped.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: idle life's part of a hand in one frame`);
          }
        });
    }
  } finally { setHumanGround(null); t.diagnostic(`the touching palm moved by idle life, most mm: ${JSON.stringify(Object.fromEntries(Object.entries(most).map(([k, v]) => [k, Math.round(v * 1000)])))}; its largest step in one frame, mm: ${JSON.stringify(Object.fromEntries(Object.entries(steps).map(([k, v]) => [k, Math.round(v * 1000)])))}`); }
});
/** #9659: speech over a take: when it starts and ends, ms from the world's moment. */
const SPEECH: [string, number, number][] = [['before the reach and through it', -1e9, 1e9], ['until just before the reach', -1e9, -450], ['until the hand is out', -1e9, 100], ['until after it', -1e9, 1500], ['from the moment on', 0, 1e9], ['for a tenth of a second', 1200, 1300]];
test('#9659: a body that starts or stops speaking moves its hands there, with a reach before, during or after it', async (t) => {
  setHumanGround(() => 0);
  let most = 0;
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const seated of [false, true]) for (const [when, from, to] of SPEECH) await t.test(`${name}, ${seated ? 'seated' : 'standing'}: speaks ${when}`, () => {
        for (const phase of [0, 5, 11, 17.5]) {
          const f = play(tpl, { mode: 'take', hand: 2, ahead: 450, aside: 100, ...(seated ? { seated: true as const } : {}) }, phase, ({ ms, body }) => body.setSpeaking(new Set(ms >= from && ms < to ? Object.keys(body.bones()) : [])), 2_000_000); // (it has long spoken when the reach begins, and a picture falls on that very moment)
          for (let i = 1; i < f.length; i++) for (const s of ['left', 'right'] as const) { const d = f[i].palm[s].distanceTo(f[i - 1].palm[s]); most = Math.max(most, d); assert.ok(d <= ONE_FRAME, `${phase} s: the ${s} hand goes ${d.toFixed(2)} m in one frame at ${f[i].ms.toFixed(0)} ms`); }
        }
      });
    }
  } finally { setHumanGround(null); t.diagnostic(`a hand in one frame: at most ${Math.round(most * 1000)} mm`); }
});
/** #9637: ten takes and four puts at the end of a walk: the hand, the way it walks up, and where the thing is. */
const ARRIVALS: Reach[] = [...([1, 2] as const).flatMap((hand) => [-80, -40, 0, 45, 100].map((walksIn) => ({ mode: 'take' as const, hand, walksIn, ahead: 420, aside: hand === 1 ? -120 : 150 }))),
  ...([1, 2] as const).flatMap((hand) => [-60, 60].map((walksIn) => ({ mode: 'put' as const, hand, walksIn, ahead: 420, aside: 0 })))];
test('#9637: at the end of a walk the thing changes hands when the hand is at it, and neither hand jumps', async (t) => {
  setHumanGround(() => 0);
  const far: number[] = [], turned: number[] = [], steps: number[] = [];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const r of ARRIVALS) await t.test(`${name}: a ${r.mode} with the ${r.hand === 1 ? 'left' : 'right'} hand, walking up at ${r.walksIn} degrees`, () => {
        for (const phase of [0, 5, 17.5]) {
          const side = r.hand === 1 ? 'left' : 'right', grip = new THREE.Vector3(r.ahead! / 1000, 0.8, r.aside! / 1000), off: number[] = [], yaws: number[] = [];
          const f = play(tpl, r, phase, (x) => { off.push(x.palm[side].clone().add(x.root.position).distanceTo(grip)); yaws.push(-new THREE.Euler().setFromQuaternion(x.root.quaternion, 'YXZ').y); }), all = off.slice(-f.length), yaw = yaws.slice(-f.length);
          const i = f.findIndex((x, k) => k > 0 && x.holds !== f[k - 1].holds), face = Math.atan2(r.aside!, r.ahead!);
          assert.ok(i > 0 && Math.abs(f[i].ms) < 20, `the thing changes hands at the world's moment, not at ${f[i]?.ms.toFixed(0)} ms`);
          far.push(all[i]); turned.push(Math.abs(Math.atan2(Math.sin(yaw[i] - face), Math.cos(yaw[i] - face))));
          for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) steps.push(f[k].palm[s].distanceTo(f[k - 1].palm[s]));
          assert.ok(all[i] < 0.03, `${phase} s: the hand is ${(all[i] * 1000).toFixed(0)} mm from the thing as it changes hands`);
          assert.ok(turned.at(-1)! < 2 * DEG, `${phase} s: the body is turned ${(turned.at(-1)! / DEG).toFixed(0)} degrees from the thing`);
          for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); assert.ok(d <= ONE_FRAME, `${phase} s: the ${s} hand goes ${d.toFixed(2)} m in one frame at ${f[k].ms.toFixed(0)} ms`); }
        }
      });
    }
  } finally { setHumanGround(null); t.diagnostic(`as it changes hands, the hand from the thing: ${Math.round(Math.min(...far) * 1000)} to ${Math.round(Math.max(...far) * 1000)} mm; the body from facing it: at most ${Math.round(Math.max(...turned) / DEG)} degrees; a hand in one frame: at most ${Math.round(Math.max(...steps) * 1000)} mm`); }
});

/** #9637: what comes at once after such a take, and the farthest a hand then goes in one frame, m: none said for a second thing (one hand
 *  goes out at a time). The page's turn at its fastest (TURN_RATE, eased) is 22.5 degrees a tick, a palm at arm's length 0.12 m with it;
 *  a body that begins to sit drops 0.16 to 0.20 m for one frame whether it walked up or stood, so there: no farther than if it had stood. */
const ONE_TICK = 23 * DEG;
const AFTERWARDS: [string, Partial<Reach>, number][] = [['nothing', {}, ONE_FRAME], ...[100, 200, 500].flatMap((ms): [string, Partial<Reach>, number][] => [
  [`the world turns it to 90 degrees ${ms} ms later`, { turns: { after: ms * 1000, to: 90 } }, ONE_FRAME], [`the world turns it right round ${ms} ms later`, { turns: { after: ms * 1000, to: 180 } }, .13],
  [`it walks off ${ms} ms later`, { walk: ms * 1000, into: 420_000 }, ONE_FRAME], [`it walks off ${ms} ms later, all in one part`, { walk: ms * 1000 }, Infinity], // (the turn to the thing is then in no record)
  [`it sits down ${ms} ms later`, { sitsDown: ms * 1000 }, ONE_FRAME], [`it takes a second thing ${ms} ms later`, { then: { after: ms * 1000, ahead: -100, aside: 420 } }, ONE_FRAME]])];
/** From three sides; and a large body, and all of it on a floor that moves (there a body that walks off is not looked at: it counts as
 *  walking while it stands, as before, and nor are its hands). */
const ARRIVES: [string, Partial<Reach>][] = [['', { walksIn: -80 }], ['', { walksIn: 0 }], ['', { walksIn: 100 }], [', a large body', { walksIn: 100, size: 'large' }], [', on a floor that moves', { walksIn: 100, rides: 300 }]];
test('#9637: whatever comes right after a take at the end of a walk starts from the facing drawn, and turns the body no faster than the page turns', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, [number, number]> = {}, names = Object.keys(CHARACTER_WIRE), rigs = await Promise.all(names.map(template)); let n = 0;
  try {
    for (const [what, next, limit] of AFTERWARDS) for (const [who, how] of ARRIVES) {
      if (how.rides && next.walk) continue;
      const rig = n++ % rigs.length;
      await t.test(`${names[rig]}${who}: walking up at ${how.walksIn} degrees, ${what}`, () => {
        const r: Reach = { mode: 'take', hand: 1, ahead: 420, aside: -120, ...next, ...how }, yaws: number[] = [], off: number[] = [];
        const f = play(rigs[rig], r, 5, (x) => { yaws.push(-new THREE.Euler().setFromQuaternion(x.root.quaternion, 'YXZ').y); off.push(x.palm.left.clone().add(x.root.position).distanceTo(new THREE.Vector3(.42, .8, -.12 + alongAt(r, AT + x.ms * 1000)))); });
        const yaw = yaws.slice(-f.length), i = f.findIndex((x) => x.holds); let turn = 0, hand = 0;
        for (let k = 3; k < f.length; k++) turn = Math.max(turn, Math.abs(Math.atan2(Math.sin(yaw[k] - yaw[k - 3]), Math.cos(yaw[k] - yaw[k - 3])))); // three pictures are one tick
        const farthest = (f: Frame[]) => Math.max(...f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((s) => x.palm[s].distanceTo(f[k].palm[s]))));
        hand = farthest(f);
        const m = most[what] ??= [0, 0]; m[0] = Math.max(m[0], turn / DEG); if (!how.rides) m[1] = Math.max(m[1], hand * 1000);
        assert.ok(turn < ONE_TICK, `the body turns ${(turn / DEG).toFixed(0)} degrees in one tick`);
        if (limit !== Infinity) assert.ok(off.slice(-f.length)[i] < (how.rides ? .05 : .03), `the hand is ${(off.slice(-f.length)[i] * 1000).toFixed(0)} mm from the thing as it changes hands`);
        if (!how.rides) assert.ok(hand <= limit, `a hand goes ${hand.toFixed(2)} m in one frame`);
      });
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`as it changes: ${what}: ${m[0].toFixed(0)} degrees in a tick, a hand ${m[1].toFixed(0)} mm in a frame`); }
});

/** #9685: two things in one body's two hands: how long after the first the world gives (or lays down) the second, µs, where they are, and what
 *  the body does with them. */
const APART = [0, 50_000, 100_000, 300_000, 500_000];
const TWO: [string, Partial<Reach> & { ahead: number; aside: number }, { ahead: number; aside: number; mode?: 'put' }][] = [['takes two side by side', { ahead: 420, aside: -160 }, { ahead: 420, aside: 160 }],
  ['takes one near, one farther off', { ahead: 350, aside: -200 }, { ahead: 560, aside: 100 }], ['takes one, lays the other down', { ahead: 420, aside: -160 }, { ahead: 420, aside: 160, mode: 'put' }],
  ['lays one down, takes the other', { ahead: 420, aside: -160, mode: 'put' }, { ahead: 420, aside: 160 }], ['lays both down', { ahead: 420, aside: -160, mode: 'put' }, { ahead: 420, aside: 160, mode: 'put' }],
  ['takes two at the end of a walk', { ahead: 420, aside: -160, walksIn: 0 }, { ahead: 420, aside: 160 }], ['takes two at the end of a walk, from the side', { ahead: 420, aside: -160, walksIn: -60 }, { ahead: 420, aside: 160 }],
  ['sits and takes two', { ahead: 400, aside: -160, seated: true }, { ahead: 400, aside: 160 }], ['sits, takes one and lays the other down', { ahead: 400, aside: -160, seated: true }, { ahead: 400, aside: 160, mode: 'put' }]];
/** The farthest the chest and the head turn in one frame, degrees, on a body that stands or sits: one reach has 3 and 8 at most. */
const CHEST_FRAME = 5, HEAD_FRAME = 9;
test('#9685: a body that takes or lays down two things, at once or one soon after the other, has each hand at its own thing as the world says it, and nothing of it jumps', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {}; let n = 0;
  try {
    for (const [i, name] of Object.keys(CHARACTER_WIRE).entries()) {
      const tpl = await template(name);
      for (const [what, first, second] of TWO) for (const after of APART) { const hand = (n + i) % 2 ? 2 : 1, phase = [0, 5, 17.5][n++ % 3]; await t.test(`${name} ${what}: the ${hand === 1 ? 'left' : 'right'} hand first, the other ${after / 1000} ms later`, () => {
        const m = most[`${what}, ${after / 1000} ms`] ??= [0, 0, 0, 0, 0], flip = hand === 1 ? 1 : -1, r: Reach = { mode: 'take', hand, ...first, aside: first.aside * flip, ...(first.walksIn ? { walksIn: first.walksIn * flip } : {}), then: { ...second, after, aside: second.aside * flip } };
        const at = [[0, hand, first.ahead, first.aside * flip], [after / 1000, 3 - hand, second.ahead, second.aside * flip]] as const, off = [Infinity, Infinity], turned: string[] = [];
        let was: THREE.Quaternion[] | undefined;
        const f = play(tpl, r, phase, (x) => {
          at.forEach(([ms, slot, ahead, aside], i) => { if (Math.abs(x.ms - ms) < 1) off[i] = x.palm[slot === 1 ? 'left' : 'right'].clone().add(x.root.position).distanceTo(new THREE.Vector3(ahead / 1000, .8, aside / 1000)); });
          const { spine } = [...(x.body as unknown as { views: Map<string, { spine: { torso: THREE.Object3D; head: THREE.Object3D } }> }).views.values()][0], now = [spine.torso, spine.head].map((o) => o.getWorldQuaternion(new THREE.Quaternion()));
          if (was && r.walksIn === undefined) now.forEach((q, i) => { const d = q.angleTo(was![i]) / DEG; m[3 + i] = Math.max(m[3 + i], d); if (d > (i ? HEAD_FRAME : CHEST_FRAME)) turned.push(`the ${i ? 'head' : 'chest'} ${d.toFixed(0)} degrees at ${x.ms.toFixed(0)} ms`); });
          was = now;
        });
        off.forEach((d, i) => { m[i] = Math.max(m[i], d * 1000); });
        for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) m[2] = Math.max(m[2], f[k].palm[s].distanceTo(f[k - 1].palm[s]) * 1000);
        off.forEach((d, i) => assert.ok(d < .03, `the ${i ? 'second' : 'first'} thing is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
        for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); assert.ok(d <= ONE_FRAME, `the ${s} hand goes ${d.toFixed(2)} m in one frame at ${f[k].ms.toFixed(0)} ms`); }
        assert.deepEqual(turned, [], 'in one frame');
      }); }
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: the first thing ${m[0].toFixed(0)} mm from its hand, the second ${m[1].toFixed(0)} mm; a hand ${m[2].toFixed(0)} mm in a frame, the chest ${m[3].toFixed(1)} degrees, the head ${m[4].toFixed(1)}`); }
});
/** #9788: a thing low down (mm up, ahead, aside) and how near the hand comes to it, m: on the ground right beside the feet the arm, the squat and the bend together leave the rest. */
const LOW: [high: number, ahead: number, aside: number, near: number][] = [500, 200, 40].flatMap((high) => ([[420, -160], [50, -430], [600, -200]] as const).map(([ahead, aside]) => [high, ahead, aside, high === 40 && ahead !== 420 ? .15 : .05] as [number, number, number, number]));
test('#9788: a body goes down for a thing that lies low: its hand is there at the world\'s moment, its feet stay, its hips are pulled down no faster than looks possible, and it is up again', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [high, ahead, aside, near] of LOW) for (const how of ['takes', 'lays down', 'walks up and takes', 'takes and walks off'] as const) await t.test(`${name} ${how}, ${high} mm up, ${ahead} ahead, ${aside} aside`, (c) => {
        const hand = how === 'lays down' ? 2 : 1, flip = hand === 1 ? 1 : -1, thing = new THREE.Vector3(ahead / 1000, high / 1000, aside * flip / 1000), walks = how === 'walks up and takes';
        const r: Reach = { mode: how === 'lays down' ? 'put' : 'take', hand, high, ahead, aside: aside * flip, ...(walks ? { walksIn: 0 } : {}), ...(how === 'takes and walks off' ? { walk: 200_000 } : {}) };
        const hips: number[] = [], ms: number[] = [], feet: THREE.Vector3[][] = []; let off = Infinity;
        const f = play(tpl, r, 5, (x) => {
          const v = [...(x.body as unknown as { views: Map<string, { spine: { body: THREE.Object3D }; legs: { foot: THREE.Object3D }[] }> }).views.values()][0], at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
          hips.push(at(v.spine.body).y); ms.push(x.ms); feet.push(v.legs.map((l) => at(l.foot)));
          if (Math.abs(x.ms) < 1) off = x.palm[hand === 1 ? 'left' : 'right'].clone().add(x.root.position).distanceTo(thing);
        });
        let hard = 0, far = 0, when = 0, slid = 0;
        for (let i = 2; i < hips.length; i++) if (ms[i] > -750 && ms[i] < 1_300) hard = Math.max(hard, Math.abs(hips[i] - 2 * hips[i - 1] + hips[i - 2]) * 3600);
        for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); if (d > far) [far, when] = [d, f[k].ms]; }
        for (let i = 0; i < feet.length; i++) if (ms[i] <= (how === 'takes and walks off' ? -50 : 2_400)) for (const k of [0, 1]) slid = Math.max(slid, feet[i][k].distanceTo(feet[0][k]));
        const low = Math.min(...hips), said = `hand ${(off * 1000).toFixed(0)} mm off, hips ${(hips[0] - low).toFixed(2)} m down at ${hard.toFixed(1)} m/s2, a hand ${(far * 1000).toFixed(0)} mm in a frame at ${when.toFixed(0)} ms, feet ${(slid * 1000).toFixed(0)} mm`;
        c.diagnostic(said);
        assert.ok(off < (walks ? .16 : near), said); assert.ok(far <= ONE_FRAME, said);
        if (!walks) assert.ok(slid < .01, said); assert.ok(hard <= 18, said);
        if (how === 'takes' || how === 'lays down') assert.ok(Math.abs(hips.at(-1)! - hips[0]) < .02, 'up again');
      });
    }
  } finally { setHumanGround(null); }
});
/** #9788: what follows a take from low down, µs after it: that hand lays the thing down elsewhere, the other takes one too, or both take hold of a load. */
const THEN_LOW: [string, Partial<Reach>][] = [...[600_000, 800_000, 1_200_000].map((after): [string, Partial<Reach>] => [`lays it down elsewhere ${after / 1e6} s later`, { lays: { after, ahead: 420, aside: -160 } }]),
  ...[0, 300_000].map((after): [string, Partial<Reach>] => [`the other hand takes one ${after / 1e6} s later`, { then: { after, ahead: 420, aside: 160 } }]), ...[700_000, 1_000_000].map((loads): [string, Partial<Reach>] => [`takes hold of a load ${loads / 1e6} s later`, { loads }])];
test('#9788: a body with two low moments goes down as low as the lowest asks, each hand is at its own thing, and nothing of it jumps', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const high of [430, 200]) for (const [what, then] of THEN_LOW) await t.test(`${name}, ${high} mm up: ${what}`, (c) => {
        const r: Reach = { mode: 'take', hand: 1, high, ...(then.lays ? { ahead: 200, aside: -520 } : { ahead: 420, aside: -160 }), ...then }, off = [Infinity, Infinity], hips: number[] = [], ends = then.loads === undefined ? Infinity : then.loads / 1000;
        const next = then.lays ? { ms: then.lays.after / 1000, side: 'left' as const } : then.then ? { ms: then.then.after / 1000, side: 'right' as const } : undefined, way = then.lays ?? then.then;
        const hipsOf = (x: Frame) => [...(x.body as unknown as { views: Map<string, { spine: { body: THREE.Object3D } }> }).views.values()][0].spine.body.getWorldPosition(new THREE.Vector3()).y;
        const at = (x: Frame, side: 'left' | 'right', ahead: number, aside: number) => x.palm[side].clone().add(x.root.position).distanceTo(new THREE.Vector3(ahead / 1000, high / 1000, aside / 1000));
        const f = play(tpl, r, 5, (x) => { if (x.ms < ends) hips.push(hipsOf(x)); if (Math.abs(x.ms) < 1) off[0] = at(x, 'left', r.ahead!, r.aside!); if (next && Math.abs(x.ms - next.ms) < 9) off[1] = Math.min(off[1], at(x, next.side, way!.ahead, way!.aside)); }).filter((x) => x.ms < ends);
        let alone = Infinity; play(tpl, { ...r, lays: undefined, then: undefined, loads: undefined }, 5, (x) => { alone = Math.min(alone, hipsOf(x)); });
        const hand = Math.max(...f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((s) => x.palm[s].distanceTo(f[k].palm[s])))), hip = Math.max(...hips.slice(1).map((y, k) => Math.abs(y - hips[k])));
        const said = `hands ${off.map((d) => (d * 1000).toFixed(0)).join(' and ')} mm off, a hand ${(hand * 1000).toFixed(0)} mm and the hips ${(hip * 1000).toFixed(0)} mm in a frame, hips ${((alone - Math.min(...hips)) * 1000).toFixed(0)} mm lower than for the first alone`;
        c.diagnostic(said);
        assert.ok(off[0] < .06 && (!next || off[1] < .06), said); assert.ok(hip < .05, said); if (!then.loads) assert.ok(hand <= ONE_FRAME, said); if (then.then) assert.ok(alone - Math.min(...hips) < .03, said);
      });
    }
  } finally { setHumanGround(null); }
});
test('#9685: the record of a hand of its own is only in the chunks of a body that reaches with both', () => {
  const says = (r: Reach) => takesOf(r).flatMap(({ take }) => take.changes).filter((c) => c[2] === 'reaches').map((c) => c[3]);
  for (const [what, r] of REACHES) assert.deepEqual(says(r), [], what);
  assert.deepEqual(says({ mode: 'take', hand: 1, ahead: 420, aside: -160, then: { after: 1_300_000, ahead: 420, aside: 160 } }), [], 'one after the other');
  assert.deepEqual(says({ mode: 'take', hand: 1, ahead: 420, aside: -160, then: { after: 100_000, ahead: 420, aside: 160 } }).at(0), { left: [.42, .8, -.16, AT - 400_000], right: [.42, .8, .16, AT - 300_000] });
});

/** #9685: reaches that overlap in other orders: by hand and moment (ms), where each thing is taken or laid down. Each case on one of the bodies in turn. */
test('#9685: a hand that acts twice, before or after the other hand or alone, and one that is almost back as the other sets out, is at its thing at each moment and jumps in no frame', async (t) => {
  setHumanGround(() => 0);
  type At = readonly [ms: number, side: 'left' | 'right', ahead: number, aside: number];
  const L = { ahead: 420, aside: -160 }, R = { ahead: 420, aside: 160 }, FAR = { ahead: 600, aside: -100 }, cases: [string, Reach, At[]][] = [], most: Record<string, number[]> = {};
  for (const d of [350, 500, 800, 1100]) {
    for (const p of [L, FAR]) cases.push(['one hand takes and lays down', { mode: 'take', hand: 1, ...L, lays: { after: d * 1000, ...p } }, [[0, 'left', 420, -160], [d, 'left', p.ahead, p.aside]]]);
    for (const then of [300, 700, 1000, 1150]) cases.push(['one hand takes and lays down, then the other takes', { mode: 'take', hand: 1, ...L, lays: { after: d * 1000, ...FAR }, then: { after: (d + then) * 1000, ...R } }, [[0, 'left', 420, -160], [d, 'left', 600, -100], [d + then, 'right', 420, 160]]]);
  }
  for (const d of [900, 1000, 1050, 1100, 1150, 1200, 1300]) for (const [hand, a, b] of [[1, L, R], [2, R, L]] as const)
    cases.push(['one hand lays down, the other takes', { mode: 'put', hand, ...a, then: { after: d * 1000, ...b } }, [[0, hand === 1 ? 'left' : 'right', a.ahead, a.aside], [d, hand === 1 ? 'right' : 'left', b.ahead, b.aside]]]);
  // The hand that laid down rests on through the other's second act; and a hand that goes on to its own next, seated, does not start afresh.
  for (const d of [300, 900, 1100]) for (const then of [500, 1100]) for (const [hand, a, b, c] of [[1, L, R, { ahead: 500, aside: 100 }], [2, R, L, FAR]] as const)
    cases.push(['one hand lays down, the other takes and lays down', { mode: 'put', hand, ...a, then: { after: d * 1000, ...b }, lays: { after: (d + then) * 1000, ...c } }, [[0, hand === 1 ? 'left' : 'right', a.ahead, a.aside], [d, hand === 1 ? 'right' : 'left', b.ahead, b.aside], [d + then, hand === 1 ? 'right' : 'left', c.ahead, c.aside]]]);
  for (const d of [900, 1000, 1050, 1100, 1150, 1200]) for (const [hand, a, seated] of [[1, L, true], [2, R, true], [1, L, undefined]] as const)
    cases.push([`one hand lays down and takes${seated ? ', seated' : ''}`, { mode: 'put', hand, ...a, ...(seated ? { seated } : {}), then: { after: d * 1000, ...a, own: true } }, [[0, hand === 1 ? 'left' : 'right', a.ahead, a.aside], [d, hand === 1 ? 'left' : 'right', a.ahead, a.aside]]]);
  // and one that is back while the other acts sets out again from where it rests
  for (const d of [100, 500, 900]) for (const again of [1000, 1100, 1200]) for (const seated of [true, undefined]) { const hand = cases.length % 2 ? 2 : 1, [a, b] = hand === 1 ? [L, R] : [R, L], [own, other] = hand === 1 ? ['left', 'right'] as const : ['right', 'left'] as const;
    cases.push([`one hand lays down, the other takes, the first takes again${seated ? ', seated' : ''}`, { mode: 'put', hand, ...a, ...(seated ? { seated } : {}), then: { after: d * 1000, ...b }, again: again * 1000 }, [[0, own, a.ahead, a.aside], [d, other, b.ahead, b.aside], [again, own, a.ahead, a.aside]]]); }
  try {
    const rigs: [string, Awaited<ReturnType<typeof template>>][] = []; for (const name of Object.keys(CHARACTER_WIRE)) rigs.push([name, await template(name)]);
    for (const [n, [what, r, at]] of cases.entries()) { const [name, tpl] = rigs[n % rigs.length], phase = [0, 5, 17.5][Math.floor(n / 3) % 3]; await t.test(`${name}: ${what}, ${at.map(([ms, side]) => `${side} ${ms} ms`).join(', ')}`, () => {
      const off = at.map(() => Infinity), m = most[what] ??= [0, 0];
      const f = play(tpl, r, phase, (x) => at.forEach(([ms, side, a, b], i) => { if (Math.abs(x.ms - ms) < 9) off[i] = Math.min(off[i], x.palm[side].distanceTo(new THREE.Vector3(a / 1000, .8, b / 1000))); }));
      const steps = f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((side) => [x.palm[side].distanceTo(f[k].palm[side]), side, x.ms] as const)).sort((a, b) => b[0] - a[0]);
      m[0] = Math.max(m[0], ...off.map((d) => d * 1000)); m[1] = Math.max(m[1], steps[0][0] * 1000);
      off.forEach((d, i) => assert.ok(d < .04, `thing ${i + 1} is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
      assert.ok(steps[0][0] <= ONE_FRAME, `the ${steps[0][1]} hand goes ${steps[0][0].toFixed(2)} m in one frame at ${steps[0][2].toFixed(0)} ms`);
    }); }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: ${m[0].toFixed(0)} mm from its thing, a hand ${m[1].toFixed(0)} mm in a frame`); }
});

/** #9685: the hand that took the first thing acts a third time while the other's reach lasts: it lays the thing down, so long after it took it.
 *  Each case on one of the bodies in turn (all three on each: the same, three times as long). */
test('#9685: a hand that takes, and lays down again while the other hand takes, is at its thing at each moment and out again in no frame', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {}; let n = 0;
  try {
    for (const [i, name] of Object.keys(CHARACTER_WIRE).entries()) {
      const tpl = await template(name); n = 0;
      for (const [where, ahead, aside] of [['where it was', 420, -160], ['farther off', 600, -100]] as const) for (const other of [0, 100_000, 300_000]) for (let after = 300_000; after <= 1_200_000; after += 100_000) {
        if (n++ % 3 !== i) continue;
        const phase = [0, 5, 17.5][Math.floor(n / 3) % 3], m = most[where] ??= [0, 0, 0, 0]; await t.test(`${name}: the other takes ${other / 1000} ms after it, and it lays its thing down ${where} ${after / 1000} ms after it took it`, () => {
          const at = [[0, 'left', 420, -160], [other / 1000, 'right', 420, 160], [after / 1000, 'left', ahead, aside]] as const, off = [Infinity, Infinity, Infinity];
          const f = play(tpl, { mode: 'take', hand: 1, ahead: 420, aside: -160, then: { after: other, ahead: 420, aside: 160 }, lays: { after, ahead, aside } }, phase, (x) => at.forEach(([ms, side, a, b], i) => { if (Math.abs(x.ms - ms) < 1) off[i] = x.palm[side].distanceTo(new THREE.Vector3(a / 1000, .8, b / 1000)); }));
          off.forEach((d, i) => { m[i] = Math.max(m[i], d * 1000); });
          const steps = f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((side) => [x.palm[side].distanceTo(f[k].palm[side]), side, x.ms] as const)).sort((a, b) => b[0] - a[0]);
          m[3] = Math.max(m[3], steps[0][0] * 1000);
          // (one arm with two places 0.2 m apart so soon is up to 38 mm off, with the other hand at rest too)
          off.forEach((d, i) => assert.ok(d < (ahead === 600 && after <= 400_000 ? .04 : .03), `thing ${i + 1} is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
          assert.ok(steps[0][0] <= ONE_FRAME, `the ${steps[0][1]} hand goes ${steps[0][0].toFixed(2)} m in one frame at ${steps[0][2].toFixed(0)} ms`);
        });
      }
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`laid down ${what}: the things ${m.slice(0, 3).map((x) => x.toFixed(0)).join(', ')} mm from their hands, a hand ${m[3].toFixed(0)} mm in a frame`); }
});

/** #9684: reaches of a body that sits, one after the other, overlapping, with a move in them, and what a body does that holds something: by hand and
 *  moment (ms), where each thing is taken or laid down; `from` ms on. Each case on one of the bodies in turn. */
test('#9684: a body that sits has each hand at its thing at each moment, whatever it does next, and no hand jumps; nor does the hand that holds something as the body makes a move or speaks', async (t) => {
  setHumanGround(() => 0);
  type At = readonly [ms: number, side: 'left' | 'right', ahead: number, aside: number];
  const L = { ahead: 420, aside: -160 }, R = { ahead: 420, aside: 160 }, FAR = { ahead: 600, aside: -100 }, S = { seated: true, faces: true } as const, cases: [string, Reach, At[], speaks?: true][] = [], most: Record<string, number[]> = {};
  const sides = (hand: 1 | 2) => hand === 1 ? ['left', 'right', L, R] as const : ['right', 'left', R, L] as const;
  for (const hand of [1, 2] as const) {
    const [own, other, a, b] = sides(hand);
    for (const d of [500, 700, 900, 1100, 1300]) cases.push(['seated, takes and lays down', { mode: 'take', hand, ...a, ...S, lays: { after: d * 1000, ...(hand === 1 ? FAR : a) } }, [[0, own, a.ahead, a.aside], [d, own, hand === 1 ? FAR.ahead : a.ahead, hand === 1 ? FAR.aside : a.aside]]]);
    for (const d of [300, 600, 900, 1100]) for (const then of [500, 800, 1100]) cases.push(['seated, one hand lays down, the other takes and lays down', { mode: 'put', hand, ...a, ...S, then: { after: d * 1000, ...b }, lays: { after: (d + then) * 1000, ...b } }, [[0, own, a.ahead, a.aside], [d, other, b.ahead, b.aside], [d + then, other, b.ahead, b.aside]]]);
    for (const d of [100, 400, 700]) for (const again of [1000, 1100, 1250]) cases.push(['seated, a hand, the other, the first again', { mode: 'put', hand, ...a, ...S, then: { after: d * 1000, ...b }, again: again * 1000 }, [[0, own, a.ahead, a.aside], [d, other, b.ahead, b.aside], [again, own, a.ahead, a.aside]]]);
    for (const [name, at] of [['nod', 100], ['nod', 300], ['wave', 400], ['nod', 900]] as const) for (const mode of ['take', 'put'] as const) cases.push([`seated, a ${name} cuts it short`, { mode, hand, ...a, ...S, move: [`souls:${name}`, at * 1000, 1_500_000] }, [[0, own, a.ahead, a.aside]]]);
    for (const name of ['nod', 'wave', 'listen', 'dance']) cases.push([`a ${name} with something in the hand`, { mode: 'take', hand, ...a, move: [`souls:${name}`, 1_300_000, 700_000] }, [[0, own, a.ahead, a.aside]]]);
    for (const at of [1300, 1700]) cases.push(['the free hand waves, then takes', { mode: 'take', hand, ...a, move: ['souls:wave', 500_000, 2_000_000], then: { after: at * 1000, ...b } }, [[0, own, a.ahead, a.aside], [at, other, b.ahead, b.aside]]]);
    for (const at of [500, 900, 1400]) for (const sits of [{}, S]) cases.push([`speaks and nods${'seated' in sits ? ', seated' : ''}`, { mode: 'take', hand, ...a, ...sits, move: ['souls:nod', at * 1000, 700_000] }, [[0, own, a.ahead, a.aside]], true]);
    for (const sits of [{}, S]) cases.push([`speaks and lays down${'seated' in sits ? ', seated' : ''}`, { mode: 'put', hand, ...a, ...sits }, [[0, own, a.ahead, a.aside]], true]);
  }
  // It nods in the tick its free hand sets out (0.4 s before that hand's moment), or just before: the hand goes out by its own clock.
  for (const [at, after] of [[500, 400], [500, 450], [700, 400], [900, 400]]) for (const hand of [1, 2] as const) { const [own, other, a, b] = sides(hand); cases.push(['seated, nods as the free hand sets out', { mode: 'take', hand, ...a, ...S, move: ['souls:nod', at * 1000, 1_500_000], then: { after: (at + after) * 1000, ...b } }, [[0, own, a.ahead, a.aside], [at + after, other, b.ahead, b.aside]]]); }
  // It holds something, and its free hand takes over a move that has only begun, or goes back into it: the move fades from as far as it had come.
  // (A cheer throws the arms up by itself, 0.15 m a frame at most.)
  for (const name of ['nod', 'cheer']) for (const at of [700, 1000]) for (const after of [400, 550]) for (const sits of [{}, S]) for (const hand of [1, 2] as const) { const [own, other, a, b] = sides(hand);
    cases.push([`holds something, begins a ${name} and takes${'seated' in sits ? ', seated' : ''}`, { mode: 'take', hand, ...a, ...sits, move: [`souls:${name}`, at * 1000, 1_500_000], then: { after: (at + after) * 1000, ...b } }, [[0, own, a.ahead, a.aside], [at + after, other, b.ahead, b.aside]]]); }
  try {
    const rigs: [string, Awaited<ReturnType<typeof template>>][] = []; for (const name of Object.keys(CHARACTER_WIRE)) rigs.push([name, await template(name)]);
    for (const [n, [what, r, at, speaks]] of cases.entries()) { const [name, tpl] = rigs[n % rigs.length], phase = [0, 5, 17.5][Math.floor(n / 3) % 3]; await t.test(`${name}: ${what}, ${at.map(([ms, side]) => `${side} ${ms} ms`).join(', ')}${r.move ? `, ${r.move[1] / 1000} ms` : ''}`, () => {
      const off = at.map(() => Infinity), m = most[what] ??= [0, 0];
      const f = play(tpl, r, phase, (x) => { if (speaks) x.body.setSpeaking(new Set(Object.keys(x.body.bones()))); at.forEach(([ms, side, a, b], i) => { if (Math.abs(x.ms - ms) < 9) off[i] = Math.min(off[i], x.palm[side].distanceTo(new THREE.Vector3(a / 1000, .8, b / 1000))); }); });
      const steps = f.slice(1).flatMap((x, k) => (['left', 'right'] as const).map((side) => [x.palm[side].distanceTo(f[k].palm[side]), side, x.ms] as const)).sort((a, b) => b[0] - a[0]);
      m[0] = Math.max(m[0], ...off.map((d) => d * 1000)); m[1] = Math.max(m[1], steps[0][0] * 1000);
      off.forEach((d, i) => assert.ok(d < .04, `thing ${i + 1} is ${(d * 1000).toFixed(0)} mm from its hand at the world's moment`));
      assert.ok(steps[0][0] <= (r.move?.[0] === 'souls:cheer' ? .16 : ONE_FRAME), `the ${steps[0][1]} hand goes ${steps[0][0].toFixed(2)} m in one frame at ${steps[0][2].toFixed(0)} ms`);
    }); }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: ${m[0].toFixed(0)} mm from its thing, a hand ${m[1].toFixed(0)} mm in a frame`); }
});

test('#8876: from a take to 1.5 s after it what the hand holds is drawn at the palm, the thing itself or, looking back at a take whose thing lies somewhere again, what the page draws in its place', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, r] of [['the left hand', { mode: 'take', hand: 1 }], ['the right hand', { mode: 'take', hand: 2 }], ['far', { mode: 'take', hand: 1, ahead: 900, aside: 350 }],
        ['after a walk', { mode: 'take', hand: 1, walksIn: 0 }], ['after a walk from the side', { mode: 'take', hand: 2, walksIn: 90 }], ['walking off with it', { mode: 'take', hand: 1, walk: 400_000 }], ['seated', { mode: 'take', hand: 1, ahead: 400, seated: true }],
        ['with a thing in the other hand', { mode: 'take', hand: 1, then: { after: -1_500_000, ahead: 450, aside: 200 } }], ['with a thing in the other hand, the right', { mode: 'take', hand: 2, then: { after: -1_500_000, ahead: 450, aside: -200 } }],
        ['a tray', { mode: 'take', hand: 1, thing: { kind: 'fixture:tray@1', grip: [180, 20, 0] } }], ['a tool', { mode: 'take', hand: 2, thing: { kind: 'fixture:hammer@1', grip: [0, 220, 0] } }]] as [string, Reach][])
        for (const elsewhere of [false, true]) await t.test(`${name}: ${what}, ${elsewhere ? 'looking back' : 'the thing itself'}`, () => {
          for (const phase of [0, 10]) {
            const life = new WorldIdleLife(), off: string[] = [];
            let frames = 0;
            play(tpl, r, phase, (f) => {
              if (f.ms < -1 || f.ms > 1500) return;
              const inner = f.body as unknown as { views: Map<string, { prop?: { obj: THREE.Object3D } }>; heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }, [id, view] = [...inner.views][0];
              const itself = [...inner.heldPictures.get(id)?.values() ?? []].filter((x) => x.picture.object.visible).length;
              assert.deepEqual([itself, !!view.prop?.obj.visible], elsewhere ? [0, true] : [r.then ? 2 : 1, false], `${f.ms.toFixed(0)} ms: the thing itself, or something in its place, never both`);
              const d = afterIdleLife(f, life, (AT + f.ms * 1000) / 1e6 + phase, r, true), key = `${what}, ${elsewhere ? 'in its place' : 'itself'}`;
              frames++; most[key] = Math.max(most[key] ?? 0, d.after);
              if (d.after > 0.04) off.push(`${(d.after * 1000).toFixed(0)} mm at ${f.ms.toFixed(0)} ms, ${f.activity}`);
            }, 600_000, elsewhere);
            assert(frames > 80, 'the thing is held');
            assert.deepEqual([off.length, off[0], off.at(-1)], [0, undefined, undefined], `${phase} s into the idle turns: off the palm`);
          }
        });
    }
  } finally { setHumanGround(null); t.diagnostic(`the most mm: ${JSON.stringify(Object.fromEntries(Object.entries(most).map(([k, v]) => [k, Math.round(v * 1000)])))}`); }
});

test('#8876: what lies across both hands of a musician goes with neither of them alone when idle life moves the body, and what is in one hand goes with it', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {};
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      for (const [what, plays] of [['violin', { activity: 'play-music', instrument: 'violin' }], ['guitar', { activity: 'play-music', instrument: 'guitar' }], ['cup', { activity: 'idle', prop: 'cup' }]] as const) await t.test(`${name}: ${what}`, () => {
        const views = new HumanViews(), life = new WorldIdleLife(), m = most[what] ??= [0, 0, 0];
        views.setTemplates([tpl]);
        try {
          for (let k = 0; k < 240; k++) {
            const seconds = 40 + k / 60;
            views.setFrame([{ id: 'b.7', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, baseActivity: 'idle', ...plays } as never], seconds); views.render(1);
            const root = views.bodyObject('b.7')!, d = afterIdleLife({ ms: k, activity: plays.activity, palm: {} as Frame['palm'], holds: true, body: views, root }, life, seconds, { mode: 'take', hand: 2 }, true);
            m[0] = Math.max(m[0], d.moved.right.length()); m[1] = Math.max(m[1], Math.abs(d.after - d.before)); m[2] = Math.max(m[2], d.after);
          }
          assert.ok(m[0] > .02, 'idle life moves the hand');
          if (what === 'cup') assert.ok(m[2] < .001, `it is ${(m[2] * 1000).toFixed(0)} mm off the palm`);
          else assert.ok(m[1] < 1e-6, `it is moved ${(m[1] * 1000).toFixed(0)} mm to one hand, and off the other`);
        } finally { views.clear(); }
      });
    }
  } finally { setHumanGround(null); for (const [what, m] of Object.entries(most)) t.diagnostic(`${what}: the hand moved ${(m[0] * 1000).toFixed(0)} mm, followHands took it ${(m[1] * 1000).toFixed(0)} mm nearer its palm, ${(m[2] * 1000).toFixed(0)} mm off the right palm after`); }
});

/** #9658: things a hand takes and lays down again: what each takes up (m), its grip (mm), and whether its body hung behind the hand. */
const GRIPPED: [string, [number, number, number], { min: [number, number, number]; max: [number, number, number] }, boolean][] = [
  ['a handle on the far side', [62, 48, 0], { min: [-.045, 0, -.042], max: [.07, .09, .042] }, true], ['a rim on the far side', [120, 60, 0], { min: [-.12, 0, -.12], max: [.12, .1, .12] }, true],
  ['a handle on the near side', [-90, 150, 0], { min: [-.13, 0, -.09], max: [.13, .26, .09] }, false], ['a shaft', [-100, 70, 0], { min: [-.15, 0, -.015], max: [.15, .1, .015] }, false], ['a ball', [0, 40, 0], { min: [-.04, 0, -.04], max: [.04, .08, .04] }, false],
  ['a wide box held by its far side', [150, 60, 0], { min: [-.15, 0, -.09], max: [.15, .26, .09] }, false]];
/** #11345: the angle, seen from above, between the forearm and the way from the thing's grip to its middle, degrees. */
const acrossArm = (arm: Arm, held: THREE.Object3D, grip: THREE.Vector3) => {
  const along = arm.hand.getWorldPosition(new THREE.Vector3()).sub(arm.lower.getWorldPosition(new THREE.Vector3())).setY(0), out = held.localToWorld(new THREE.Vector3(0, grip.y, 0)).sub(held.localToWorld(grip.clone())).setY(0);
  return along.angleTo(out) / DEG;
};
test('#9658: a thing with its grip on its far side is held beside the forearm, not through it, and does not turn where it is taken or laid down', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const [what, grip, box, turns] of GRIPPED) for (const both of turns ? [false, true] : [false]) await t.test(`${name}: ${what}, ${hand === 1 ? 'left' : 'right'} hand${both ? ', and the other takes one just before it lays this down' : ''}`, () => {
      const side = hand === 1 ? 'left' : 'right', seen: { ms: number; turn: number; off: number; across: number; inside: number }[] = [], at = new THREE.Vector3(...grip).divideScalar(1000), body = new THREE.Box3(new THREE.Vector3(...box.min), new THREE.Vector3(...box.max));
      const f = play(tpl, { mode: 'take', hand, ahead: 420, aside: hand === 1 ? -160 : 160, thing: { kind: 'fixture:held@1', grip, box }, lays: { after: 1_800_000, ahead: 420, aside: hand === 1 ? -160 : 160 }, ...(both ? { then: { after: 1_500_000, ahead: 420, aside: hand === 1 ? 160 : -160 } } : {}) }, 5, (x) => {
        const held = [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
        if (!held || x.ms > 1_799) return;
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!, turned = x.root.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(held.getWorldQuaternion(new THREE.Quaternion()));
        const wrist = arm.hand.getWorldPosition(new THREE.Vector3()), elbow = arm.lower.getWorldPosition(new THREE.Vector3());
        const inside = Math.max(...Array.from({ length: 21 }, (_, k) => held.worldToLocal(wrist.clone().lerp(elbow, k / 20))).map((p) => -body.distanceToPoint(p) || Math.min(...[p.x - body.min.x, body.max.x - p.x, p.y - body.min.y, body.max.y - p.y, p.z - body.min.z, body.max.z - p.z])));
        seen.push({ ms: x.ms, turn: 2 * Math.atan2(turned.y, turned.w) / DEG, off: held.localToWorld(at.clone()).distanceTo(palm(arm, new THREE.Vector3())), across: acrossArm(arm, held, at), inside });
      });
      const off = Math.max(...seen.map((x) => x.off)), rests = seen.filter((x) => x.ms > 950 && x.ms < 1350), step = Math.max(...seen.slice(1).map((x, k) => Math.abs(x.turn - seen[k].turn)));
      t.diagnostic(`${name}, ${side}, ${what}: turned ${rests[0].turn.toFixed(0)} degrees, ${rests[0].across.toFixed(0)} to the arm, ${step.toFixed(1)} at most in a frame, ${seen[0].turn.toFixed(1)} when taken, ${seen.at(-1)!.turn.toFixed(1)} when laid down; the forearm ${(Math.max(...rests.map((x) => x.inside)) * 1000).toFixed(0)} mm in it`);
      assert.ok(off < (turns ? .05 : .001) && seen[0].off < .001 && seen.at(-1)!.off < .002, `the grip is ${(off * 1000).toFixed(1)} mm from the palm, ${(seen[0].off * 1000).toFixed(1)} when taken, ${(seen.at(-1)!.off * 1000).toFixed(1)} when laid down`);
      assert.ok(Math.abs(seen[0].turn) < 3 && Math.abs(seen.at(-1)!.turn) < 6, `turned ${seen[0].turn.toFixed(1)} degrees when taken, ${seen.at(-1)!.turn.toFixed(1)} when laid down`);
      assert.ok(step < 8, `it turns ${step.toFixed(1)} degrees in a frame`);
      for (const x of rests) assert.ok(turns ? Math.abs(x.across - 90) < 5 : Math.abs(x.turn) < .5, `turned ${x.turn.toFixed(0)} degrees, ${x.across.toFixed(0)} to the arm`);
      if (turns) assert.ok(Math.max(...rests.map((x) => x.inside)) < 0, 'the forearm goes through it');
      const far = Math.max(...f.slice(1).flatMap((x, k) => [x.palm.left.distanceTo(f[k].palm.left), x.palm.right.distanceTo(f[k].palm.right)]));
      assert.ok(far <= ONE_FRAME, `a hand goes ${far.toFixed(2)} m in one frame`);
    }); }
  } finally { setHumanGround(null); }
});

test('#11242: through a give a thing with a handle stays turned beside the forearm, in the hand that gives and in the one that takes', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const [what, grip, box, turns] of GRIPPED) await t.test(`${name}: ${what}, ${hand === 1 ? 'left' : 'right'} hand`, () => {
      const seen: { ms: number; turn: number; across: number; inside: number }[] = [], at = new THREE.Vector3(...grip).divideScalar(1000), aside = hand === 1 ? -160 : 160, body = new THREE.Box3(new THREE.Vector3(...box.min), new THREE.Vector3(...box.max));
      play(tpl, { mode: 'take', hand, ahead: 420, aside, thing: { kind: 'fixture:held@1', grip, box }, lays: { after: 1_800_000, ahead: 420, aside }, given: true }, 5, (x) => {
        const id = Object.keys(x.body.bones())[0]; assert.match(id, /^v2_b_7/);
        const held = [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.get(id)?.values() ?? []][0]?.picture.object;
        if (!held || x.ms > 1_799) return;
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!, turned = x.root.getWorldQuaternion(new THREE.Quaternion()).invert().multiply(held.getWorldQuaternion(new THREE.Quaternion()));
        const wrist = arm.hand.getWorldPosition(new THREE.Vector3()), elbow = arm.lower.getWorldPosition(new THREE.Vector3()), along = Array.from({ length: 21 }, (_, k) => held.worldToLocal(wrist.clone().lerp(elbow, k / 20)));
        seen.push({ ms: x.ms, turn: 2 * Math.atan2(turned.y, turned.w) / DEG, across: acrossArm(arm, held, at), inside: along.filter((p) => body.containsPoint(p) && !(what === 'a handle on the far side' && p.x > .045 && Math.abs(p.z) > .015)).length }); // (beside a handle there is nothing, though its box is as wide as the cup)
      });
      const off = Math.max(...seen.map((x) => turns ? Math.abs(x.across - 90) : Math.abs(x.turn))), step = Math.max(...seen.slice(1).map((x, k) => Math.abs(x.turn - seen[k].turn))), through = seen.filter((x) => x.inside > 0);
      t.diagnostic(`${name}, ${what}: ${seen.length} pictures from ${seen[0].ms.toFixed(0)} to ${seen.at(-1)!.ms.toFixed(0)} ms, at most ${off.toFixed(1)} degrees from ${turns ? 'beside the arm' : 'as it was'}, ${step.toFixed(1)} in a frame; the forearm goes through it in ${through.length}`);
      assert.ok(seen.length > 100, 'it is held all the while');
      assert.ok(off < (turns ? 5 : .5) && step < 8, `it turns ${off.toFixed(1)} degrees away, ${step.toFixed(1)} in a frame`);
      if (turns && box.max[0] - box.min[0] < .2) assert.equal(through.length, 0, 'the forearm goes through it'); // (a bowl 0.24 m wide reaches the arm stretched out beside it, turned or not)
    }); }
  } finally { setHumanGround(null); }
});

/** #11242: how straight a hand's four fingers are: 1 stretched out, less the more they close. */
const straight = (arm: Arm) => { const at = arm.fingers.map((o) => o.getWorldPosition(new THREE.Vector3())); return [0, 1, 2, 3].reduce((sum, f) => { const [a, b, c, d] = at.slice(f * 4, f * 4 + 4); return sum + a.distanceTo(d) / (a.distanceTo(b) + b.distanceTo(c) + c.distanceTo(d)) / 4; }, 0); };
test('#11242: a hand that gives or takes from hand to hand keeps its fingers round the thing as it reaches, and opens them only as it lets go', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const [what, grip, box, turns] of GRIPPED.filter(([, , b]) => b.max[0] - b.min[0] < .2)) await t.test(`${name}: ${what}, ${hand === 1 ? 'left' : 'right'} hand`, () => {
      const seen: { ms: number; open: number }[] = [], aside = hand === 1 ? -160 : 160;
      play(tpl, { mode: 'take', hand, ahead: 420, aside, thing: { kind: 'fixture:held@1', grip, box }, lays: { after: 1_800_000, ahead: 420, aside }, given: true }, 5, (x) => {
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!;
        seen.push({ ms: x.ms, open: straight(arm) });
      });
      // (a third of a second after it is taken they are round it, and until 0.12 s before it is given; between, no picture shows them jump)
      const round = seen.find((x) => x.ms > 1_000)!.open, held = Math.max(...seen.filter((x) => x.ms > 330 && x.ms < 1_670).map((x) => x.open)), step = Math.max(...seen.map((x, k) => x.ms > 0 && x.ms < 1_900 ? Math.abs(x.open - seen[k - 1].open) : 0));
      t.diagnostic(`${name}, ${what}: ${round.toFixed(2)} round it, ${held.toFixed(2)} at most while it is held; ${step.toFixed(3)} at most in a frame`);
      assert.ok(held < round + .04, `the fingers open to ${held.toFixed(2)} with the thing in them, ${round.toFixed(2)} round it`);
      assert.ok(step < (turns ? .2 : .07), `the fingers go ${step.toFixed(3)} in one frame`); // (#11345: from open to closed round a handle, in 0.12 s)
    }); }
  } finally { setHumanGround(null); }
});

test('#10441: a page that opens in the middle of a walk, or just after a take, draws at once, and no hand jumps', async (t) => {
  setHumanGround(() => 0);
  // (what the page never saw of a walk or a reach it cannot draw: the arms begin elsewhere than with the whole past, and go on from there.
  // Where a reach is still to come the bound is that of every reach here, else half of it)
  const CASES: [string, Reach, number, number?][] = [['in mid-stride', { mode: 'take', hand: 1, walk: 0 }, -1_020_000], ['in mid-stride, a take at the end of the walk', { mode: 'take', hand: 1, walksIn: 0 }, 1_130_000, ONE_FRAME],
    ['0.1 s after a take', { mode: 'take', hand: 1 }, -100_000], ['0.3 s after a take', { mode: 'take', hand: 2 }, -300_000], ['0.6 s after a take, and it walks off', { mode: 'take', hand: 1, walk: 700_000 }, -600_000], ['0.1 s after a take, and it walks off', { mode: 'take', hand: 1, walk: 200_000 }, -100_000]];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(name);
      await t.test(name, () => {
        for (const [what, r, before, bound = ONE_FRAME / 2] of CASES) for (const phase of [0, 3.5]) {
          const step = (f: Frame[]) => Math.max(...f.slice(1).flatMap((x, i) => (['left', 'right'] as const).map((s) => x.palm[s].distanceTo(f[i].palm[s]))));
          const cold = play(tpl, r, phase, undefined, before, false, true), whole = play(tpl, r, phase, undefined, before), apart = Math.max(...['left', 'right'].map((s) => cold[0].palm[s as 'left'].distanceTo(whole[0].palm[s as 'left'])));
          console.log(JSON.stringify({ name, what, phase, step: +step(cold).toFixed(4), withTheWholePast: +step(whole).toFixed(4), apartAtFirst: +apart.toFixed(4), activity: cold[0].activity }));
          assert.equal(cold.length, whole.length); assert.ok(step(cold) <= bound, `${what}, ${phase} s: a hand goes ${step(cold).toFixed(3)} m in one frame, ${step(whole).toFixed(3)} with the whole past`);
        }
      });
    }
  } finally { setHumanGround(null); }
});

/** #11345: the points of the drawn body that go with the wrist, the fingers or the thumb more than with any other bone. */
function skinOf(root: THREE.Object3D, arm: Arm): { mesh: THREE.SkinnedMesh; points: number[] }[] {
  const own = new Set<THREE.Object3D>([arm.hand, ...arm.fingers, ...arm.thumb]), out: { mesh: THREE.SkinnedMesh; points: number[] }[] = [];
  root.traverse((o) => {
    const mesh = o as THREE.SkinnedMesh; if (!mesh.isSkinnedMesh || !mesh.visible) return;
    const at = mesh.geometry.getAttribute('skinIndex'), w = mesh.geometry.getAttribute('skinWeight');
    const points = Array.from({ length: at.count }, (_, i) => i).filter((i) => { let k = 0; for (let j = 1; j < 4; j++) if (w.getComponent(i, j) > w.getComponent(i, k)) k = j; return own.has(mesh.skeleton.bones[at.getComponent(i, k)]); });
    if (points.length) out.push({ mesh, points });
  });
  return out;
}
test('#11345: the hand that holds a cup by its handle is at the handle and not inside the cup: while it is held, and all through a give', async (t) => {
  setHumanGround(() => 0);
  const R = .042, H = .09, grip: [number, number, number] = [62, 48, 0], box = { min: [-R, 0, -R] as [number, number, number], max: [.07, H, R] as [number, number, number] };
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const hand of [1, 2] as const) for (const given of [true, false]) await t.test(`${name}: ${given ? 'a give' : 'from a table and back'}, ${hand === 1 ? 'left' : 'right'} hand`, () => {
      const where = { ahead: 420, aside: hand === 1 ? -160 : 160 }, seen: { ms: number; deep: number; off: number }[] = [], p = new THREE.Vector3(), handle = new THREE.Vector3(.068, .048, 0); let skin: ReturnType<typeof skinOf> | undefined, points = 0;
      play(tpl, { mode: 'take', hand, ...where, thing: { kind: 'fixture:held@1', grip, box, size: [90, 90, 84] }, lays: { after: 1_800_000, ...where }, ...(given ? { given } : {}) }, 5, (x) => {
        // (on a table it does not turn where it is taken or laid down, #9658: there the hand comes over it from above)
        if (given ? x.ms < 0 || x.ms > 1_799 : x.ms < 950 || x.ms > 1_350) return;
        const id = Object.keys(x.body.bones())[0], held = [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.get(id)?.values() ?? []][0]?.picture.object;
        if (!held) return;
        x.root.updateMatrixWorld(true);
        skin ??= skinOf(x.root, (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(id)!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!);
        points = skin.reduce((sum, k) => sum + k.points.length, 0);
        let deep = -Infinity, off = Infinity;
        for (const { mesh, points } of skin) for (const i of points) { held.worldToLocal(mesh.localToWorld(mesh.getVertexPosition(i, p))); off = Math.min(off, p.distanceTo(handle)); if (p.y > 0 && p.y < H) deep = Math.max(deep, R - Math.hypot(p.x, p.z)); }
        seen.push({ ms: x.ms, deep, off });
      });
      // (from hand to hand the fingers close in the first 0.12 s and open in the last: a little of them goes through the wall there)
      const [most, opens] = [seen.filter((x) => x.ms > 120 && x.ms < 1_680), seen].map((all) => all.reduce((a, b) => b.deep > a.deep ? b : a)), off = Math.max(...seen.filter((x) => x.ms > 200 && x.ms < 1_680).map((x) => x.off));
      t.diagnostic(`${name}, ${hand === 1 ? 'left' : 'right'}, ${given ? 'a give' : 'held'}: ${(most.deep * 1000).toFixed(0)} mm of the hand in the cup at most, at ${most.ms.toFixed(0)} ms, ${(opens.deep * 1000).toFixed(0)} as they close and open; the handle ${(off * 1000).toFixed(0)} mm from the skin at most (${seen.length} pictures, ${points} points)`);
      assert.ok(seen.length > (given ? 100 : 20) && points > 300, 'the hand is looked at');
      assert.ok(most.deep < .008 && opens.deep < .016, `the hand is ${(most.deep * 1000).toFixed(0)} mm inside the cup at ${most.ms.toFixed(0)} ms, ${(opens.deep * 1000).toFixed(0)} at ${opens.ms.toFixed(0)}`);
      assert.ok(off < .02, `the handle is ${(off * 1000).toFixed(0)} mm from the hand`);
    }); }
  } finally { setHumanGround(null); }
});

/** The most a hand turns in one frame, degrees: 60 on its way before, 180 at the world's moment where the cup stood turned. */
const TURNS_FRAME = 60;
test('#11415: a cup put down goes with the hand to its place, a hand that takes one goes to its handle, whatever way that points, and neither goes through it', async (t) => {
  setHumanGround(() => 0);
  type Mm = [number, number, number];
  // and Eden's cup of coffee by its own record, whose size has the handle in it: how far its side is, is said by its rim
  const coffee = JSON.parse(await readFile(new URL('../../../../content/kinds/kitchen/cup_of_coffee.json', import.meta.url), 'utf8')) as { geometry: { bounds_mm: Mm }; points: { grip: { at_mm: Mm }; rim: { at_mm: Mm } } };
  const every = [[400, 0], [700, 0], [1000, 0], ...[45, 90, 135, 180, 225, 270, 315].flatMap((a) => [[400, a], [700, a], [900, a]])];
  const CUPS: { what: string; R: number; H: number; grip: Mm; size: Mm; rim?: Mm; cases: number[][] }[] = [{ what: 'a cup', R: .042, H: .09, grip: [62, 48, 0], size: [90, 90, 84], cases: every },
    { what: 'a cup of coffee', R: .04, H: .088, grip: coffee.points.grip.at_mm, size: coffee.geometry.bounds_mm, rim: coffee.points.rim.at_mm, cases: [[400, 0], [900, 0], [700, 90], [700, 225]] }];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const { what, R, H, grip, size, rim, cases } of CUPS) for (const mode of ['put', 'take'] as const) for (const hand of [1, 2] as const) for (const [ahead, turned] of cases) await t.test(`${name}: ${what}, ${mode}, ${hand === 1 ? 'left' : 'right'} hand, ${ahead / 1000} m, turned ${turned}`, () => {
      const box = { min: [-R, 0, -R] as Mm, max: [R + .028, H, R] as Mm };
      const side = hand === 1 ? 'left' : 'right', place = new THREE.Vector3(ahead, 760, 0).divideScalar(1000), p = new THREE.Vector3(); let skin: ReturnType<typeof skinOf> | undefined;
      const seen: { ms: number; off: number; cup: THREE.Vector3 }[] = [], deep = { by: -1, ms: 0 }, ways: THREE.Quaternion[] = [];
      const f = play(tpl, { mode, hand, ahead, aside: 0, thing: { kind: 'fixture:held@1', grip, box, size, rim, turned } }, 5, (x) => {
        if (x.ms < -520 || x.ms > 1000) return;
        const held = x.holds && [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
        const arm = (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!;
        x.root.updateMatrixWorld(true); skin ??= skinOf(x.root, arm); ways.push(arm.hand.getWorldQuaternion(new THREE.Quaternion()));
        if (held) { const cup = held.getWorldPosition(new THREE.Vector3()).sub(x.root.position); seen.push({ ms: x.ms, off: cup.distanceTo(place), cup }); }
        for (const { mesh, points } of skin) for (const i of points) {
          mesh.localToWorld(mesh.getVertexPosition(i, p)); if (held) held.worldToLocal(p); else p.sub(x.root.position).sub(place);
          if (p.y > 0 && p.y < H && R - Math.hypot(p.x, p.z) > deep.by) { deep.by = R - Math.hypot(p.x, p.z); deep.ms = x.ms; }
        }
      });
      const at = mode === 'put' ? seen.at(-1)! : seen.find((x) => x.ms > 5)!, palms = f.map((x) => x.palm[side]);
      const cups = Math.max(...seen.slice(1).map((x, k) => x.ms - seen[k].ms < 20 && (mode === 'put' || seen[k].ms > 5) ? x.cup.distanceTo(seen[k].cup) : 0)), hands = Math.max(...palms.slice(1).map((x, k) => x.distanceTo(palms[k])));
      const turns = Math.max(...ways.slice(1).map((q, k) => q.angleTo(ways[k]))) / DEG;
      t.diagnostic(`${name}, ${what}, ${mode}, ${side}, ${ahead / 1000} m, turned ${turned}: the cup is ${(at.off * 1000).toFixed(1)} mm from its place at ${at.ms.toFixed(0)} ms, goes ${(cups * 1000).toFixed(0)} mm in a frame at most, the hand ${(hands * 1000).toFixed(0)} and ${turns.toFixed(0)} degrees; skin ${(deep.by * 1000).toFixed(0)} mm in it at ${deep.ms.toFixed(0)} ms`);
      assert.ok(at.off < .01, `the cup is ${(at.off * 1000).toFixed(0)} mm from its place as the hand ${mode === 'put' ? 'lets go' : 'has it'}`);
      assert.ok(cups <= hands + (turned ? .015 : .002), // (one that turns in the hand swings about it: 12 mm at most)
        `the cup goes ${(cups * 1000).toFixed(0)} mm in one frame, the hand ${(hands * 1000).toFixed(0)}`);
      assert.ok(deep.by < (turned ? .015 : .01), `the hand is ${(deep.by * 1000).toFixed(0)} mm in the cup at ${deep.ms.toFixed(0)} ms`);
      assert.ok(hands <= ONE_FRAME, `the hand goes ${hands.toFixed(2)} m in one frame`);
      assert.ok(turns < TURNS_FRAME, `the hand turns ${turns.toFixed(0)} degrees in one frame`);
    }); }
  } finally { setHumanGround(null); }
});

test('#11415: a thing held by its rim turns in the hand from the way it stands to the way it is held, and back, whatever way that is, and neither leaps as the hand takes it or lets it go', async (t) => {
  setHumanGround(() => 0);
  type Mm = [number, number, number];
  const entry = async (file: string) => JSON.parse(await readFile(new URL(`../../../../content/kinds/${file}.json`, import.meta.url), 'utf8')) as { geometry: { bounds_mm: Mm }; points: Record<string, { role: string; at_mm: Mm }> };
  const files = globSync('*/{mess_kit,ration_tin}.json', { cwd: new URL('../../../../content/kinds/', import.meta.url) }).map((f) => f.slice(0, -5)); assert.equal(files.length, 2);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const file of files) { const { geometry: { bounds_mm: size }, points } = await entry(file), grip = Object.values(points).find((p) => p.role === 'grip')!.at_mm;
      // 0: as an older world left it, its hold away from the body; 90 and 270: to the one side and the other, as it is put down now; 45: as near to that as a table's quarter turns let it
      for (const mode of ['put', 'take'] as const) for (const hand of [1, 2] as const) for (const turned of [0, 45, 90, 180, 270]) await t.test(`${name}: ${file}, ${mode}, ${hand === 1 ? 'left' : 'right'} hand, turned ${turned}`, () => {
        const [w, h, d] = size.map((mm) => mm / 1000), box = { min: [-w / 2, 0, -d / 2] as Mm, max: [w / 2, h, d / 2] as Mm }, side = hand === 1 ? 'left' : 'right';
        const place = new THREE.Vector3(.5, .76, 0), way = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 1, 0), turned * DEG), seen: { ms: number; at: THREE.Vector3; q: THREE.Quaternion }[] = [];
        const f = play(tpl, { mode, hand, ahead: 500, aside: 0, thing: { kind: 'fixture:held@1', grip, box, size, turned } }, 5, (x) => {
          const held = x.holds && [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
          if (held && x.ms > -520 && x.ms < 1000) seen.push({ ms: x.ms, at: held.getWorldPosition(new THREE.Vector3()).sub(x.root.position), q: held.getWorldQuaternion(new THREE.Quaternion()) });
        });
        const own = seen.filter((x) => mode === 'put' || x.ms > 5), end = mode === 'put' ? own.at(-1)! : own[0], off = end.at.distanceTo(place), turnedOff = end.q.angleTo(way) / DEG;
        const steps = own.slice(1).map((x, k) => x.q.angleTo(own[k].q) / DEG), spins = Math.max(...steps), when = own[steps.indexOf(spins) + 1].ms, palms = f.map((x) => x.palm[side]), hands = Math.max(...palms.slice(1).map((x, k) => x.distanceTo(palms[k])));
        t.diagnostic(`${name}, ${file}, ${mode}, ${side}, turned ${turned}: ${turnedOff.toFixed(1)} degrees and ${(off * 1000).toFixed(0)} mm off its place at ${end.ms.toFixed(0)} ms, turns ${steps.reduce((a, b) => a + b, 0).toFixed(0)} degrees in all, ${spins.toFixed(0)} in a frame at most, at ${when.toFixed(0)} ms; the hand goes ${(hands * 1000).toFixed(0)} mm`);
        assert.ok(turnedOff < 3, `${turnedOff.toFixed(0)} degrees from the way it stands`);
        assert.ok(off < .04, `${(off * 1000).toFixed(0)} mm from its place`); // (with its hold on the other hand's side the arm falls that short of it)
        assert.ok(spins < 15, `it turns ${spins.toFixed(0)} degrees in one frame`);
        assert.ok(hands <= ONE_FRAME, `the hand goes ${hands.toFixed(2)} m in one frame`);
      }); } }
  } finally { setHumanGround(null); }
});

/** How far a hand may be in the ground, m: the arm falls so far short of where it is asked to be (it was up to 0.116). Round the handle of a
 *  cup that stands there the knuckles are lower than that: lifted out, the cup would hop. */
const IN_GROUND = .02, ROUND_A_HANDLE = .03;
test('#11415: a hand that lays a cup on the ground or takes one from there does not go through the ground, empty or not, nor snatches at it, whether the body stands or sits there', async (t) => {
  setHumanGround(() => 0);
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const onGround of [undefined, true] as const) for (const mode of ['put', 'take'] as const) for (const hand of [1, 2] as const) for (const turned of [10, 100, 190]) await t.test(`${name}: ${onGround ? 'sits there' : 'stands'}, ${mode}, ${hand === 1 ? 'left' : 'right'} hand, turned ${turned}`, () => {
      const p = new THREE.Vector3(), under = { by: 0, ms: 0 }, there = { by: 0, ms: 0 }, place = new THREE.Vector3(.5, 0, hand === 1 ? -.25 : .25); let skin: ReturnType<typeof skinOf> | undefined, off = 0;
      const f = play(tpl, { mode, hand, onGround, ahead: 500, aside: hand === 1 ? -250 : 250, high: 40, thing: { kind: 'fixture:held@1', grip: [62, 48, 0], box: { min: [-.042, 0, -.042], max: [.07, .09, .042] }, size: [90, 90, 84], turned } }, 5, (x) => {
        if (x.ms < -520 || x.ms > 1000) return;
        const held = x.holds && [...(x.body as unknown as { heldPictures: Map<string, Map<string, { picture: { object: THREE.Object3D } }>> }).heldPictures.values()].flatMap((m) => [...m.values()])[0]?.picture.object;
        x.root.updateMatrixWorld(true); skin ??= skinOf(x.root, (x.body as unknown as { views: Map<string, { arms: Arm[] }> }).views.values().next().value!.arms.find((a) => Math.sign(a.side) === (hand === 1 ? 1 : -1))!);
        for (const { mesh, points } of skin) for (const i of points) { mesh.localToWorld(mesh.getVertexPosition(i, p)); const u = held || Math.abs(x.ms) < 120 ? there : under; if (-p.y > u.by) { u.by = -p.y; u.ms = x.ms; } }
        if (held && Math.abs(x.ms) < 17) off = held.getWorldPosition(new THREE.Vector3()).sub(x.root.position).distanceTo(place);
      });
      assert.ok(under.by < IN_GROUND, `the hand is ${(under.by * 1000).toFixed(0)} mm in the ground at ${under.ms.toFixed(0)} ms`);
      const palms = f.map((x) => x.palm[hand === 1 ? 'left' : 'right']), far = Math.max(...palms.slice(1).map((x, k) => x.distanceTo(palms[k])));
      assert.ok(far <= ONE_FRAME, `the hand goes ${far.toFixed(2)} m in one frame`);
      assert.ok(there.by < ROUND_A_HANDLE, `round the handle the hand is ${(there.by * 1000).toFixed(0)} mm in the ground at ${there.ms.toFixed(0)} ms`);
      if (!onGround && turned === 100) assert.ok(off < .01, `the cup is ${(off * 1000).toFixed(0)} mm from its place, lifted with the hand`);
    }); }
  } finally { setHumanGround(null); }
});

/** The farthest a hand goes in one frame, m, as a body that has a cup at arm's length turns round at once to sit or to walk off: 0.128, the body's own turn (one that gave the lean up at once: 0.22 to 0.48). */
const TURNS_WITH_CUP = .13;
test('#11415: whatever a body does right after it takes a cup, no hand jumps, and for one low down near it its feet stay', async (t) => {
  setHumanGround(() => 0);
  const thing: Reach['thing'] = { kind: 'fixture:held@1', grip: [62, 48, 0], box: { min: [-.042, 0, -.042], max: [.07, .09, .042] }, size: [90, 90, 84] };
  const CASES: [string, Reach, stays?: true][] = [
    ...[200, 40].map((high): [string, Reach] => [`walks up to one ${high} mm up beside its feet`, { mode: 'take', hand: 1, high, ahead: 50, aside: -430, walksIn: 0 }]),
    ...[200, 40].map((high): [string, Reach, true] => [`takes one ${high} mm up, 0.42 m ahead`, { mode: 'take', hand: 1, high, ahead: 420, aside: -160 }, true]),
    ...[100_000, 300_000].map((at): [string, Reach] => [`sits down ${at / 1e6} s after it took one far off`, { mode: 'take', hand: 1, ahead: 900, sitsDown: at }]),
    ['walks off 0.1 s after it took one far off', { mode: 'take', hand: 1, ahead: 900, walk: 100_000 }]];
  try {
    for (const name of Object.keys(CHARACTER_WIRE)) { const tpl = await template(name); for (const [what, r, stays] of CASES) await t.test(`${name}: ${what}`, () => {
      const feet: THREE.Vector3[][] = [], far: string[] = [];
      const f = play(tpl, { ...r, thing }, 5, (x) => { if (stays) feet.push([...(x.body as unknown as { views: Map<string, { legs: { foot: THREE.Object3D }[] }> }).views.values()][0].legs.map((l) => l.foot.getWorldPosition(new THREE.Vector3()))); });
      for (let k = 1; k < f.length; k++) for (const s of ['left', 'right'] as const) { const d = f[k].palm[s].distanceTo(f[k - 1].palm[s]); if (d > TURNS_WITH_CUP) far.push(`the ${s} hand ${d.toFixed(2)} m at ${f[k].ms.toFixed(0)} ms`); }
      assert.deepEqual(far, [], 'in one frame');
      const slid = Math.max(0, ...feet.flatMap((now) => now.map((p, i) => p.distanceTo(feet[0][i])))); assert.ok(slid < .01, `a foot goes ${(slid * 1000).toFixed(0)} mm`);
    }); }
  } finally { setHumanGround(null); }
});
