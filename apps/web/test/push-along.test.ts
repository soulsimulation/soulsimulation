// #11213: whoever pushes a friend on a swing has their palm on the friend's back and goes along with it, as far as the arm goes: the
// world's records through the page's own bridge onto the real bodies and the thing as the page builds it. The same on a second thing that
// rocks, turned and somewhere else, for the page knows no swing.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { palm } from '../../../mars/viewer/app/engine-view/rig.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import { sampleTake } from '../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../tools/entry/look.mjs';
import { WorldEntityLayer } from '../src/WorldEntityLayer.ts';
import { hangRoles } from '../src/gen-mesh/hanging.ts';
import { buildKit, parseKitArgs } from '../src/gen-mesh/kit.mesh.ts';
import { MaterialLib } from '../src/gen-mesh/materials.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { bodyMove, carry, rideOf } from '../src/v2-engine/carried-body.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';

type V3 = [number, number, number];
const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, CELL = .02;
const turned = (yaw: number) => [Math.round(Math.cos(yaw / 2) * Q), 0, Math.round(Math.sin(yaw / 2) * Q), 0];
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot: turned(0), at: null };
const read = (f: string) => JSON.parse(readFileSync(new URL(`../../../content/${f}.json`, import.meta.url), 'utf8')), swings = read('kinds/play/swings'), hammock = read('kinds/rest/hammock');
const { start_up_us, slide_us, recovery_us } = read('moves/push_along').phases, ENDS = [start_up_us, start_up_us + slide_us, start_up_us + slide_us + recovery_us].map((us) => us / 1e6);
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
const LOOKS = { plain: { frame: 'fem', hair: 'bob', height: 1.7 }, small: { frame: 'fem', hair: 'short', height: 1.5 }, tall: { frame: 'masc', height: 1.95 } };

/** One in the thing's first place since long ago, one at its point `stand`, facing it, whose hand goes to its point `back` at `when` (s): what the page
 *  draws at `s`. `at`, `yaw`: where the thing stands. */
async function pushed(entry: any, sits: keyof typeof LOOKS, pushes: keyof typeof LOOKS, when: number, { stand, back, at = [0, 0, 0] as V3, yaw = 0, uses = 'right' }: { stand: string; back: string; at?: V3; yaw?: number; uses?: 'left' | 'right' }) {
  const b = new V2Bridge({ rulesVersion: 'push/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>(), us = (s: number) => T0 + Math.round(s * 1e6), kind = `${entry.kind}@1`, last = when + 6;
  const way = new THREE.Vector3(...entry.points[stand].at_mm as V3).applyAxisAngle(new THREE.Vector3(0, 1, 0), yaw).multiplyScalar(1000), body = (id: string, more: object) => ({ ...world, id, kind: 'souls:body@1', soul: `soul-${id}`, name: id, ...more });
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: kind, entry: new TextEncoder().encode(JSON.stringify(entry)) }, { ...world, id: 'w.5', kind, parent: 'w.0', origin: 'e_thing', pos: at.map((m) => m * 1e6), rot: turned(yaw) },
    body('b.7', { parent: 'w.5', slot: 1 }), body('b.8', { parent: 'w.0', pos: [way.x + at[0] * 1e6, 0, way.z + at[2] * 1e6].map(Math.round), rot: turned(yaw - Math.PI / 2) })], removed: [] } } as never);
  for (let n = 0; n < 2 * last; n++) {
    const now = us(when) >= T0 + n * PART && us(when) < T0 + (n + 1) * PART;
    b.receive({ t: 'part', p: { number: n, from: T0 + n * PART, to: T0 + (n + 1) * PART, removed: [], samples: [], nodes: [], moves: now ? [{ body: 'b.8', name: 'souls:push_along', target: 'w.5', contact: back, limbs: [`souls:hand-${uses}`], run: 'p', start: us(when), ends: ENDS.map((e) => us(when + e)) }] : [] } } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  const args = parseKitArgs({ shapes: shapeInMetres(entry.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const obj = buildKit(args.data, { materials: new MaterialLib(), tint: (_k, f) => f }); obj.position.set(...at); obj.rotation.y = yaw; obj.updateMatrixWorld(true); hangRoles(obj, 'e_thing');
  const v = () => new THREE.Vector3(), m = () => new THREE.Matrix4();
  const layer = Object.assign(Object.create(WorldEntityLayer.prototype) as object, { past: new Map(), carriers: new Map([['e_thing', null]]), drawn: new Map([['e_thing', { obj }]]), thingInv: m(), seatPoint: v(), invMove: m(), partRest: m(), partMove: m(), partBox: new THREE.Box3(), restPos: v(), restQuat: new THREE.Quaternion(), restEuler: new THREE.Euler(), restScale: v() }) as unknown as WorldEntityLayer;
  const list = [...got.values()], people = new TakePeople(list[0].take as unknown as Take), humans = people.humans as any, set = humans.setFrame.bind(humans), templates = await Promise.all([sits, pushes].map((k) => kit.template(LOOKS[k] as never)));
  people.setTemplates(templates as never); templates.forEach((t, i) => humans.bodyTemplates.set(['sits', 'pushes'][i], t)); humans.setFrame = (s: { id: string }[], ...rest: unknown[]) => set(s.map((p) => ({ ...p, bodyModel: /b_7/.test(p.id) ? 'sits' : 'pushes' })), ...rest);
  return { obj, draw: (s: number) => {
    const t = T0 + s * 1e6, tick = t / TICK_US, w = list.find((x) => x.fromTick <= tick && tick < x.toTick)!; people.setTake(w.take as unknown as Take); people.setWaterHistory(list.filter((x) => x.fromTick < w.fromTick).map((x) => x.take as unknown as Take));
    people.show((tick - w.fromTick) * TICK_US / 1e6, t / 1e6); const all = sampleTake(w.take as unknown as Take, (tick - w.fromTick) * TICK_US / 1e6).entities, ids = [...humans.views.keys()] as string[], sat = ids.find((id) => /b_7/.test(id))!, up = ids.find((id) => /b_8/.test(id))!;
    for (const [id, e] of Object.entries(all)) { const r = rideOf(e.state, e.p as V3, t), d = r && layer.drawnMoveAt(r.thing, r.at), h = d && people.bodyObject(id); if (h) carry(h, bodyMove(d, r, layer.drawnMoveOf(r.thing), 0)); }
    const skin = (id: string) => (humans.meshPoints(id, 1) as { p: V3 }[]).map((q) => q.p), arm = (side: number) => humans.views.get(up).arms.find((a: { side: number }) => a.side === side), of = (side: number) => palm(arm(side), new THREE.Vector3()) as THREE.Vector3, [free, hand] = uses === 'right' ? [of(1), of(-1)] : [of(-1), of(1)];
    return { way: arm(uses === 'right' ? -1 : 1).hand.getWorldQuaternion(new THREE.Quaternion()) as THREE.Quaternion, hand, free, sitter: () => skin(sat), pusher: () => skin(up) };
  } };
}

for (const uses of ['right', 'left'] as const) for (const [sits, pushes] of [['small', 'tall'], ['tall', 'small'], ['plain', 'plain']] as const) test(`${sits} on a swing, pushed by ${pushes} with the ${uses} hand: the palm is on the back while it comes and goes, never in it, and neither jumps nor turns over`, async () => {
  // two moments of the beat to begin at
  for (const when of [2, 3.4]) {
    const { draw } = await pushed(swings, sits, pushes, when, { stand: 'behind_1', back: 'back_1', uses }); let on = 0, deep = 0, went = [Infinity, -Infinity], was: THREE.Vector3 | null = null, jump = 0, faced: THREE.Quaternion | null = null, turns = 0;
    for (let s = when; s < when + ENDS[2]; s += 1 / 30) {
      const { hand, way, sitter, pusher } = draw(s), cell = (p: V3) => `${Math.round(p[0] / CELL)},${Math.round(p[1] / CELL)}`, back = new Map<string, number>(); for (const p of sitter()) back.set(cell(p), Math.min(back.get(cell(p)) ?? Infinity, p[2]));
      let gap = Infinity; for (const p of pusher()) gap = Math.min(gap, (back.get(cell(p)) ?? Infinity) - p[2]);
      deep = Math.max(deep, -gap); if (gap < .03) { on += 1 / 30; went = [Math.min(went[0], hand.z), Math.max(went[1], hand.z)]; }
      if (was) jump = Math.max(jump, hand.distanceTo(was)); was = hand.clone(); if (faced) turns = Math.max(turns, way.angleTo(faced)); faced = way;
    }
    const say = `${sits} by ${pushes}, ${uses}, from ${when} s: on the back ${on.toFixed(2)} s, going ${(went[1] - went[0]).toFixed(2)} m along, ${deep.toFixed(3)} m deep, ${jump.toFixed(2)} m and ${turns.toFixed(2)} rad from one picture to the next`; if (process.env.SHOW) console.log(say);
    assert.ok(turns < .9, say); assert.ok(on > .4, say); assert.ok(went[1] - went[0] > .05, say); assert.ok(deep < .02, say); assert.ok(jump < .23, say);
  }
});

test('who stood with folded arms, or a hand at the head, lets that be for the push: the other arm hangs, and neither jumps', async () => {
  // (moments of this body's idle turns: folded arms, a look around. The hand comes down from the head to the back in the 0.3 s the act gives it, and goes round with the body's turn, #11307: 25 cm in a picture)
  for (const [when, turn] of [[42, 'folded arms'], [5.5, 'a hand at the head']] as const) {
    const { draw } = await pushed(swings, 'plain', 'tall', when, { stand: 'behind_1', back: 'back_1' }), before = draw(when - .1); assert.ok(Math.max(before.free.y, before.hand.y) > 1.3, turn);
    let high = 0, jump = 0, was = before; for (let s = when; s < when + ENDS[2] + 1.5; s += 1 / 30) { const now = draw(s); jump = Math.max(jump, now.free.distanceTo(was.free), now.hand.distanceTo(was.hand)); was = now; if (s > when + .6 && s < when + ENDS[2]) high = Math.max(high, now.free.y); }
    const say = `${turn}: the other palm up to ${high.toFixed(2)} m, ${jump.toFixed(2)} m from one picture to the next`; if (process.env.SHOW) console.log(say); assert.ok(high < 1, say); assert.ok(jump < .26, say);
  }
});

test('and on a hammock that rocks, turned and somewhere else: the hand goes along with its edge', async () => {
  const edge: V3 = [0, .9, -.42], entry = { ...hammock, points: { ...hammock.points, behind: { role: 'stand', at_mm: [0, 0, -800] }, edge: { role: 'contact', at_mm: edge.map((m) => m * 1000) } } };
  const { obj, draw } = await pushed(entry, 'plain', 'small', 3, { stand: 'behind', back: 'edge', at: [4, 0, -3], yaw: 1.1 }), hung = obj.children.find((o) => o.userData.role === 'hang')!, rest = hung.matrixWorld.clone(); let most = 0, off = 0; const angles: number[] = [];
  // where the drawn cloth has that edge, which the entry gives at the end of its way on that side
  const frames = Array.from({ length: Math.round((ENDS[1] - ENDS[0]) * 30) }, (_, i) => { const { hand } = draw(3 + ENDS[0] + i / 30); obj.updateMatrixWorld(true); angles.push(hung.rotation.x); return { hand: hand.clone(), moved: hung.matrixWorld.clone().multiply(rest.clone().invert()) }; });
  const end = angles.reduce((a, x) => Math.abs(x) > Math.abs(a) ? x : a, 0), pivot = new THREE.Vector3(0, 1.5, 0), still = [1, -1].map((k) => new THREE.Vector3(...edge).sub(pivot).applyAxisAngle(new THREE.Vector3(1, 0, 0), k * .09).add(pivot)).sort((a, b) => Math.abs(b.z) - Math.abs(a.z)).at(-1)!;
  const at = still.applyMatrix4(obj.matrixWorld); for (const f of frames) { off = Math.max(off, f.hand.distanceTo(at.clone().applyMatrix4(f.moved))); most = Math.max(most, f.hand.distanceTo(frames[0].hand)); }
  if (process.env.SHOW) console.log(`hammock: ${off.toFixed(3)} m beside the edge, goes ${most.toFixed(2)} m, turns ${end.toFixed(3)} rad`);
  assert.ok(Math.abs(end) > .07, 'it rocks'); assert.ok(most > .05, `the hand goes ${most} m`); assert.ok(off < .02, `it is ${off} m beside the edge`);
});
