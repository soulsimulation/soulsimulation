// What the tests of hands that reach share (hand-after-a-reach, hand-after-two-reaches and hand-round-a-cup.test.ts): the real
// rigs, a world's records of a reach, and the pictures the live page draws of it.
import { readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { V2Bridge } from './bridge.ts';
import { seededLooksReady } from './take-bodies.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { HumanViews } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';
import { palm, type Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { WorldIdleLife, type IdleSoul } from '../WorldIdleLife.ts';
import { WorldMotionHistory } from '../WorldMotionHistory.ts';

await seededLooksReady();
export const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, FRAME = 1_000_000 / 60, AT = T0 + 6_000_000;
export const TABLE = 'fixture:table@1', CUP = 'fixture:cup@1', BODY = 'souls:humanoid@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
export const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
export const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
export async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'hand-after-a-reach-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}
/** A take or a put by a standing body: the hand (1 left, 2 right), how far ahead and to the right the thing is (mm), and what cuts the reach
 *  short, µs after the world's moment: a walk, another move, sitting down, or the next reach. */
export type Reach = { mode: 'take' | 'put'; hand: 1 | 2; ahead?: number; aside?: number; walk?: number; move?: [name: string, after: number, lasts: number]; /** How high the first thing's grip lies, mm; 800 if not said. */ high?: number;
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
export const alongAt = (r: Reach, t: number) => (t - T0) / 1e6 * (r.rides ?? 0) / 1000;
export const DEG = Math.PI / 180;
export function takesOf(r: Reach) {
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
export type Chunk = Parameters<WorldMotionHistory['history']>[1];
export type Frame = { ms: number; activity: string; palm: Record<'left' | 'right', THREE.Vector3>; holds: boolean; body: HumanViews; root: THREE.Object3D };
/** A sample without the look its id picks, in the poses it comes from too (a pose of another look is none to come from). */
export function plain<T extends object>({ bodyModel: _, ...p }: T & { bodyModel?: unknown }): T {
  const o = p as Record<string, { sample?: object; startSample?: object; history?: { sample: object }[] } | undefined>;
  for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) { const from = o[k]; if (from) o[k] = { ...from, ...(from.sample ? { sample: plain(from.sample) } : {}), ...(from.history ? { history: from.history.map((h) => ({ ...h, sample: plain(h.sample) })) } : {}) }; }
  if (o.seatGlide?.startSample) o.seatGlide = { ...o.seatGlide, startSample: plain(o.seatGlide.startSample) };
  return p as T;
}
/** Every picture from `before` µs before the world's moment (0.6 s) to 2.4 s after it, at 60 a second, `phase` s into the idle turns.
 *  `elsewhere`: looking back from a time when the things lie somewhere again, so the page has no picture of them for the hand.
 *  `cold`: the page opens with the first of these pictures, and its stream begins with the part that one lies in (#10441). */
export function play(tpl: Awaited<ReturnType<typeof template>>, r: Reach, phase: number, each?: (f: Frame) => void, before = 600_000, elsewhere = false, cold = false): Frame[] {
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
export const ONE_FRAME = 0.12;
export const REACHES: [string, Reach][] = [['a take with the left hand', { mode: 'take', hand: 1 }], ['a take with the right hand', { mode: 'take', hand: 2 }], ['a put', { mode: 'put', hand: 1 }],
  ['a take a walk cuts short', { mode: 'take', hand: 1, walk: 100_000 }], ['a put a walk cuts short', { mode: 'put', hand: 1, walk: 400_000 }],
  ['a take a wave cuts short', { mode: 'take', hand: 1, move: ['souls:wave', 400_000, 2_000_000] }], ['a nod just after a take', { mode: 'take', hand: 1, move: ['souls:nod', 900_000, 1_500_000] }],
  // beyond the arm, the body leans over for it (below): in, out, and straightening when cut short
  ['a far take', { mode: 'take', hand: 1, ahead: 900, aside: 350 }], ['a far put', { mode: 'put', hand: 2, ahead: 900, aside: 350 }], ['a far take a walk cuts short', { mode: 'take', hand: 1, ahead: 900, walk: 100_000 }],
  ['a far take a wave cuts short', { mode: 'take', hand: 1, ahead: 900, move: ['souls:wave', 400_000, 2_000_000] }]];
/** #8876: the page moves a posed body once more before the draw (idle life: breathing, a turn to the Soul it talks to, a
 *  shift of weight, a look round) and puts it back after. Each frame here does what the page does then (LiveWorld): idle
 *  life, then `followHands`. Returns, m, how far the thing's grip is from the palm that holds it, as drawn, before and
 *  after `followHands`; how far idle life moved each palm (m, world); and whether the world says a hand of the body touches
 *  a place (`handAt`, `otherAt`; the page reads the same fields of the world's frame). `near`: a Soul 1 m off to the side,
 *  which the body talks to (standing) or which faces it (seated). */
export function afterIdleLife(f: Frame, life: WorldIdleLife, seconds: number, r: Reach, near: boolean) {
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
  const posed = view.arms.map((a) => palm(a, new THREE.Vector3())), was = off();
  life.apply(near ? [self, other] : [self], seconds, 1 / 60);
  root.updateMatrixWorld(true);
  const moved = Object.fromEntries(view.arms.map((a, i) => [sideOf(a), palm(a, new THREE.Vector3()).sub(posed[i])])) as Record<'left' | 'right', THREE.Vector3>;
  const before = off();
  f.body.followHands();
  const after = off();
  life.restore();
  root.updateMatrixWorld(true);
  return { was, before, after, moved, handContact };
}
/** #11345: the points of the drawn body that go with the wrist, the fingers or the thumb more than with any other bone. */
export function skinOf(root: THREE.Object3D, arm: Arm): { mesh: THREE.SkinnedMesh; points: number[] }[] {
  const own = new Set<THREE.Object3D>([arm.hand, ...arm.fingers, ...arm.thumb]), out: { mesh: THREE.SkinnedMesh; points: number[] }[] = [];
  root.traverse((o) => {
    const mesh = o as THREE.SkinnedMesh; if (!mesh.isSkinnedMesh || !mesh.visible) return;
    const at = mesh.geometry.getAttribute('skinIndex'), w = mesh.geometry.getAttribute('skinWeight');
    const points = Array.from({ length: at.count }, (_, i) => i).filter((i) => { let k = 0; for (let j = 1; j < 4; j++) if (w.getComponent(i, j) > w.getComponent(i, k)) k = j; return own.has(mesh.skeleton.bones[at.getComponent(i, k)]); });
    if (points.length) out.push({ mesh, points });
  });
  return out;
}
