// #11264: whoever lies in a hammock lies on its cloth, not in it: a plain body, one with a backpack on, a small and a tall one, and none
// of them passes through cloth or ropes on the way in or out. The world's records through the page's own bridge and body onto the real
// bodies, against the hammock as the page builds it.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import type { HumanViews, SampledHuman } from '../../../mars/viewer/app/engine-view/humans.ts';
import { packOf, type PackRest } from '../../../mars/viewer/app/engine-view/pack.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../tools/entry/look.mjs';
import { buildKit, parseKitArgs } from '../src/gen-mesh/kit.mesh.ts';
import { hangRoles } from '../src/gen-mesh/hanging.ts';
import { MaterialLib } from '../src/gen-mesh/materials.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, rot = [Q, 0, 0, 0], CELL = .02, TOUCH = .01, IN = 2, UP = 8, LAST = 12;
const world = { id: 'w.0', kind: 'souls:place@1', parent: null, slot: null, pos: [0, 0, 0], rot, at: null };
const entry = (name: string) => JSON.parse(readFileSync(new URL(`../../../content/kinds/rest/${name}.json`, import.meta.url), 'utf8')), hammock = entry('hammock');
const files = process.env.HUMANOID_DIR ? new URL(`file://${process.env.HUMANOID_DIR}/`) : new URL('../../../mars/viewer/public/modular/humanoid/', import.meta.url);
const kit = new HumanoidKit(new GLTFLoader(), '/', async (url) => { const b = readFileSync(new URL(url.slice(1), files)); return b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength) as ArrayBuffer; });
const LOOKS = { plain: { frame: 'fem', hair: 'bob', height: 1.7 }, 'with a backpack': { frame: 'fem', hair: 'bob', height: 1.7, bag: 'backpack' }, 'with a satchel': { frame: 'fem', hair: 'bob', height: 1.7, bag: 'satchel' }, small: { frame: 'fem', hair: 'short', height: 1.5 }, tall: { frame: 'masc', height: 2 } };

/** What hangs in the hammock, as built and at rest: per 2 cm of ground, the heights at which it is drawn there, lowest first. */
function cloth() {
  const args = parseKitArgs({ shapes: shapeInMetres(hammock.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const obj = buildKit(args.data, { materials: new MaterialLib(), tint: (_k, f) => f }); obj.updateMatrixWorld(true); hangRoles(obj, 'e_thing');
  const hung = obj.children.find((o) => o.userData.role === 'hang')!; assert.ok(hung);
  const ray = new THREE.Raycaster(), cells = new Map<string, number[]>(); hung.traverse((o) => { const m = (o as THREE.Mesh).material as THREE.Material | undefined; if (m) m.side = THREE.DoubleSide; });
  for (let x = -85; x <= 85; x++) for (let z = -30; z <= 30; z++) {
    ray.set(new THREE.Vector3(x * CELL + 1e-4, 3, z * CELL + 1e-4), new THREE.Vector3(0, -1, 0)); const ys = ray.intersectObject(hung, true).map((h) => h.point.y).sort((a, b) => a - b);
    if (ys.length) cells.set(`${x},${z}`, ys);
  }
  return (p: THREE.Vector3) => cells.get(`${Math.round(p.x / CELL)},${Math.round(p.z / CELL)}`);
}
/** The box round each shape of a kind, m, built one by one. */
const solids = (thing: typeof hammock) => shapeInMetres(thing.looks.shape).shapes.map((shape: object) => {
  const args = parseKitArgs({ shapes: [shape], round: 0 }); assert.ok(args.success); return new THREE.Box3().setFromObject(buildKit(args.data, { materials: new MaterialLib(), tint: (_k, f) => f })); }) as THREE.Box3[];
/** The page's windows of somebody who lies down at IN and gets up at UP. */
function windows(thing: typeof hammock, up = UP) {
  const b = new V2Bridge({ rulesVersion: 'lying/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>(), us = (s: number) => T0 + Math.round(s * 1e6);
  // where the entry has one stand, looking at the place, and which way one lies
  const slot = (Object.values(thing.slots) as any[])[0], side = thing.points[slot.stand], [sx, , sz] = side.at_mm.map((v: number) => v * 1000), stand = [sx, 0, sz], turn = (mdeg = 0) => { const a = mdeg / 360_000 * Math.PI; return [Math.round(Math.cos(a) * Q), 0, Math.round(Math.sin(a) * Q), 0]; };
  const facing = turn(Math.atan2(slot.at_mm[0] * 1000 - sx, slot.at_mm[2] * 1000 - sz) / Math.PI * 180_000), lying = turn(slot.yaw_mdeg), [px, , pz] = slot.at_mm.map((v: number) => v * 1000);
  const body = (on: boolean, at: number | null) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, rot: facing, ...(on ? { parent: 'w.5', slot: 1, rot: lying } : { parent: 'w.0', pos: at === null ? stand : [px, 0, pz] }) }); // (the world hands a rising body out at its place, and glides it off)
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${thing.kind}@1`, entry: Buffer.from(JSON.stringify(thing)) }, { ...world, id: 'w.5', kind: `${thing.kind}@1`, parent: 'w.0', origin: 'e_thing' }, body(false, null)], removed: [] } } as never);
  const moves = [['souls:sit', IN], ['souls:rise', up]] as const;
  // the world's own way: to the place until the contact of lying down, off it from the contact of getting up
  const samples: [string, string, null, number, number, number, number][] = [], ease = (u: number) => u * u * (3 - 2 * u), way = (k: number) => [Math.round(px + (sx - px) * k), 0, Math.round(pz + (sz - pz) * k)] as const;
  for (let u = .05; u < .5; u += .05) samples.push(['b.7', 'w.0', null, us(IN + u), ...way(1 - ease(u / .5))]);
  for (let u = .05; u <= .6 + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(up + .5 + u), ...way(ease(u / .6))]);
  for (let n = 0; n < 2 * LAST; n++) {
    const here = (s: number) => us(s) >= T0 + n * PART && us(s) < T0 + (n + 1) * PART;
    b.receive({ t: 'part', p: { number: n, from: T0 + n * PART, to: T0 + (n + 1) * PART, removed: [], samples: samples.filter(([, , , t]) => t >= T0 + n * PART && t < T0 + (n + 1) * PART),
      moves: moves.filter(([, s]) => here(s)).map(([name, s]) => ({ body: 'b.7', name, target: 'w.5', run: name, start: us(s), ends: [us(s + .5), us(s + .8)], ...(name === 'souls:rise' ? { land: { at: us(s + 1.1), on: 'w.0', position: stand } } : {}) })),
      nodes: moves.filter(([, s]) => here(s + .5)).map(([name, s]) => body(name === 'souls:sit', us(s + .5))) } } as never);
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  return got;
}
const at = cloth(), inHammock = windows(hammock);
/** The points of the body at each time, every `stride`th. */
async function* frames(got: ReturnType<typeof windows>, look: object, stride: number, from: number, to: number, by: number) {
  const people = new TakePeople([...got.values()][0].take as unknown as Take), humans = (people as unknown as { humans: HumanViews }).humans, template = await kit.template(look), set = humans.setFrame.bind(humans);
  people.setTemplates([template]); humans.setFrame = (s, ...rest) => set(s.map(({ bodyModel: _, ...p }) => p as SampledHuman), ...rest);
  try {
    for (let s = from; s < to; s += by) {
      const tick = (T0 + s * 1e6) / TICK_US, w = [...got.values()].find((x) => x.fromTick <= tick && tick < x.toTick)!; people.setTake(w.take as unknown as Take); people.setWaterHistory([...got.values()].filter((x) => x.fromTick < w.fromTick).map((x) => x.take as unknown as Take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + s);
      const id = [...(humans as unknown as { views: Map<string, unknown> }).views.keys()][0]; const drawn = humans.meshPoints(id, stride); yield { s, points: drawn.map((q) => new THREE.Vector3(...q.p)), parts: drawn.map((q) => q.part), model: (humans as unknown as { views: Map<string, { rig: { model: THREE.Object3D } }> }).views.get(id)!.rig.model };
    }
  } finally { people.dispose(); }
}
for (const [name, look] of Object.entries(LOOKS)) test(`${name}: on the cloth, and through none of it on the way in and out`, async () => {
  let deep = 0, within = 0, all = 0; const over: Record<string, number> = {};
  for await (const { points, parts } of frames(inHammock, look, 1, 5, 5.02, .1)) for (const [i, p] of points.entries()) { if (parts[i] === 'pack') continue; all++; const ys = at(p); if (!ys) continue; within++; deep = Math.max(deep, ys.at(-1)! - p.y); over[parts[i]] = Math.min(over[parts[i]] ?? Infinity, p.y - ys.at(-1)!); }
  let through = 0, when = 0;
  for (const from of [IN - .2, UP - .2]) { let was: number[] = []; for await (const { s, points } of frames(inHammock, look, 3, from, Math.min(from + 2.6, LAST - .6), 1 / 30)) {
    // 1 well over what is drawn there, -1 well under it, 0 beside it; within TOUCH of it (cloth gives under a thigh on its edge) it is on the side it came from
    const side = points.map((p, i) => { const ys = at(p); return !ys ? 0 : p.y >= ys.at(-1)! + TOUCH ? 1 : p.y <= ys[0] - TOUCH ? -1 : was[i] ?? 0; }), gone = points.filter((_, i) => was[i] && side[i] && side[i] !== was[i]), n = gone.length;
    if (process.env.SHOW && n) console.log('  ', name, s.toFixed(2), n, points.length, gone.slice(0, 6).map((p) => `${p.x.toFixed(2)},${p.z.toFixed(2)} y ${p.y.toFixed(3)} cloth ${at(p)!.map((y) => y.toFixed(3))}`).join(' | ')); if (n > through) [through, when] = [n, s]; was = side; } }
  console.log('LYING', name, 'deepest', deep.toFixed(3), 'nearest', Object.entries(over).map(([part, y]) => `${part} ${y.toFixed(3)}`).join(', '), 'points', within, all, 'PASSING', through, 'at', when.toFixed(2));
  assert.ok(within > .8 * all, `${within} of ${all} points are over it`); assert.ok(deep < .01, `${name} is ${(deep * 1000).toFixed(0)} mm inside the cloth`); for (const part of ['torso', 'head']) assert.ok(over[part] < .04, `${name}: the ${part} is ${(over[part] * 1000).toFixed(0)} mm above it`);
  // (a corner of the satchel brushes the edge of the cloth when they stand up beside it and turn)
  assert.ok(through <= (name === 'with a satchel' ? 2 : 0), `${name}: ${through} points pass through at ${when.toFixed(2)} s`);
});
test('whoever has lain down stays as they lie: in a bed as in a hammock', async () => {
  for (const kind of ['bed', 'hammock']) { let was: THREE.Vector3[] = [], most = 0, when = 0;
    for await (const { s, points } of frames(windows(entry(kind)), LOOKS.plain, 7, IN + 2.25, IN + 3.2, .05)) { points.forEach((p, i) => { if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; }
    assert.ok(most < .03, `${kind}: ${(most * 1000).toFixed(0)} mm in 50 ms at ${when.toFixed(2)} s`); }
});
test('on the way in and out of a bed and a hammock nothing jumps and no foot goes into the ground', async () => {
  for (const [kind, look] of [['bed', 'plain'], ['bed', 'with a backpack'], ['hammock', 'tall'], ['hammock', 'with a backpack']] as const) for (const [up, from] of [[UP, IN - .2], [UP, UP + .3], [UP - .6, UP - .3]]) { let was: THREE.Vector3[] = [], most = 0, when = 0, low = 0;
    for await (const { s, points } of frames(windows(entry(kind), up), LOOKS[look], 5, from, Math.min(from + 2.5, LAST - .6), 1 / 30)) { points.forEach((p, i) => { low = Math.min(low, p.y); if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; }
    console.log('WAY', kind, look, 'from', from.toFixed(1), 'most', most.toFixed(3), 'at', when.toFixed(2), 'low', low.toFixed(3));
    assert.ok(most < .28, `${kind}: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s`); assert.ok(low > -.015, `${kind}: ${(-low * 1000).toFixed(0)} mm in the ground`); }
});
// #11303: whoever lies has the pack off. It stands on the ground beside every place of the library one lies in, in none of it
for (const kind of ['bed', 'bunk', 'hammock', 'sleeping_mat']) test(`a backpack stands on the ground beside the ${kind} while its body lies there, and is on their back before and after`, async () => {
  const thing = entry(kind), got = windows(thing), pack = (f: { points: THREE.Vector3[]; parts: string[] }) => f.points.filter((_, i) => f.parts[i] === 'pack'), box = new THREE.Box3();
  for await (const f of frames(got, LOOKS['with a backpack'], 1, 5, 5.02, .1)) { const own = pack(f); assert.ok(own.length > 50, 'the pack is drawn'); box.setFromPoints(own); }
  assert.ok(Math.abs(box.min.y) < .02, `its bottom is ${(box.min.y * 1000).toFixed(0)} mm over the ground`);
  const parts = solids(thing).filter((b) => b.intersectsBox(box)); assert.equal(parts.length, 0, `it stands in ${parts.length} parts of the ${kind}: ${JSON.stringify([box.min, box.max])}`);
  for (const [from, to] of [[IN - .3, IN - .25], [LAST - 1, LAST - .95]]) for await (const f of frames(got, LOOKS['with a backpack'], 1, from, to, .1)) { const own = new THREE.Box3().setFromPoints(pack(f)); assert.ok(own.min.y > .7, `on the back at ${from.toFixed(1)} s, not at ${own.min.y.toFixed(2)} m`); }
});
test('a backpack goes round its body on the way off and on, not through it', async () => {
  for (const kind of ['bed', 'hammock']) for (const from of [IN, UP]) { let most = 0, when = 0; const box = new THREE.Box3(), p = new THREE.Vector3();
    for await (const { s, points, parts, model } of frames(windows(entry(kind)), LOOKS['with a backpack'], 2, from, from + 2.9, 1 / 30)) {
      const bone = packOf(model)!, bind = new THREE.Matrix4().fromArray((bone.userData.rest as PackRest).bind), toRest = bone.matrixWorld.clone().multiply(bind.clone().invert()).invert(), local = points.map((q) => q.clone().applyMatrix4(toRest));
      // the pack without its straps: what of it is behind the back in the bind pose, 2 cm in from its sides
      if (box.isEmpty()) { const back = (bone.userData.rest as PackRest).at[2]; local.forEach((q, i) => { if (parts[i] === 'pack' && q.z < back + .05) box.expandByPoint(q); }); box.expandByScalar(-.02); assert.ok(box.max.y - box.min.y > .2, 'the pack'); }
      const inside = local.filter((q, i) => parts[i] !== 'pack' && box.containsPoint(p.copy(q))).length; if (inside > most) [most, when] = [inside, s];
    }
    assert.equal(most, 0, `${kind}: ${most} points of the body are in the pack at ${when.toFixed(2)} s`); }
});
