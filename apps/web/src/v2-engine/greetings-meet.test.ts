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
import { HumanoidKit } from '../humanoid/compose.ts';
import { appearanceFromSeed } from '../humanoid/look-seeded.ts';
import { BODIES } from '../humanoid/look.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { type HumanViews, hugReady, lapReady, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { templateFromGltf } from '../../../../mars/viewer/app/engine-view/people.ts';
import { type Hugger, hugOf as hugPose } from '../../../../mars/viewer/app/engine-view/hug-pose.ts';
import type { Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { RecordedGaitContinuity } from '../../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { TakePeople } from '../../../../mars/viewer/app/engine-view/take-replay.ts';

await seededLooksReady();
await hugReady();
await lapReady();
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

/** Dressed bodies of the page's own kit, by a seed: 0, 1 and 7 wear a backpack, 5 none; 18 is the tallest of the first two dozen (1.99 m)
 *  and 14 the smallest (1.55 m). */
const kit = new HumanoidKit(new GLTFLoader(), 'humanoid/', async (url: string) => { const b = await readFile(new URL(url, new URL('../../../../mars/viewer/public/modular/', import.meta.url))); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
const dressed = new Map(await Promise.all([1, 7, 18, 14, 0, 5].map(async (n) => [`dressed-${n}`, await kit.template(appearanceFromSeed(n * 7919 + 3) as never)] as const)));
/** 30 and 31: a small Soul and a tall, broad one with a big backpack, as they hugged in a running world. */
const both = { preset: 'none', shoes: 'sneakers', hat: 'none', bag: 'backpack', pattern: 'plain', sleeves: 'auto', hem: 'auto', legs: 'auto', feet: 'shoes', legFit: 'regular', skirt: 'none', overshirt: 'none', facialHair: 'none', beardLength: 0.35, hairTone: 'solid', scarf: 'none', gloves: 'none', mask: 'none', jewellery: 'none', accessory: '#a03a3a', walkSpeed: 1.35 };
for (const [n, look] of [[30, { frame: 'fem', face: 'woman-formal', hair: 'pixie', top: 'shirt', bottom: 'woman-adventurer', glasses: 'none', bottomPattern: 'plain', shoulders: 0.93, chest: 1.05, hips: 1.07, weight: 0.9, faceWidth: 1.05, faceLength: 1.01, jaw: 1, beard: '#4f3320', hairTexture: 'curly', hair2: '#4f3320', headSize: 1, height: 1.6, build: 1.01, skin: '#f3d4bc', hair1: '#4f3320', brows: '#3f291a', eyes: '#3f5f7a', top1: '#f0eee6', top2: '#784f75', bottom1: '#333f47', shoes1: '#2d3a52', soles: '#6b5a48', accent: '#af8749', gear: '#5b3c8c' }], [31, { frame: 'masc', face: 'open', hair: 'short', top: 'tank', bottom: 'slacks', glasses: 'round', bottomPattern: 'floral', shoulders: 1.05, chest: 1.08, hips: 1.06, weight: 1.38, faceWidth: 0.98, faceLength: 0.96, jaw: 1.01, beard: '#ddc28e', hairTexture: 'straight', hair2: '#ddc28e', headSize: 1.015, height: 1.9, build: 0.99, skin: '#b97750', hair1: '#ddc28e', brows: '#b19b72', eyes: '#5a6670', top1: '#4b6b8a', top2: '#f0eee6', bottom1: '#4b433b', shoes1: '#f0eee6', soles: '#242424', accent: '#c5a154', gear: '#7d5a3a' }]] as const) dressed.set(`dressed-${n}`, await kit.template({ ...both, ...look } as never));
/** `p` drawn with the body `look`, and so is all that it went over from. */
function wearing<T extends object>(p: T, look: string): T {
  const o = { ...p, bodyModel: look } as Record<string, any>;
  for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) if (o[k]) o[k] = { ...o[k], ...(o[k].sample ? { sample: wearing(o[k].sample, look) } : {}), ...(o[k].history ? { history: o[k].history.map((h: { sample: object }) => ({ ...h, sample: wearing(h.sample, look) })) } : {}) };
  return o as T;
}

/** Turned about the upright by `deg`: 90 faces along +z. */
const facing = (deg: number) => { const a = deg * Math.PI / 360; return [Math.round(Math.cos(a) * Q), 0, Math.round(-Math.sin(a) * Q), 0]; };
/** Two bodies .55 m apart and face to face, as the library's kinds have them, one of them seated or not; each does the same to the other. */
type Greeting = { move: string; ends: number[]; /** the act is over sooner than its record planned, s */ cut?: number; /** what both do from the moment it ends */ next?: string; seated?: true; /** how far to the left of the seated one the other stands, degrees */ aside?: number; /** what both do until it begins, s before it, and for how long */ first?: { move: string; hand: string; s: number }; /** the two bodies */ dressed?: [number, number]; /** how far apart they are, m */ gap?: number;
  /** both sit in something that goes this far a second across the line between them, m */ rides?: number;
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
function film(g: Greeting, from: number, to: number, fps = 60, look?: (humans: HumanViews, who: string[], s: number) => void): Frame[] {
  const b = new V2Bridge({ rulesVersion: 'greetings-meet/1' }), ids = ['b.7', 'b.8'], mm = (m: number) => Math.round(m * 1e6);
  const node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos, slot: null as number | null, rot: [Q, 0, 0, 0], at: null, ...extra });
  const legacy = (name: string) => [{ family: 'humanoid', model: name, params: {} }];
  b.looks(ids.map((_, i) => ({ hash: `a${i}`.repeat(32), size: 'standard', legacy: legacy(['casual', 'woman'][i]), resources: [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]] })) as never);
  const aboard = g.rides !== undefined, seat = (i: number) => ({ admits: 'body', posture: 'sit', at_mm: [0, 460, i * 550], yaw_mdeg: i ? 180_000 : 0 });
  if (aboard) b.courseAt = (_f, t) => [BigInt(Math.round((Number(t) - AT) * g.rides!)), 0n, 0n, BigInt(g.rides! * 1e6), 0n, 0n];
  b.receive({ t: 'snapshot', s: { removed: [], nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family }), ...(!aboard ? [] : [node('k.3', null, 'souls:kind@1', [0, 0, 0], { defines: RIDE, entry: enc({ owner: 'thing', slots: { one: seat(0), other: seat(1) } }) }),
      node('r.1', 'w.0', RIDE, [0, 0, 0], { course: new Uint8Array([1]), slots: [0, 1].map((i) => [i + 1, ...seat(i).at_mm, seat(i).yaw_mdeg, 1]) })]),
    node('k.2', null, 'souls:kind@1', [0, 0, 0], { defines: SEAT, entry: enc({ owner: 'thing', slots: { seat: { admits: 'body', posture: 'sit', at_mm: [0, 460, 0], yaw_mdeg: 0 } } }) }),
    ...(g.seated ? [node('t.1', 'w.0', SEAT, [0, 0, mm(g.gap ?? 0.55)], { rot: facing(180 + (g.aside ?? 0)) })] : []), // (a place with yaw 0 looks along +z)
    ...ids.map((id, i) => aboard ? node(id, 'r.1', BODY, [0, 0, 0], { body: `a${i}`.repeat(32), soul: `soul-${id}`, slot: i + 1, at: T0 }) : node(id, i && g.seated ? 't.1' : 'w.0', BODY, i && g.seated ? [0, 0, 0] : [0, 0, mm(i * (g.gap ?? (g.beside ? 0.58 : 0.55)))], { body: `a${i}`.repeat(32), soul: `soul-${id}`, ...(i && g.seated ? { slot: 1, at: T0 } : { rot: facing(g.beside ? 0 : i ? -90 : 90) }) }))] } } as never);
  const end = g.cut ?? g.ends.at(-1)!;
  const moves = ids.flatMap((id, i) => [...(g.first ? [{ body: id, name: `souls:${g.first.move}`, start: AT - g.first.s * S, ends: [AT - g.first.s * S + 0.4 * S, AT + 0.4 * S, AT + 0.8 * S], target: ids[1 - i], run: `m0-${i}`, limbs: [`souls:hand-${g.first.hand}`] }] : []), { body: id, name: `souls:${g.move}`, start: AT, ends: g.ends.map((e) => AT + e * S), target: ids[1 - i], run: `m1-${i}`, limbs: ['souls:hand-right'] },
    ...(g.next ? [{ body: id, name: `souls:${g.next}`, start: AT + end * S, ends: [AT + (end + 1) * S, AT + (end + 2) * S], target: null, run: `m2-${i}` }] : [])]);
  const over = [...(g.first ? ids.map((id, i) => ({ body: id, at: AT, run: `m0-${i}` })) : []), ...(g.cut === undefined ? [] : ids.map((id, i) => ({ body: id, at: AT + g.cut! * S, run: `m1-${i}` })))];
  const [off, stop] = (g.beside?.walk ?? [0, 0]).map((w) => AT + w * S), gone = (at: number) => mm(1.2 * (Math.min(Math.max(at, off), stop) - off) / S);
  for (let n = 0; n < 24; n++) {
    const start = T0 + n * PART, here = (at: number) => at >= start && at < start + PART;
    b.receive({ t: 'part', p: { number: n, from: start, to: start + PART, removed: [], samples: !g.beside ? [] : Array.from({ length: 10 }, (_, k) => start + (k + 1) * 50_000).filter((at) => at > off && at <= stop).flatMap((at) => ids.map((id, i) => [id, 'w.0', null, at, gone(at), 0, mm(i * 0.58)])), moves: moves.filter((m) => here(m.start)), runEnds: over.filter((e) => here(e.at)), nodes: [], carryChanges: [] } } as never);
  }
  const chunks = (b.view.takes.chunks as unknown as { take: Take }[]).slice().sort((x, y) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity();
  const takes = chunks.map((c) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) })), out: Frame[] = [];
  const people = new TakePeople(takes[0].take as never, {} as never);
  people.setTemplates([templates.get('casual')!]); people.setBodyTemplates(new Map([...templates, ...dressed]));
  if (g.dressed) {
    const humans = (people as unknown as { humans: HumanViews }).humans, setFrame = humans.setFrame.bind(humans);
    humans.setFrame = ((all: { id: string }[], ...more: unknown[]) => (setFrame as (...a: unknown[]) => void)(all.map((p) => wearing(p, `dressed-${g.dressed![/8$/.test(p.id) ? 1 : 0]}`)), ...more)) as never;
  }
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
      look?.(humans, who, s);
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

test('#11382: so does one who sits, whichever side the other stands on: the arm goes back the way it came', async (t) => {
  for (const move of Object.keys(MET)) for (const aside of [0, 90, -90]) for (const [what, next] of [['nothing', undefined], ['a nod', 'nod']] as const) await t.test(`${move}, ${aside}° to the left, cut as the hands are together, then ${what}`, async () => {
    const ends = await phases(move), cut = ends[0] + 0.05, far = furthest(film({ move, ends, cut, next, seated: true, aside, gap: 0.69 }, cut - 0.2, cut + 0.8));
    assert.ok(far.m < 0.15, `a hand goes ${far.m.toFixed(2)} m in one picture, ${(far.s - cut).toFixed(2)} s after the cut`);
  });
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

/** The trunk of somebody as it is drawn, with what they wear on it: its faces, in the world. */
const TRUNK = /hips|spine|abdomen|chest|torso|shoulder|pack/i;
function trunkOf(humans: HumanViews, id: string, of = TRUNK): THREE.Triangle[] {
  const out: THREE.Triangle[] = [];
  const body = humans.bodyObject(id)!; body.updateMatrixWorld(true);
  body.traverse((o) => {
    const m = o as THREE.SkinnedMesh, { position: p, skinIndex: si, skinWeight: sw } = m.isSkinnedMesh ? m.geometry.attributes : ({} as THREE.SkinnedMesh['geometry']['attributes']), index = m.geometry?.index;
    if (!m.isSkinnedMesh || !m.visible || !si) return;
    m.skeleton.update();
    const at = Array.from({ length: p.count }, (_, i) => {
      let k = 0; for (let j = 1; j < 4; j++) if (sw.getComponent(i, j) > sw.getComponent(i, k)) k = j;
      return of.test(m.skeleton.bones[si.getComponent(i, k)].name) ? m.applyBoneTransform(i, new THREE.Vector3().fromBufferAttribute(p, i)).applyMatrix4(m.matrixWorld) : null;
    });
    for (let i = 0; i < (index?.count ?? p.count); i += 3) { const [a, b, c] = [0, 1, 2].map((k) => at[index ? index.getX(i + k) : i + k]); if (a && b && c) out.push(new THREE.Triangle(a, b, c)); }
  });
  return out;
}
/** How far a point is off a body's faces, m; negative on the inside: there the faces, seen from it, stand all round it (clothes and
 *  packs are open at their hems, so the nearest face alone doesn't tell). */
function off(p: THREE.Vector3, faces: readonly THREE.Triangle[]): number {
  const q = new THREE.Vector3(), a = new THREE.Vector3(), b = new THREE.Vector3(), c = new THREE.Vector3(), n = new THREE.Vector3(); let least = Infinity, round = 0;
  for (const f of faces) {
    least = Math.min(least, f.closestPointToPoint(p, q).distanceTo(p));
    const [x, y, z] = [a.subVectors(f.a, p).length(), b.subVectors(f.b, p).length(), c.subVectors(f.c, p).length()];
    round += Math.atan2(a.dot(n.crossVectors(b, c)), x * y * z + a.dot(b) * z + a.dot(c) * y + b.dot(c) * x) / (2 * Math.PI);
  }
  return round > 0.5 ? -least : least;
}

/** How near two lines come to each other, m, to half a centimetre. */
function nearest([a, b]: Line, [c, d]: Line): number {
  const on = new THREE.Line3(c, d), q = new THREE.Vector3(); let least = Infinity;
  for (let i = 0; i <= 24; i++) { const p = a.clone().lerp(b, i / 24); least = Math.min(least, on.closestPointToPoint(p, true, q).distanceTo(p)); }
  return least;
}
type Line = [THREE.Vector3, THREE.Vector3];

test('#11292: two who hug are close, each hand lies on the other and no arm goes through an arm, whatever they measure and wear on their backs', async (t) => {
  const ends = await phases('hug');
  for (const [pair, what, close] of [[[1, 7], 'two with backpacks', 0.1], [[0, 5], 'one with a backpack and one without', 0.1], [[18, 14], 'the tallest and the smallest', 0.2], [[30, 31], 'a small one and a broad one with a big backpack', 0.2]] as const) await t.test(what, () => {
    let seen = 0;
    const fs = film({ move: 'hug', ends, dressed: [...pair] }, -0.5, ends.at(-1)! + 0.5, 60, (humans, who, s) => {
      if (Math.abs(s - (ends[0] + ends[1]) / 2) > 1 / 120 || seen++) return;
      const trunks = who.map((id) => trunkOf(humans, id)), bones = humans.bones(), views = (humans as unknown as { views: Map<string, { arms: Arm[] }> }).views, at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
      const between = Math.min(...trunks[0].flatMap((f) => [f.a, f.b, f.c]).map((p) => Math.abs(off(p, trunks[1]))));
      assert.ok(between < close, `there are ${between.toFixed(2)} m between the two`);
      const heads = who.map((id) => at(humans.bodyObject(id)!.getObjectByName('Head')!));
      assert.ok(heads[0].distanceTo(heads[1]) > 0.16, `their heads are ${heads[0].distanceTo(heads[1]).toFixed(2)} m apart`);
      who.forEach((id, i) => views.get(id)!.arms.forEach((arm, k) => {
        const { side, palm } = bones[id].arms[k], from = off(new THREE.Vector3(...palm as [number, number, number]), trunks[1 - i]);
        assert.ok(from > -0.02 && from < 0.045, `${i ? 'the second' : 'the first'} one's ${side} palm is ${from.toFixed(3)} m off the other`);
        // no arm goes through a neck
        for (const [a, b] of [[arm.upper, arm.lower], [arm.lower, arm.hand]]) assert.ok(new THREE.Line3(at(a), at(b)).closestPointToPoint(heads[1 - i], true, new THREE.Vector3()).distanceTo(heads[1 - i]) > 0.08, `the ${side} arm goes through the other's neck`);
        // the fingers lie on the other too, all four to their ends, and round a corner they don't go through it
        for (const f of [2, 6, 10, 14]) { const joint = off(at(arm.fingers[f]), trunks[1 - i]); assert.ok(joint > -0.035, `${i ? 'the second' : 'the first'} one's ${side} hand goes ${(-joint).toFixed(3)} m into the other`); }
        for (const f of [3, 7, 11, 15]) { const tip = off(at(arm.fingers[f]), trunks[1 - i]); assert.ok(tip > -0.035 && tip < 0.08, `${i ? 'the second' : 'the first'} one's ${side} hand has a finger tip ${tip.toFixed(3)} m off the other`); }
      }));
      // upper arm, forearm and hand of each arm: an arm goes over the other's or under it, and one's two hands lie side by side
      const lines = who.map((id) => views.get(id)!.arms.map((a) => [[at(a.upper), at(a.lower)], [at(a.lower), at(a.hand)], [at(a.hand), at(a.fingers[7])]] as Line[]));
      for (const a of lines[0].flat()) for (const b of lines[1].flat()) assert.ok(nearest(a, b) > 0.07, `an arm goes through the other's: ${nearest(a, b).toFixed(3)} m between their middles`);
      for (const [one, other] of lines) for (const a of one.slice(1)) for (const b of other.slice(1)) assert.ok(nearest(a, b) > 0.04, `one's own hands are ${nearest(a, b).toFixed(3)} m apart`);
    });
    assert.equal(seen, 1); const far = furthest(fs);
    assert.ok(far.m < 0.09, `a hand goes ${far.m.toFixed(2)} m in one picture, ${far.s.toFixed(2)} s in`);
  });
});

test('#11292: a hug is reckoned anew while they hold each other, not while they walk apart; without a front to lean against nobody leans', async () => {
  const ends = await phases('hug'), kept: { s: number; hows: number }[] = []; let leans: number[] | undefined;
  type Held = { cur: { p: number[] }; dims: Hugger };
  film({ move: 'hug', ends, dressed: [1, 7] }, -0.2, ends.at(-1)! + 0.3, 60, (humans, who, s) => {
    const { views, hugOf: how } = humans as unknown as { views: Map<string, Held>; hugOf(v: Held): object | undefined }, [one, other] = who.map((id) => views.get(id)!), z = other.cur.p[2];
    const hows = new Set([0, 0.05, 0.1, 0.15].map((m) => { other.cur.p[2] = z + m; const h = how.call(humans, one); other.cur.p[2] = z; return h; }));
    if (!hows.has(undefined)) kept.push({ s, hows: hows.size });
    const bare = { ...other.dims, trunk: { ...other.dims.trunk, cuts: [] } }; leans ??= [hugPose(one.dims, bare, 0.55).lean, hugPose(bare, one.dims, 0.55).lean, hugPose(one.dims, other.dims, 0.55).lean];
  });
  const [during, after] = [kept.filter((k) => k.s > ends[0] && k.s < ends[1]), kept.filter((k) => k.s > ends.at(-1)! + 0.02)];
  assert.ok(during.length > 9 && during.every((k) => k.hows === 4), 'they hold each other as far apart as they are');
  assert.ok(after.length > 5 && after.every((k) => k.hows === 1), `${after.length} pictures after it: ${Math.max(...after.map((k) => k.hows))} reckonings in one`);
  assert.deepEqual(leans!.slice(0, 2).map(Math.abs), [0, 0]); assert.ok(Math.abs(leans![2]) > 0.01);
});

test('#11292: a hug out of a wave, and one cut short, goes over without a jump', async (t) => {
  const ends = await phases('hug');
  for (const pair of [[1, 7], [18, 14]] as [number, number][]) for (const [what, g] of [['out of a wave', { first: { move: 'wave', hand: 'right', s: 1 } }], ['cut short', { cut: ends[0] + 0.1 }]] as const) await t.test(`${pair.join(' and ')}, ${what}`, () => {
    const far = furthest(film({ move: 'hug', ends, dressed: pair, ...g }, -1.2, (('cut' in g ? g.cut : undefined) ?? ends[0]) + 0.8));
    assert.ok(far.m < 0.13, `a hand goes ${far.m.toFixed(2)} m in one picture, ${far.s.toFixed(2)} s in`);
  });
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

/** The way the legs, the trunk and the head of the one who sits point, degrees to the left of the partner. */
type Ways = { s: number; legs: number; trunk: number; head: number };
function waysOf(g: Greeting, from: number, to: number): { fs: Frame[]; ways: Ways[] } {
  const ways: Ways[] = [], deg = (a: number) => Math.atan2(Math.sin(a), Math.cos(a)) * 180 / Math.PI;
  const fs = film(g, from, to, 60, (humans, who, s) => {
    const v = (humans as unknown as { views: Map<string, { arms: Arm[]; legs: { upper: THREE.Object3D }[]; spine: { head: THREE.Object3D } }> }).views.get(who[1])!, at = (o: THREE.Object3D) => o.getWorldPosition(new THREE.Vector3());
    const across = (pair: { upper: THREE.Object3D }[]) => { const [a, b] = pair.map((x) => at(x.upper)), d = b.sub(a); return deg(Math.atan2(d.x, d.z)); };
    const q = v.spine.head.getWorldQuaternion(new THREE.Quaternion()), to = new THREE.Vector3(1, 0, 0).applyQuaternion(q);
    ways.push({ s, legs: across(v.legs), trunk: across(v.arms), head: deg(Math.atan2(-to.z, to.x)) });
  });
  return { fs, ways };
}
const TURN = (a: number, b: number) => { const d = (b - a) * Math.PI / 180; return Math.atan2(Math.sin(d), Math.cos(d)) * 180 / Math.PI; };

test('#11302: who sits and aims an act at somebody beside them turns the trunk and the head to them, not the seat, and back', async (t) => {
  for (const move of ['wave', 'nod', 'bow', 'cheer']) {
    const ends = [1.2, 2.4], at = (ways: Ways[], s: number) => ways.reduce((a, b) => Math.abs(b.s - s) < Math.abs(a.s - s) ? b : a), ahead = at(waysOf({ move, ends, seated: true }, -0.5, 1.3).ways, 1.2);
    for (const aside of [90, -90]) await t.test(`${move}, ${aside}° to the left`, () => {
      const { ways } = waysOf({ move, ends, seated: true, aside }, -0.5, 4.8), then = at(ways, 1.2), last = ways.at(-1)!, before = ways[0];
      for (const w of ways) assert.ok(Math.abs(TURN(ahead.legs - aside, w.legs)) < 5, `${w.s.toFixed(2)} s in, the legs are ${TURN(ahead.legs - aside, w.legs).toFixed(0)}° off the seat`);
      for (const part of ['trunk', 'head'] as const) for (let i = 1; i < ways.length; i++) assert.ok(Math.abs(TURN(ways[i - 1][part], ways[i][part])) < 12, `${ways[i].s.toFixed(2)} s in, the ${part} turns by ${TURN(ways[i - 1][part], ways[i][part]).toFixed(0)}° in one picture`);
      assert.ok(Math.abs(TURN(ahead.head, then.head)) < 12, `the head is ${TURN(ahead.head, then.head).toFixed(0)}° off the one they mean`);
      assert.ok(TURN(ahead.trunk - aside, then.trunk) * Math.sign(aside) > 25, `the trunk has turned by ${TURN(ahead.trunk - aside, then.trunk).toFixed(0)}°`);
      assert.ok(Math.abs(TURN(before.trunk, last.trunk)) < 5, `afterwards the trunk is ${TURN(before.trunk, last.trunk).toFixed(0)}° off where it was`);
    });
  }
});

test('#11302: who sits is greeted from the side: the seat and the legs stay, the trunk and the head turn, and the hands meet', async (t) => {
  for (const move of Object.keys(MET)) {
    // straight on: the partner is where the seat looks
    const ends = await phases(move), at = (ways: Ways[], s: number) => ways.reduce((a, b) => Math.abs(b.s - s) < Math.abs(a.s - s) ? b : a), ahead = at(waysOf({ move, ends, seated: true }, -1, ends[0] + 0.1).ways, ends[0]);
    for (const aside of [45, 90, 120, 170, -45, -90, -120, -170]) await t.test(`${move}, ${aside}° to the left`, () => {
      const { fs, ways } = waysOf({ move, ends, seated: true, aside }, -1, ends.at(-1)! + 0.8), met = at(ways, ends[0]);
      for (const w of ways) assert.ok(Math.abs(TURN(ahead.legs - aside, w.legs)) < 5, `${w.s.toFixed(2)} s in, the legs are ${TURN(ahead.legs - aside, w.legs).toFixed(0)}° off the seat`);
      for (const part of ['trunk', 'head'] as const) for (let i = 1; i < ways.length; i++) assert.ok(Math.abs(TURN(ways[i - 1][part], ways[i][part])) < 12, `${ways[i].s.toFixed(2)} s in, the ${part} turns by ${TURN(ways[i - 1][part], ways[i][part]).toFixed(0)}° in one picture`);
      assert.ok(Math.abs(TURN(ahead.head, met.head)) < Math.max(5, Math.abs(aside) - 85), `the head is ${TURN(ahead.head, met.head).toFixed(0)}° off the partner`);
      assert.ok(TURN(ahead.trunk - aside, met.trunk) * Math.sign(aside) > 25, `the trunk has turned by ${TURN(ahead.trunk - aside, met.trunk).toFixed(0)}°`);
      // (one who is behind them: no hand goes round there, it stops where the arm does)
      const gap = apart(near(fs, ends[0])); assert.ok(gap < (Math.abs(aside) > 100 ? 0.4 : MET[move] + 0.04), `the palms are ${(gap * 100).toFixed(0)} cm from each other`);
      const far = furthest(fs); assert.ok(far.m < 0.13, `a hand goes ${far.m.toFixed(2)} m in one picture, ${far.s.toFixed(2)} s in`);
    });
  }
});

test('#11350: who greets from a seat takes the arm round their own trunk, on whichever side the other one stands', async (t) => {
  // .69 m: where the world has somebody stand who greets one on a chair
  for (const move of Object.keys(MET)) for (const [dressed, what] of [[undefined, 'two as they come'], [[14, 18], 'the tallest on the seat'], [[18, 14], 'the smallest on the seat']] as const) for (const aside of [45, 90, -45, -90]) await t.test(`${move}, ${what}, ${aside}° to the left`, async () => {
    const ends = await phases(move); let deepest = Infinity, when = 0, n = 0, last: THREE.Vector3 | undefined, jump = 0;
    film({ move, ends, seated: true, aside, gap: 0.69, ...(dressed ? { dressed: [...dressed] as [number, number] } : {}) }, 0, ends.at(-1)!, 60, (humans, who, s) => {
      const arm = (humans as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(who[1])!.arms[humans.bones()[who[1]].arms.findIndex((a) => a.side === 'right')];
      const [upper, elbow, wrist] = [arm.upper, arm.lower, arm.hand].map((o) => o.getWorldPosition(new THREE.Vector3())); jump = Math.max(jump, last?.distanceTo(elbow) ?? 0); last = elbow;
      if (n++ % 6) return; const trunk = trunkOf(humans, who[1]);
      for (const p of [upper.clone().lerp(elbow, 0.75), elbow, elbow.clone().lerp(wrist, 0.33), elbow.clone().lerp(wrist, 0.66), wrist]) { const d = off(p, trunk); if (d < deepest) { deepest = d; when = s; } }
    });
    assert.ok(deepest > -0.03, `${when.toFixed(2)} s in, the arm is ${(-deepest * 100).toFixed(1)} cm inside the trunk`);
    assert.ok(jump < 0.16, `the elbow goes ${(jump * 100).toFixed(0)} cm in one picture`);
  });
});

test('#11350: the hand that greets from a seat sets out from the lap and comes back there, never through or under the thigh', async (t) => {
  for (const move of Object.keys(MET)) for (const [dressed, what] of [[undefined, 'two as they come'], [[14, 18], 'the tallest on the seat'], [[18, 14], 'the smallest on the seat']] as const) for (const aside of [0, 90, -90]) await t.test(`${move}, ${what}, ${aside}° to the left`, async () => {
    const ends = await phases(move), low: { s: number; y: number }[] = [];
    film({ move, ends, seated: true, aside, gap: 0.69, ...(dressed ? { dressed: [...dressed] as [number, number] } : {}) }, -0.3, ends.at(-1)! + 0.7, 30, (humans, who, s) => {
      const arm = (humans as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(who[1])!.arms[humans.bones()[who[1]].arms.findIndex((a) => a.side === 'right')];
      low.push({ s, y: Math.min(...[arm.hand, arm.fingers[5], arm.fingers[7]].map((o) => o.getWorldPosition(new THREE.Vector3()).y)) });
    });
    const worst = low.reduce((a, b) => b.y < a.y ? b : a), under = low[0].y - worst.y;
    assert.ok(under < 0.03, `${worst.s.toFixed(2)} s in, the hand is ${(under * 100).toFixed(0)} cm lower than in the lap`);
  });
});

/** A slim small body, a heavy one and a tall one, dressed alike. */
const SIZES = { small: { height: 1.5, ...BODIES.slim }, heavy: { height: 1.7, ...BODIES.heavy }, tall: { height: 2, ...BODIES.average } };
test('#11395, #11419: a hand that rests in the lap lies on the thigh with its palm and every finger, whatever body it is, and none hangs in the hip of one who stands', async (t) => {
  for (const [n, [size, shape]] of Object.entries(SIZES).entries()) for (const [f, frame] of (['masc', 'fem'] as const).entries()) {
    const id = 100 + 2 * n + f, masc = frame === 'masc';
    dressed.set(`dressed-${id}`, await kit.template({ ...appearanceFromSeed(5 * 7919 + 3), ...both, frame, face: masc ? 'open' : 'soft', hair: 'short', top: masc ? 'shirt' : 'tank', bottom: masc ? 'jeans' : 'slacks', bag: 'none', ...shape } as never));
    for (const seated of [true, false]) await t.test(`${frame}, ${size}, ${seated ? 'seated' : 'standing'}`, () => {
      let least = Infinity; const skin: Record<string, [number, number]> = {};
      film({ move: 'handshake', ends: [1, 2], ...(seated ? { seated: true as const } : {}), gap: 0.9, dressed: [id, id] }, -2, -1.4, 5, (humans, who, s) => {
        if (s < -1.7) return;
        const legs = trunkOf(humans, who[1], /leg|hips/i), arms = (humans as unknown as { views: Map<string, { arms: Arm[] }> }).views.get(who[1])!.arms;
        for (const a of arms) for (const o of [a.hand, a.fingers[5], a.fingers[7]]) least = Math.min(least, off(o.getWorldPosition(new THREE.Vector3()), legs));
        // #11419: how far the skin of the palm, of each finger's end and of the thumb is off the cloth where it is nearest
        if (seated) for (const side of ['L', 'R']) for (const part of ['(Index|Middle|Ring|Pinky)1', 'Index[34]', 'Middle[34]', 'Ring[34]', 'Pinky[34]', 'Thumb[23]']) {
          const near = Math.min(...trunkOf(humans, who[1], new RegExp(`^${part}${side}`)).flatMap((x) => [x.a, x.b, x.c]).map((p) => off(p, legs))), was = skin[part + side] ??= [near, near];
          was[0] = Math.min(was[0], near); was[1] = Math.max(was[1], near);
        }
      });
      assert.ok(least > -0.005, `a hand is ${(-least * 100).toFixed(1)} cm inside the leg`);
      const far = Object.entries(skin).filter(([, [lo, hi]]) => !(lo > -0.015 && hi < 0.015)).map(([part, d]) => `${part} ${d.map((x) => (x * 100).toFixed(1)).join(' to ')} cm`);
      assert.ok(!seated || Object.keys(skin).length === 12 && !far.length, `a hand does not lie on the cloth: ${far.join(', ')}`);
    });
  }
});
