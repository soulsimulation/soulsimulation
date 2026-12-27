// #11263: two Souls who greet each other. The world's records of a handshake, a high five, a fist bump and a hug go through the
// page's own bridge, takes and people onto the real rigs, window after window as the live page draws them: the hands are where the
// two meet at the moment the world has them touch, there as long as it says, and back when it ends, without a jump.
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
import { type HumanViews, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import type { Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';

await seededLooksReady();
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, AT = T0 + 6_000_000, S = 1_000_000;
const BODY = 'souls:humanoid@1', SEAT = 'fixture:seat@1', RIDE = 'fixture:ride@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2 as const, slot: 1 }, { name: 'souls:hand-right', class: 2 as const, slot: 2 }] };
/** When the library has two touch, begin to let go and be done, s: the ends of its move's phases. */
const phases = async (move: string): Promise<number[]> => {
  const { phases: p } = JSON.parse(await readFile(new URL(`../../../../content/moves/${move}.json`, import.meta.url), 'utf8')) as { phases: { start_up_us: number; slide_us?: number; recovery_us: number } };
  const out = [p.start_up_us]; if (p.slide_us) out.push(out[0] + p.slide_us); return [...out, out.at(-1)! + p.recovery_us].map((us) => us / S);
};
const rigDir = process.env.HUMAN_RIG_DIR ?? fileURLToPath(new URL('../../../../mars/viewer/public/modular/environment/', import.meta.url));
async function template(name: string) {
  const loader = new GLTFLoader();
  loader.register(() => ({ name: 'greetings-meet-material', loadMaterial: async () => new THREE.MeshStandardMaterial() }));
  const read = async (file: string) => { const b = await readFile(rigDir + '/' + file); return loader.parseAsync(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength), ''); };
  const wire = CHARACTER_WIRE[name as keyof typeof CHARACTER_WIRE], mesh = await read(wire.mesh);
  mesh.animations = (await read(wire.clips)).animations;
  return templateFromGltf(name, mesh);
}
const templates = new Map(await Promise.all(['casual', 'woman'].map(async (n) => [n, await template(n)] as const)));

/** Turned about the upright by `deg`: 90 faces along +z. */
const facing = (deg: number) => { const a = deg * Math.PI / 360; return [Math.round(Math.cos(a) * Q), 0, Math.round(-Math.sin(a) * Q), 0]; };
/** Two bodies .55 m apart and face to face, as the library's kinds have them, one of them seated or not; each does the same to the other. */
type Greeting = { move: string; ends: number[]; /** the act is over sooner than its record planned, s */ cut?: number; /** what both do from the moment it ends */ next?: string; seated?: true; /** both sit in something that goes this far a second across the line between them, m */ rides?: number;
  /** they stand side by side and look one way, .58 m apart, and both walk that way at 1.2 m/s between these two times, s */ beside?: { walk: [number, number] } };
type Frame = { s: number; palms: THREE.Vector3[][]; /** of each one's right hand */ held: Held[]; /** how far each one's shoulders are turned from the way they were put, degrees */ turned: number[] };
/** How a hand is held, in the world: where its middle finger points and its palm faces, how far that finger is bent, degrees,
 *  how far its tip is to the palm's side, and the thumb's from the middle joints of the first two fingers, m. */
type Held = { points: THREE.Vector3; faces: THREE.Vector3; bent: number; into: number; thumb: number };
function heldOf(a: Arm): Held {
  const at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3()), wrist = at(a.hand), knuckle = at(a.fingers[5]), tip = at(a.fingers[7]), hand = knuckle.clone().sub(wrist);
  const faces = new THREE.Vector3().crossVectors(a.curlAxis!, a.palmLocal).normalize().applyQuaternion(a.hand.getWorldQuaternion(new THREE.Quaternion())), thumb = at(a.thumb[2]).distanceTo(at(a.fingers[2]).add(at(a.fingers[6])).multiplyScalar(0.5));
  return { points: tip.clone().sub(wrist).normalize(), faces, into: tip.clone().sub(knuckle).dot(faces), thumb, bent: tip.sub(knuckle).angleTo(hand) * 180 / Math.PI };
}
function film(g: Greeting, from: number, to: number, fps = 60): Frame[] {
  const b = new V2Bridge({ rulesVersion: 'greetings-meet/1' }), ids = ['b.7', 'b.8'], mm = (m: number) => Math.round(m * 1e6);
  const node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos, slot: null as number | null, rot: [Q, 0, 0, 0], at: null, ...extra });
  const legacy = (name: string) => [{ family: 'humanoid', model: name, params: {} }];
  b.looks(ids.map((_, i) => ({ hash: `a${i}`.repeat(32), size: 'standard', legacy: legacy(['casual', 'woman'][i]), resources: [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]] })) as never);
  const aboard = g.rides !== undefined, seat = (i: number) => ({ admits: 'body', posture: 'sit', at_mm: [0, 460, i * 550], yaw_mdeg: i ? -90_000 : 90_000 });
  if (aboard) b.courseAt = (_f, t) => [BigInt(Math.round((Number(t) - AT) * g.rides!)), 0n, 0n, BigInt(g.rides! * 1e6), 0n, 0n];
  b.receive({ t: 'snapshot', s: { removed: [], nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family }), ...(!aboard ? [] : [node('k.3', null, 'souls:kind@1', [0, 0, 0], { defines: RIDE, entry: enc({ owner: 'thing', slots: { one: seat(0), other: seat(1) } }) }),
      node('r.1', 'w.0', RIDE, [0, 0, 0], { course: new Uint8Array([1]), slots: [0, 1].map((i) => [i + 1, ...seat(i).at_mm, seat(i).yaw_mdeg, 1]) })]),
    node('k.2', null, 'souls:kind@1', [0, 0, 0], { defines: SEAT, entry: enc({ owner: 'thing', slots: { seat: { admits: 'body', posture: 'sit', at_mm: [0, 460, 0], yaw_mdeg: 0 } } }) }),
    ...(g.seated ? [node('t.1', 'w.0', SEAT, [0, 0, mm(0.55)], { rot: facing(-90) })] : []),
    ...ids.map((id, i) => aboard ? node(id, 'r.1', BODY, [0, 0, 0], { body: `a${i}`.repeat(32), soul: `soul-${id}`, slot: i + 1, at: T0 }) : node(id, i && g.seated ? 't.1' : 'w.0', BODY, i && g.seated ? [0, 0, 0] : [0, 0, mm(i * (g.beside ? 0.58 : 0.55))], { body: `a${i}`.repeat(32), soul: `soul-${id}`, ...(i && g.seated ? { slot: 1, at: T0 } : { rot: facing(g.beside ? 0 : i ? -90 : 90) }) }))] } } as never);
  const end = g.cut ?? g.ends.at(-1)!;
  const moves = ids.flatMap((id, i) => [{ body: id, name: `souls:${g.move}`, start: AT, ends: g.ends.map((e) => AT + e * S), target: ids[1 - i], run: `m1-${i}`, limbs: ['souls:hand-right'] },
    ...(g.next ? [{ body: id, name: `souls:${g.next}`, start: AT + end * S, ends: [AT + (end + 1) * S, AT + (end + 2) * S], target: null, run: `m2-${i}` }] : [])]);
  const over = g.cut === undefined ? [] : ids.map((id, i) => ({ body: id, at: AT + g.cut! * S, run: `m1-${i}` }));
  const [off, stop] = (g.beside?.walk ?? [0, 0]).map((w) => AT + w * S), gone = (at: number) => mm(1.2 * (Math.min(Math.max(at, off), stop) - off) / S);
  for (let n = 0; n < 24; n++) {
    const start = T0 + n * PART, here = (at: number) => at >= start && at < start + PART;
    b.receive({ t: 'part', p: { number: n, from: start, to: start + PART, removed: [], samples: !g.beside ? [] : Array.from({ length: 10 }, (_, k) => start + (k + 1) * 50_000).filter((at) => at > off && at <= stop).flatMap((at) => ids.map((id, i) => [id, 'w.0', null, at, gone(at), 0, mm(i * 0.58)])), moves: moves.filter((m) => here(m.start)), runEnds: over.filter((e) => here(e.at)), nodes: [], carryChanges: [] } } as never);
  }
  const chunks = (b.view.takes.chunks as unknown as { take: Take }[]).slice().sort((x, y) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity();
  const takes = chunks.map((c) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) })), out: Frame[] = [];
  const people = new TakePeople(takes[0].take as never, {} as never);
  people.setTemplates([templates.get('casual')!]); people.setBodyTemplates(new Map(templates));
  setHumanGround(() => 0);
  try {
    // (the page draws the seconds before too: what an act begins from is what was drawn then)
    for (let k = 0, s = from; s < to; s = from + ++k / fps) {
      const tick = (AT + s * S) / 50_000, { take, walked } = takes.find((x) => x.take.startTick <= tick && tick < x.take.startTick + x.take.ticks)!;
      people.setTake(take as never, walked as never);
      people.setWaterHistory(takes.map((x) => x.take).filter((x) => x.startTick <= take.startTick + take.ticks && x.startTick + x.ticks >= tick - 80) as never);
      people.show((tick - take.startTick) * 0.05, AT / S + s);
      const humans = (people as unknown as { humans: HumanViews }).humans, bones = humans.bones(), who = Object.keys(bones).sort();
      const views = (humans as unknown as { views: Map<string, { arms: Arm[] }> }).views;
      out.push({ s, palms: who.map((id) => (['left', 'right'] as const).map((side) => new THREE.Vector3(...(bones[id].arms.find((a) => a.side === side)!.palm as [number, number, number])))),
        held: who.map((id) => heldOf(views.get(id)!.arms[bones[id].arms.findIndex((a) => a.side === 'right')])),
        turned: who.map((id) => { const [l, r] = (['left', 'right'] as const).map((side) => views.get(id)!.arms[bones[id].arms.findIndex((a) => a.side === side)].upper.getWorldPosition(new THREE.Vector3())), across = r.sub(l); return Math.abs(Math.atan2(across.x, g.beside ? across.z : Infinity)) * 180 / Math.PI; }) });
    }
  } finally { people.dispose(); setHumanGround(null); }
  return out;
}
const apart = (f: Frame) => f.palms[0][1].distanceTo(f.palms[1][1]);
/** The longest way a hand goes from one picture to the next, m, and when. */
const furthest = (fs: readonly Frame[]) => fs.slice(1).reduce((most, f, i) => { const m = Math.max(...f.palms.flatMap((p, who) => p.map((x, k) => x.distanceTo(fs[i].palms[who][k])))); return m > most.m ? { m, s: f.s } : most; }, { m: 0, s: 0 });
const near = (fs: readonly Frame[], s: number) => fs.reduce((a, b) => Math.abs(b.s - s) < Math.abs(a.s - s) ? b : a);
/** Two palms in each other: 5 cm; two fists: their knuckles are, the palms 8.5 cm behind them each. */
const MET: Record<string, number> = { handshake: 0.05, high_five: 0.05, fist_bump: 0.19 };

test('#11263: the hands of two who greet each other meet when the world has them touch, stay as long as it says, and are back at its end', async (t) => {
  for (const move of Object.keys(MET)) for (const own of [false, true]) {
    // the library's times, and a world's own: slower to touch, and longer about it
    const ends = own ? (await phases(move)).map((e) => e * 1.7) : await phases(move);
    await t.test(`${move}, ${own ? "a world's own times" : "the library's times"}`, () => {
      const [touch, leaves, end] = [ends[0], ends.length > 2 ? ends[1] : ends[0], ends.at(-1)!], fs = film({ move, ends }, -0.5, end + 1);
      for (const s of touch === leaves ? [touch] : [touch, (touch + leaves) / 2, leaves]) assert.ok(apart(near(fs, s)) < MET[move], `${s.toFixed(2)} s in, the hands are ${apart(near(fs, s)).toFixed(2)} m apart`);
      const least = fs.reduce((a, b) => apart(b) < apart(a) - 0.005 ? b : a);
      assert.ok(least.s > touch - 0.1 && least.s < leaves + 0.1, `they are nearest ${least.s.toFixed(2)} s in, the world has them touch from ${touch} to ${leaves} s`);
      // on their way back in the last phase, and there when it is over
      assert.ok(apart(near(fs, (leaves + end) / 2)) > MET[move] + 0.1, 'half way through the last phase they have let go');
      const rest = near(fs, -0.1);
      for (const who of [0, 1]) assert.ok(near(fs, end).palms[who][1].distanceTo(rest.palms[who][1]) < 0.15, `as it ends a hand is ${near(fs, end).palms[who][1].distanceTo(rest.palms[who][1]).toFixed(2)} m from where it hung`);
      const far = furthest(fs);
      assert.ok(far.m < 0.13, `a hand goes ${far.m.toFixed(2)} m in one picture, ${far.s.toFixed(2)} s in`);
    });
  }
});

test('#11263: a high five is met with a flat hand, the palm to the other one', async () => {
  const ends = await phases('high_five'), f = film({ move: 'high_five', ends }, -0.5, ends[0] + 0.01).at(-1)!;
  f.held.forEach(({ points, faces, bent }, who) => {
    assert.ok(bent < 25, `the middle finger is bent by ${bent.toFixed(0)}°`);
    assert.ok(points.y > 0.8, `the fingers point up (${points.toArray().map((v) => v.toFixed(2)).join(', ')})`);
    assert.ok(faces.z * (who ? -1 : 1) > 0.8, `the palm faces the other (${faces.toArray().map((v) => v.toFixed(2)).join(', ')})`);
  });
});

test('#11263: a greeting cut short, or gone over from at once, lets the hand go from where it is', async (t) => {
  for (const move of ['handshake', 'high_five', 'hug']) for (const [what, next] of [['nothing', undefined], ['a nod', 'nod'], ['a clap', 'clap']] as const) {
    const ends = await phases(move);
    await t.test(`${move}, cut as the hands are together, then ${what}`, () => {
      const cut = ends[0] + 0.05, far = furthest(film({ move, ends, cut, next }, cut - 0.2, cut + 0.8));
      // (from above the head to the side in the .3 s one act goes over into the next)
      assert.ok(far.m < 0.15, `a hand goes ${far.m.toFixed(2)} m in one picture, ${(far.s - cut).toFixed(2)} s after the cut`);
    });
  }
});

test('#11263: one who stands and one who sits meet between the two, no higher than the one who sits reaches', async () => {
  for (const move of ['handshake', 'high_five']) {
    const ends = await phases(move), f = near(film({ move, ends, seated: true }, -0.5, ends[0] + 0.1), ends[0]);
    assert.ok(apart(f) < 0.08, `${move}: the hands are ${apart(f).toFixed(2)} m apart`);
  }
});

test('#11263: two on something under way greet each other where they are, not where they were', async () => {
  for (const move of ['handshake', 'high_five']) for (const rides of [0.5, 2]) {
    const ends = await phases(move);
    for (const f of film({ move, ends, rides }, 0, ends.at(-1)!)) for (const p of f.palms) {
      const behind = Math.abs(p[1].x - f.s * rides);
      assert.ok(behind < 0.3, `${move} at ${rides} m/s: ${f.s.toFixed(2)} s in, a hand is ${behind.toFixed(2)} m beside the two`);
    }
    const f = near(film({ move, ends, rides }, 0, ends[0] + 0.1), ends[0]);
    assert.ok(apart(f) < 0.2, `${move} at ${rides} m/s: the hands are ${apart(f).toFixed(2)} m apart`);
  }
});

test('#11263: only the hand that greets goes to the place: the other one is on its way to what comes next', async () => {
  for (const move of ['handshake', 'high_five']) {
    const ends = await phases(move), cut = ends[0] + 0.05, left = (f: Frame, who: number) => f.palms[who][0];
    const on = film({ move, ends, cut, next: 'clap' }, cut - 0.2, cut + 0.5), alone = film({ move: 'nod', ends, cut, next: 'clap' }, cut - 0.2, cut + 0.5);
    const off = Math.max(...on.flatMap((f, i) => [0, 1].map((who) => left(f, who).distanceTo(left(alone[i], who)))));
    assert.ok(off < 0.15, `${move}, then a clap: the left hand is ${off.toFixed(2)} m off the way it takes without the greeting`);
  }
});

test('#11299: two who hold hands stand side by side as the world has them, and stay so while they walk and when they stop', async () => {
  // (a held hand's last phase has no end of its own; they walk from 2.4 to 3.6 s and stand again)
  const fs = film({ move: 'hold_hand', ends: [0.6, 60], beside: { walk: [2.4, 3.6] } }, -0.5, 4.8, 30);
  for (const f of fs) assert.ok(Math.max(...f.turned) < 45, `at ${f.s.toFixed(2)} s one is turned by ${Math.max(...f.turned).toFixed(0)}°`);
  // (the one on the left holds with the right hand, the other with the left: palm on palm, half a hand from each centre)
  const inner = (f: Frame) => f.palms[0][1].distanceTo(f.palms[1][0]);
  for (const f of fs.filter((x) => x.s > 1.9)) assert.ok(inner(f) < 0.06, `at ${f.s.toFixed(2)} s the hands are ${inner(f).toFixed(2)} m apart`);
});

test('#11312: a fist is bumped with a closed hand, and it opens again without a jump', async () => {
  const ends = await phases('fist_bump'), fs = film({ move: 'fist_bump', ends }, -0.5, ends.at(-1)! + 0.5), rest = near(fs, -0.1);
  near(fs, ends[0]).held.forEach(({ bent, into, thumb }, who) => {
    assert.ok(bent > 130 && into > 0.005, `the middle finger is bent by ${bent.toFixed(0)}°, its tip ${(into * 100).toFixed(1)} cm to the palm's side`);
    assert.ok(thumb < 0.04, `the thumb is ${(thumb * 100).toFixed(1)} cm from the closed fingers`);
    assert.ok(Math.abs(near(fs, ends.at(-1)!).held[who].bent - rest.held[who].bent) < 15, 'open again at the end');
  });
  for (const who of [0, 1]) for (let i = 1; i < fs.length; i++) { const turn = Math.abs(fs[i].held[who].bent - fs[i - 1].held[who].bent); assert.ok(turn < 25, `${fs[i].s.toFixed(2)} s in, the finger turns by ${turn.toFixed(0)}° in one picture`); }
});
