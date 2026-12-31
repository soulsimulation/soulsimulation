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
import { LIE_DOWN } from '../../../mars/viewer/app/engine-view/posture-transition.ts';
import { TakePeople } from '../../../mars/viewer/app/engine-view/take-replay.ts';
import type { Take } from '../../../mars/viewer/engine/take/types.ts';
// @ts-expect-error the look gate is plain JS.
import { shapeInMetres } from '../../../tools/entry/look.mjs';
import { buildKit, parseKitArgs } from '../src/gen-mesh/kit.mesh.ts';
import { hangRoles } from '../src/gen-mesh/hanging.ts';
import { MaterialLib } from '../src/gen-mesh/materials.ts';
import { HumanoidKit } from '../src/humanoid/compose.ts';
import { BODIES } from '../src/humanoid/look.ts';
import { V2Bridge } from '../src/v2-engine/bridge.ts';
import { TICK_US } from '../src/v2-engine/takes.ts';
import { RecordedGaitContinuity } from '../../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';

const Q = 2 ** 30, T0 = 1_000_000_000_000, PART = 500_000, rot = [Q, 0, 0, 0], CELL = .02, TOUCH = .01, IN = 2, UP = 9, LAST = 14;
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
/** The page's windows of somebody who lies down at IN and gets up at UP, and walks off (`walks` m/s) as soon as they have landed.
 *  `far`: as a running world had it (27 Dec, Eden's bed, whose stand is 0.68 m from the place): lying down begins 0.99 m from it, and one is set down 1.34 m from it.
 *  `at`: the place of the thing they lie in, its first if not said; `taken`: those somebody else lies in; `beside`: the place whose stand they come to, if another (to one climbed into they come past that stand, and begin 0.23 m before their own, last seen 0.15 s earlier, as a running world had it); `cut`: they give lying down up so long after its start, and the world glides them back in half a second (up a line of holds, for as long as they had climbed), or (`stays`) has them in it all the same; `seldom`: of a climb it says a place every 0.2 s only, as a running world does, from which tick; `told`: only what the world had said by then has come, in parts of 0.1 s, and for a second before they get up it said only that nothing moves, so that the page draws on ahead; `move`: another way into the place than lying down, for one given up. */
function windows(thing: typeof hammock, up = UP, walks = 0, far = false, { at: named, taken = [], beside, off: slides, cut, stays, told, seldom, tall = 1, move = 'souls:lie' }: { move?: string; off?: number; stays?: boolean; told?: number; seldom?: number; tall?: number; at?: string; taken?: string[]; beside?: string; cut?: number } = {}) {
  const b = new V2Bridge({ rulesVersion: 'lying/1' }), got = new Map<number, (typeof b.view.takes.chunks)[number]>(), us = (s: number) => T0 + Math.round(s * 1e6);
  // where the entry has one stand, looking at the place, and which way one lies
  const names = Object.keys(thing.slots), row = (name: string) => names.indexOf(name) + 1, own = named ?? names[0], slot = thing.slots[own] as any, side = thing.points[thing.slots[beside ?? own].stand], [bx, , bz] = side.at_mm.map((v: number) => v * 1000), turn = (mdeg = 0) => { const a = mdeg / 360_000 * Math.PI; return [Math.round(Math.cos(a) * Q), 0, Math.round(Math.sin(a) * Q), 0]; };
  const [px, , pz] = slot.at_mm.map((v: number) => v * 1000), from = (m: number) => { const k = far ? m * 1e6 / Math.hypot(bx - px, bz - pz) : 1; return [Math.round(px + (bx - px) * k), 0, Math.round(pz + (bz - pz) * k)] as const; }, past = beside && slot.holds_mm ? (m: number) => { const o = thing.points[slot.stand].at_mm.map((v: number) => v * 1000), k = .62 - m * 1e6 / Math.hypot(o[0] - bx, o[2] - bz); return [Math.round(bx + (o[0] - bx) * k), 0, Math.round(bz + (o[2] - bz) * k)] as const; } : null, stand = past?.(0) ?? from(.99), land = past?.(-.228) ?? from(1.34), [sx, , sz] = stand, before = past ?? ((m: number) => { const k = m * 1e6 / Math.hypot(sx - px, sz - pz); return [Math.round(sx + (sx - px) * k), 0, Math.round(sz + (sz - pz) * k)] as const; }), lies = far ? 1.1 : .9, lands = slides ?? (far ? 1.43 : .6);
  // a place climbed into (#11367): along its holds, eased on the way up and at 0.7 m/s down; feet and hands take them as the world's record has it
  const holds = (slot.holds_mm ?? []).map((p: number[]) => p.map((v) => v * 1000)) as number[][], n = holds.length, line = [...holds, ...(slot.grips_mm ?? []).map((p: number[]) => p.map((v: number) => v * 1000)), slot.at_mm.map((v: number) => v * 1000)] as number[][], place = line.length - 1;
  const path = (of: number[][]) => { const far = [0]; for (let i = 1; i < of.length; i++) far.push(far[i - 1] + Math.hypot(...of[i].map((v, k) => v - of[i - 1][k]))); return { of, long: far.at(-1)!, far, at: (d: number) => { let i = 1; while (i < of.length - 1 && far[i] < d) i++; const k = Math.min(1, (d - far[i - 1]) / (far[i] - far[i - 1])); return of[i].map((v, a) => Math.round(v + (of[i - 1][a] - v) * (1 - k))) as [number, number, number]; } }; };
  const climbs = n > 0 && { up: path([[...stand], ...holds, line[place]]), down: path([line[place], ...holds.slice().reverse(), [...land]]) }, climbing = climbs ? climbs.up.long * 1.5 / .7e6 : 0;
  // (its hands as `v2/crates/sim/src/slots/holds.rs` has them: each on the highest point in reach that the other does not hold, for as long as it is in reach)
  if (climbs && cut === Infinity) cut = climbing; // (to its very contact)
  const holding = (points: number[][], when: (i: number) => number, up: boolean) => { const legs = ['souls:leg-left', 'souls:leg-right'], hands = ['souls:hand-left', 'souls:hand-right'], out: { at: number; limb: string; hold?: number }[] = [];
    const reaches = (k: number, y: number) => line[k][1] - y >= .6e6 * tall && line[k][1] - y <= 1.4e6 * tall, best = (y: number, other: number | undefined) => { const all = line.slice(0, place).map((_, k) => k).filter((k) => reaches(k, y)).sort((a, b) => line[b][1] - line[a][1]); return all.find((k) => k !== other) ?? all.find((k) => k >= n); };
    const held: (number | undefined)[] = [best(points[0][1], undefined)]; held[1] = best(points[0][1], held[0]) ?? held[0];
    const say = (i: number, limb: string, hold?: number) => out.push({ at: when(i), limb, ...(hold === undefined ? {} : { hold }) }), last = points.length - 1;
    for (const leg of up ? [] : legs) say(0, leg, place); hands.forEach((hand, h) => say(0, hand, held[h]));
    for (let i = 1; i < last; i++) { const y = points[i][1]; say(i, legs[(i - 1) % 2], line.findIndex((p) => p[1] === y));
      if (up) { const low = (held[0] === undefined ? -1 : line[held[0]][1]) <= (held[1] === undefined ? -1 : line[held[1]][1]) ? 0 : 1, to = best(y, held[1 - low]); if (to !== undefined && (held[low] === undefined || line[to][1] > line[held[low]!][1])) say(i, hands[low], held[low] = to); }
      hands.forEach((hand, h) => { if (held[h] !== undefined && reaches(held[h]!, y)) return; const to = best(y, held[1 - h]); if (to !== held[h]) say(i, hand, held[h] = to); }); }
    for (const leg of legs) say(last, leg, up ? place : undefined); hands.forEach((hand, h) => { if (!up || held[h] !== undefined) say(last, hand); });
    return { on: 'w.5', line: line as [number, number, number][], contacts: out }; };
  const facing = turn(Math.atan2(px - sx, pz - sz) / Math.PI * 180_000), lying = turn(slot.yaw_mdeg);
  const body = (on: boolean, at: number | null) => ({ ...world, id: 'b.7', kind: 'souls:body@1', soul: 'soul-7', name: 'Ada', at, rot: facing, ...(on ? { parent: 'w.5', slot: row(own), rot: lying } : { parent: 'w.0', pos: at === null ? before(1.2) : climbs ? line[place] : [px, 0, pz] }) }); // (the world hands a rising body out at its place, and glides it off)
  b.receive({ t: 'snapshot', s: { nodes: [world, { ...world, id: 'w.k', kind: 'souls:kind', defines: `${thing.kind}@1`, entry: Buffer.from(JSON.stringify(thing)) }, { ...world, id: 'w.5', kind: `${thing.kind}@1`, parent: 'w.0', origin: 'e_thing' }, body(false, null), ...taken.map((name, i) => ({ ...world, id: `b.${8 + i}`, kind: 'souls:body@1', soul: `soul-${8 + i}`, name: 'Bo', at: T0, rot: lying, parent: 'w.5', slot: row(name) }))], removed: [] } } as never);
  // as the world records them (v2/crates/replica/fixtures/moves): when each begins, how long to its contact and to its end; a rise again at its contact, with where it lands
  const moves = [[move, IN, climbs ? climbing : lies, (climbs ? climbing : lies) + .6], ['souls:rise', up, .5, .8]].slice(0, cut ? 1 : 2) as [string, number, number, number][];
  // the world's own way: to the place until the contact of lying down, off it from the contact of getting up
  const samples: [string, string, null, number, number, number, number][] = [], ease = (u: number) => u * u * (3 - 2 * u), way = (k: number, to: readonly number[] = land) => [Math.round(px + (to[0] - px) * k), 0, Math.round(pz + (to[2] - pz) * k)] as const;
  for (let u = 0; u <= 1 + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN - (past ? 1.15 : 1.5) + u), ...before(past ? .21 + 1.4 * (1 - u) : 1.2 * (1 - u))]); // they walk up to it
  const eased = (d: number) => { let lo = 0, hi = 1; for (let i = 0; i < 30; i++) { const m = (lo + hi) / 2; if (ease(m) < d) lo = m; else hi = m; } return hi; }, off = up + .5;
  const climbedBy = climbs && { up: holding(climbs.up.of, (i) => us(IN + climbing * eased(climbs.up.far[i] / climbs.up.long)), true), down: holding(climbs.down.of, (i) => us(off + climbs.down.far[i] / .7e6), false) };
  if (climbs) { for (let u = .05; u < (cut ?? climbing) - 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN + u), ...climbs.up.at(ease(u / climbing) * climbs.up.long)]); if (!cut) samples.push(['b.7', 'w.0', null, us(IN + climbing), ...climbs.up.at(climbs.up.long)]); if (cut) for (let u = 0; u <= cut + .05; u += .05) samples.push(['b.7', 'w.0', null, us(IN + cut + u), ...climbs.up.at(ease(cut / climbing) * (1 - ease(Math.min(1, u / cut))) * climbs.up.long)]); else for (let u = .05; u <= climbs.down.long / .7e6 + .05; u += .05) samples.push(['b.7', 'w.0', null, us(off + u), ...climbs.down.at(u * .7e6)]); }
  else for (let u = .05; u < (cut ?? lies) - 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN + u), ...way(1 - ease(u / lies), stand)]);
  if (cut && !climbs && !stays) for (let u = 0; u <= .5 + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(IN + cut + u), ...way(1 - ease(cut / lies) * (1 - ease(Math.min(1, u / .5))), stand)]);
  else if (!climbs) for (let u = .05; u <= lands + 1e-6; u += .05) samples.push(['b.7', 'w.0', null, us(up + .5 + u), ...way(ease(u / lands))]);
  if (climbs && seldom !== undefined) { const some = samples.filter(([, , , t], i) => t < us(IN) || i === samples.length - 1 || (Math.round((t - T0) / TICK_US) + seldom) % 4 === 0); samples.splice(0, Infinity, ...some); }
  if (walks) for (let u = .05; u < 1.8; u += .05) { const k = 1 + walks * u * 1e6 / Math.hypot(land[0] - px, land[2] - pz); samples.push(['b.7', 'w.0', null, us(up + .5 + lands + u), ...way(k)]); }
  const part = told === undefined ? PART : PART / 5, clock = performance.now, t0 = clock.call(performance); let now = 0; if (told !== undefined) performance.now = () => t0 + now;
  try {
  for (let n = 0, sent = 0; n * part < (told ?? LAST) * 1e6 - 1; n++) {
    const here = (s: number) => us(s) >= T0 + n * part && us(s) < T0 + (n + 1) * part;
    now = (n + 1) * part / 1000; const to = T0 + (n + 1) * part;
    if (told !== undefined && to > us(up - 1) && to <= us(up)) { b.receive({ t: 'pointer', p: { newest: null, newestTo: us(up - 1), period: part, anchorWorld: to, anchorWallMs: 0, quietUntil: to, stands: true } } as never); b.goOn(); continue; }
    b.receive({ t: 'part', p: { number: sent++, from: T0 + n * part, to: T0 + (n + 1) * part, removed: [], samples: samples.filter(([, , , t]) => t >= T0 + n * part && t < T0 + (n + 1) * part),
      moves: cut ? [IN, IN + cut].filter(here).map((said) => ({ body: 'b.7', name: move, target: 'w.5', start: us(IN), ends: [us(IN + (climbs ? climbing : lies)), us(IN + (climbs ? climbing : lies) + .6)], ...(climbedBy ? { holds: climbedBy.up } : {}), run: 'r.1', ...(said > IN ? { ended: { at: us(IN + cut), how: 'cancelled' } } : {}) })) : moves.flatMap(([name, s, contact, end]) => [s, ...(name === 'souls:rise' ? [s + contact] : [])].filter(here).map((said) => ({ body: 'b.7', name, target: 'w.5', start: us(s), ends: [us(s + contact), us(s + end)], ...(climbedBy && (name === move || said > s) ? { holds: name === move ? climbedBy.up : climbedBy.down } : {}), ...(said > s ? { land: { at: us(s + contact + (climbs ? climbs.down.long / .7e6 : lands)), on: 'w.0', position: land } } : { run: 'r.1' }) }))),
      nodes: stays ? here(IN + cut!) ? [body(true, us(IN + cut!))] : [] : cut ? [] : moves.filter(([name, s, contact]) => here(s + contact + (climbs && name === move ? .05 : 0))).map(([name, s, contact]) => body(name === move, us(s + contact) + (climbs && name === move ? TICK_US : 0))) } } as never); // (the world hands them a place they climbed into a tick after the contact)
    for (const c of b.view.takes.chunks) got.set(c.fromTick, c);
  }
  } finally { performance.now = clock; }
  return got;
}
let edge: SampledHuman['layGlide']; // the way over an edge that the body last drawn is on
const at = cloth(), inHammock = windows(hammock);
/** The points of the body at each time, every `stride`th. */
async function* frames(got: ReturnType<typeof windows>, look: object, stride: number, from: number, to: number, by: number) {
  const people = new TakePeople([...got.values()][0].take as unknown as Take), humans = (people as unknown as { humans: HumanViews }).humans, template = await kit.template(look), set = humans.setFrame.bind(humans), all = [...got.values()], gait = new RecordedGaitContinuity();
  people.setTemplates([template]); humans.setFrame = (s, ...rest) => set(s.filter((p) => p.id.includes('b_7')).map(({ bodyModel: _, ...p }) => (edge = p.layGlide, p as SampledHuman)), ...rest);
  try {
    for (let s = from; s < to; s += by) {
      const tick = (T0 + s * 1e6) / TICK_US, w = all.find((x) => x.fromTick <= tick && tick < x.toTick)!; people.setTake(w.take as unknown as Take, gait.offsets(all as never, w as never)); people.setWaterHistory(all.filter((x) => x.fromTick < w.fromTick).map((x) => x.take as unknown as Take)); people.show((tick - w.fromTick) * TICK_US / 1e6, T0 / 1e6 + s);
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
  for (const [kind, look] of [['bed', 'plain'], ['bed', 'with a backpack'], ['hammock', 'tall'], ['hammock', 'with a backpack']] as const) for (const far of [false, true]) for (const [up, from] of [[UP, IN - .2], [UP, UP + .3], [UP - .6, UP - .3]]) { let was: THREE.Vector3[] = [], most = 0, when = 0, low = 0;
    for await (const { s, points } of frames(windows(entry(kind), up, 0, far), LOOKS[look], 5, from, Math.min(from + 2.5, LAST - .6), 1 / 30)) { points.forEach((p, i) => { low = Math.min(low, p.y); if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; }
    console.log('WAY', kind, look, far ? 'far' : 'near', 'from', from.toFixed(1), 'most', most.toFixed(3), 'at', when.toFixed(2), 'low', low.toFixed(3));
    assert.ok(most < .28, `${kind}: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s`); assert.ok(low > -.015, `${kind}: ${(-low * 1000).toFixed(0)} mm in the ground`); }
});
test('into bed, and sent off out of it: over its edge, through none of it, and nothing jumps', async () => {
  const bed = entry('bed'), args = parseKitArgs({ shapes: shapeInMetres(bed.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const obj = buildKit(args.data, { materials: new MaterialLib(), tint: (_k, f) => f }), ray = new THREE.Raycaster(), tops = new Map<string, number>(); obj.updateMatrixWorld(true);
  const top = (p: THREE.Vector3) => { const [x, z] = [p.x, p.z].map((c) => Math.round(c / CELL)), k = `${x},${z}`; if (!tops.has(k)) { ray.set(new THREE.Vector3(x * CELL + 1e-4, 3, z * CELL + 1e-4), new THREE.Vector3(0, -1, 0)); tops.set(k, ray.intersectObject(obj, true)[0]?.point.y ?? -1); } return tops.get(k)!; };
  for (const look of ['plain', 'small', 'tall'] as const) for (const out of [false, true]) for (const [way, from, to] of [['in', IN - .2, IN + 2.4], ['out', UP - .1, LAST - .6]] as const) { let was: THREE.Vector3[] = [], most = 0, when = 0, inside = 0, at = 0, far = 0;
    for await (const { s, points } of frames(windows(bed, UP, 1.3, out), LOOKS[look], 5, from, to, 1 / 30)) {
      const n = points.filter((p) => p.y < top(p) - .05).length / points.length; if (n > inside) [inside, at] = [n, s]; far = Math.max(far, -points[0].x);
      points.forEach((p, i) => { if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; }
    const say = `${look}, ${way}, ${out ? 'far' : 'near'}: ${(inside * 100).toFixed(1)} % of the body in the bed at ${at.toFixed(2)} s, ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s, ${far.toFixed(1)} m away`; console.log('OFF', say);
    assert.ok(inside < (way === 'in' ? .05 : .02), say); assert.ok(most < .28, say); assert.ok(way === 'in' || far > 2, say); }
});
/** The most any point of the body goes in one picture of 33 ms, m, when, how high its middle is, picture by picture, and the places it goes to or leaves over an edge, mm. */
async function steps(got: ReturnType<typeof windows>, from: number, to: number, look = LOOKS.plain) {
  let was: THREE.Vector3[] = [], most = 0, when = 0; const height: number[] = [], into = new Set<string>();
  for await (const { s, points } of frames(got, look, 5, from, to, 1 / 30)) { if (edge) into.add([edge.place.p[0], edge.place.p[1] + edge.up, edge.place.p[2]].map((v) => Math.round(v * 1000)).join()); points.forEach((p, i) => { if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; height.push(points.reduce((sum, p) => sum + p.y, 0) / points.length); }
  return { most, when, height, into: [...into] };
}
test('a place climbed into: they get in from the top hold and out onto it, small or tall, also over somebody in the lower one', async () => {
  for (const seldom of [undefined, 0, 1, 2, 3]) for (const [name, taken, beside] of [['small', []], ['plain', ['lower']], ['tall', ['lower']], /* they came past the free one below */ ['plain', [], 'lower']] as [string, string[], string?][]) { const look = LOOKS[name], got = windows(entry('bunk'), UP, 0, false, { at: 'upper', taken, beside, seldom, tall: (look as { height: number }).height / 1.75 }), place = entry('bunk').slots.upper.at_mm;
    for (const [way, from, to] of [['in', IN - .2, IN + 6], ['out', UP - .1, LAST - .8]] as const) { const { most, when, height, into } = await steps(got, from, to, look), top = way === 'in' ? height.slice(Math.round(2.6 * 30)) : height.slice(0, 30), say = `${name}, taken ${taken}, beside ${beside ?? 'upper'}, ${way}: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s, lowest ${Math.min(...top).toFixed(2)}`; if (process.env.SHOW) console.log('PLACE', say, height.filter((_, i) => i % 8 === 0).map((y) => y.toFixed(2)).join(' '));
      assert.deepEqual(into, [place.join()], say); assert.ok(most < (way === 'in' ? .47 : .38), say); /* (a hand or an elbow, as it reaches for its first hold or changes holds; it was 1 to 2 m, the whole body) */ assert.ok(Math.min(...top) > place[1] / 1000, `${say}: through what they lie on`); } }
});
test('a climb into a place given up at any moment: back down by the holds they came by', async () => {
  for (const seldom of [0, 1, 2, 3]) for (const cut of [.25, .5, .75, 1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 2.75, 2.85, 2.9, 3.25, 3.6, 4.2, 4.23, Infinity]) { const { most, when } = await steps(windows(entry('bunk'), UP, 0, false, { at: 'upper', cut, seldom, tall: 1.7 / 1.75 }), IN - .2, IN + 2 * Math.min(cut, 4.4) + .5), say = `given up after ${cut === Infinity ? 'all of its' : cut} s: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s`; if (process.env.SHOW) console.log('CUT', seldom, say); assert.ok(most < (cut === 3.25 ? .4 : .38), say); /* (3.25: an arm, as they come back out onto the top hold) */ }
});
test('#11400: up a stepladder to stand on it, given up on the way: the same', async () => {
  const ladder = JSON.parse(readFileSync(new URL('../../../content/kinds/carpentry/ladder.json', import.meta.url), 'utf8'));
  for (const seldom of [0, 2]) for (const cut of [.25, .5, .75, 1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 2.75]) { const { most, when, height } = await steps(windows(ladder, UP, 0, false, { at: 'top', cut, seldom, move: 'souls:stand', tall: 1.7 / 1.75 }), IN - .2, IN + 2 * cut + .5), say = `given up after ${cut} s: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s, highest ${Math.max(...height).toFixed(2)}`; if (process.env.SHOW) console.log('LADDER', seldom, say); assert.ok(most < .38, say); }
});
test('getting out of a place climbed into, before the world has said by which holds: the same way as after', async () => {
  // it says so at the contact, half a second after the start; after a still time the page draws the start before that
  for (const [name, tall] of [['small', 1.5], ['plain', 1.7], ['tall', 2]] as const) for (const [up, told] of [[8.8, 8.9], [8.8, 9.3], [8.9, 9], [8.9, 9.8]]) {
    const at = { at: 'upper', tall: tall / 1.75 }, early = windows(entry('bunk'), up, 0, false, { ...at, told }), whole = windows(entry('bunk'), up, 0, false, at), ends = ([...early.values()].at(-1)!.toTick * TICK_US - T0) / 1e6;
    const drawn = async (got: typeof early) => { const all: THREE.Vector3[][] = []; for await (const { points } of frames(got, LOOKS[name], 5, up - .1, ends - .01, 1 / 30)) all.push(points); return all; };
    const [was, is] = [await drawn(early), await drawn(whole)], off = Math.max(...was.flatMap((points, i) => i / 30 - .1 > .48 ? [0] : points.map((p, k) => p.distanceTo(is[i][k])))), low = Math.min(...was.map((points) => points.reduce((sum, p) => sum + p.y, 0) / points.length));
    const say = `${name}, up ${up}, told ${told}, drawn to ${ends}: ${(off * 1000).toFixed(0)} mm beside it, lowest ${low.toFixed(2)}`; if (process.env.SHOW) console.log('EARLY', say);
    assert.ok(off < .02, say); assert.ok(low > 1.43, `${say}: through what they lie on`); }
});
test('they go to the place the world gives them: the free one, whose stand is nearest', async () => {
  for (const [kind, at, taken, beside] of [['bunk', 'lower', []], ['bunk', 'lower', [], 'upper'], ['bed', 'right', []], ['bed', 'right', ['left']], ['bed', 'right', ['left'], 'left']] as [string, string, string[], string?][]) { const got = windows(entry(kind), UP, 0, false, { at, taken, beside });
    for (const [way, from, to] of [['in', IN - .2, IN + 2.6], ['out', UP - .1, LAST - .8]] as const) { const { most, when, height, into } = await steps(got, from, to), place = entry(kind).slots[at].at_mm, say = `${kind}, ${at}, taken ${taken}, beside ${beside ?? at}, ${way}: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s`;
      // one on the far side is no way into the one before it (a bunk has both on one side)
      assert.deepEqual(into, !beside || kind === 'bunk' ? [place.join()] : [], say); if (into.length) assert.ok(most < .28, say); else if (way === 'in') assert.ok(Math.min(...height.slice(0, 27)) > .9, `${say}: down before the world has them in it`); } }
});
test('lying down given up on the way: they come back the way they went', async () => {
  for (const kind of ['bed', 'hammock']) for (const far of [false, true]) for (const cut of [.2, .4, .6, .8, far ? 1.1 : .9]) { const { most, when } = await steps(windows(entry(kind), UP, 0, far, { cut }), IN - .2, IN + 3), say = `${kind}, ${far ? 'far' : 'near'}, given up after ${cut} s: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s`; assert.ok(most < .28, say); }
});
test('a record that ends at the contact itself: back out if the world refused them, lying there if it has them in it', async () => {
  for (const kind of ['bed', 'hammock']) { const { most, when, height } = await steps(windows(entry(kind), UP, 0, false, { cut: .9, stays: true }), IN - .2, IN + 4), say = `${kind}: ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s`; assert.ok(most < .28, say); assert.ok(height.at(-1)! > .4 && height.at(-1)! < 1, `${say}: ${height.at(-1)}`); }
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
      const inside = local.filter((q, i) => !['pack', 'hand', 'arm'].includes(parts[i]) && box.containsPoint(p.copy(q))).length; /* (the arm that has it by its top) */ if (inside > most) [most, when] = [inside, s];
    }
    assert.equal(most, 0, `${kind}: ${most} points of the body are in the pack at ${when.toFixed(2)} s`); }
});
test('a backpack goes round what its body lies in, on the way off and on: through none of it, and it never jumps', async () => {
  // (`walks`: off at once, m/s, as in a running world; `cut`: lying down given up after so long)
  for (const [kind, at, far, walks = 0, cut] of [['bed', '', false], ['bed', '', true], ['bed', '', false, 1.3], ['bed', '', false, 0, .5], ['hammock', '', false], ['hammock', '', true], ['hammock', '', false, 0, .5], ['sleeping_mat', '', false], ['sleeping_mat', '', false, 1.3], ['bunk', 'lower', false], ['bunk', 'lower', false, 1.3], ['bunk', 'lower', false, 0, .5], ['bunk', 'upper', false], ['bunk', 'upper', false, 1.3]] as [string, string, boolean, number?, number?][]) {
    const thing = entry(kind), solid = solids(thing), got = windows(thing, UP, walks, far, { ...(at ? { at } : {}), cut }); let was: THREE.Vector3[] = [], most = 0, when = 0, inside = 0, there = 0, stood = false, off = 0, on = 0, over = 0, overAt = 0, away = 0, awayAt = 0, near = Infinity, nearAt = 0; const all = solid.reduce((a, b) => a.union(b), new THREE.Box3());
    for await (const { s, points, parts, model } of frames(got, LOOKS['with a backpack'], 2, IN - .2, cut ? IN + 4 : LAST - .6, 1 / 30)) {
      const own = points.filter((_, i) => parts[i] === 'pack'); off = packOf(model)!.userData.off as number; stood ||= off === 1; if (off) on = s;
      own.forEach((p, i) => { if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = own;
      // how far the pack's middle is over what they lie in, from its nearest edge; how far from their own middle; and how near a hand comes to it on the way on
      const mid = (of: THREE.Vector3[]) => of.reduce((a, q) => a.add(q), new THREE.Vector3()).divideScalar(of.length), m = mid(own), body = mid(points.filter((_, i) => parts[i] === 'torso'));
      if (off) { const d = Math.min(m.x - all.min.x, all.max.x - m.x, m.z - all.min.z, all.max.z - m.z), a = Math.hypot(m.x - body.x, m.z - body.z); if (d > over) [over, overAt] = [d, s]; if (off < 1 && a > away) [away, awayAt] = [a, s]; }
      if (off && s > UP) { const top = Math.max(...own.map((q) => q.y)), h = Math.min(...points.filter((_, i) => parts[i] === 'hand').map((q) => Math.min(...own.filter((o) => o.y > top - .06).map((o) => o.distanceTo(q))))); if (h < near) [near, nearAt] = [h, s]; }
      const n = off ? own.filter((p) => solid.some((b) => b.containsPoint(p))).length : 0; if (n > inside) [inside, there] = [n, s]; }
    const say = `${kind} ${at}${far ? ', far' : ''}${walks ? ', walks off' : ''}${cut ? ', given up' : ''}: on their back ${(on - (cut ? IN + cut : UP)).toFixed(2)} s after getting up, ${(most * 1000).toFixed(0)} mm in one picture of 33 ms at ${when.toFixed(2)} s, ${inside} points of it in the ${kind} at ${there.toFixed(2)} s; ${(over * 100).toFixed(0)} cm over it at ${overAt.toFixed(2)} s, ${(away * 100).toFixed(0)} cm from them at ${awayAt.toFixed(2)} s, a hand ${(near * 100).toFixed(0)} cm from its top at ${nearAt.toFixed(2)} s`; if (process.env.SHOW) console.log('ROUND', say);
    assert.equal(stood, !cut, say); assert.ok(most < .25, say); assert.equal(inside, 0, say); if (at !== 'upper') assert.ok(!off && on < (cut ? IN + cut : UP) + 2.1, `${say}: not on their back again`);
    // within an arm's reach of them all the way, with a hand on it, and never over what they lie in (they stand on a mat as they take it off, and are moved off it lying)
    if (!cut) assert.ok(near < .03, say); if (kind !== 'sleeping_mat') assert.ok(over < .03 && away < .95, say); }
  // somebody seen for the first time as they lie there: nobody saw where they got in; it goes on from where they get up all the same
  let away = 0; for await (const { points, parts, model } of frames(windows(entry('bed')), LOOKS['with a backpack'], 2, UP - .3, UP + 2.2, 1 / 30)) {
    const off = packOf(model)!.userData.off as number, mid = (n: string) => { const own = points.filter((_, i) => parts[i] === n); return own.reduce((a, q) => a.add(q), new THREE.Vector3()).divideScalar(own.length).setY(0); }; if (off > 0 && off < 1) away = Math.max(away, mid('pack').distanceTo(mid('torso'))); }
  assert.ok(away > 0 && away < .95, `${(away * 100).toFixed(0)} cm from them`);
});
test('a backpack taken off goes in their hand: it does not hang in the air by itself', async () => {
  for (const [kind, at, most] of [['bed', '', .12], ['bunk', 'lower', .22], ['hammock', '', .28]] as [string, string, number][]) { let free = 0;
    for await (const { points, parts, model } of frames(windows(entry(kind), UP, 0, false, at ? { at } : {}), LOOKS['with a backpack'], 1, IN - .2, IN + 2.5, 1 / 30)) {
      const off = packOf(model)!.userData.off as number; if (!off || off >= 1) continue;
      const own = points.filter((_, i) => parts[i] === 'pack'), dist = (n: string) => Math.min(...points.filter((_, i) => parts[i] === n).map((q) => Math.min(...own.filter((_, k) => k % 3 === 0).map((o) => o.distanceTo(q)))));
      if (dist('hand') > .06 && dist('torso') > .06 && Math.min(...own.map((q) => q.y)) > .06) free += 1 / 30; }
    assert.ok(free < most, `${kind} ${at}: ${free.toFixed(2)} s with no hand on it`); }
});
test('#11395: whoever lies on a mat lies on it with their legs too, and stays as they lie', async () => {
  const mat = entry('sleeping_mat'), args = parseKitArgs({ shapes: shapeInMetres(mat.looks.shape).shapes, round: 0 }); assert.ok(args.success);
  const obj = buildKit(args.data, { materials: new MaterialLib(), tint: (_k, f) => f }), ray = new THREE.Raycaster(); obj.updateMatrixWorld(true);
  const over = (p: THREE.Vector3) => { ray.set(new THREE.Vector3(p.x, 3, p.z), new THREE.Vector3(0, -1, 0)); const hit = ray.intersectObject(obj, true)[0]; return hit ? p.y - hit.point.y : Infinity; };
  for (const name of ['plain', 'small', 'tall'] as const) {
    const least: Record<string, number> = {}; for await (const { points, parts } of frames(windows(mat), LOOKS[name], 1, 7, 7.02, .1)) points.forEach((p, i) => { least[parts[i]] = Math.min(least[parts[i]] ?? Infinity, over(p)); });
    console.log('MAT', name, Object.entries(least).map(([part, y]) => `${part} ${(y * 1000).toFixed(0)} mm`).join(', '));
    for (const part of ['torso', 'leg']) assert.ok(least[part] > 0 && least[part] < .03, `${name}: the ${part} is ${(least[part] * 1000).toFixed(0)} mm over it`);
    let was: THREE.Vector3[] = [], most = 0, when = 0; for await (const { s, points } of frames(windows(mat), LOOKS[name], 7, IN + LIE_DOWN + 1.35, IN + 5.5, .05)) { points.forEach((p, i) => { if (was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; }
    assert.ok(most < .03, `${name}: ${(most * 1000).toFixed(0)} mm in 50 ms at ${when.toFixed(2)} s`);
  }
});
const sitter = (look: object) => ({ hair: 'short', bag: 'none', bottom: 'slacks', ...look }), SITTERS: [string, string, object][] = [['chair', 'a heavy woman', sitter({ ...BODIES.heavy, frame: 'fem', height: 1.7 })], ['chair', 'a tall man', sitter({ ...BODIES.average, frame: 'masc', height: 2 })], ['sofa', 'a man', sitter({ ...BODIES.average, frame: 'masc', height: 1.75 })], ['stool', 'a small woman', sitter({ ...BODIES.slim, frame: 'fem', height: 1.5 })]];
test('#11429: whoever has got up stays up: at the end of it they go over into standing, however long they slide off the mat', async () => {
  for (const kind of ['sleeping_mat', 'bed']) for (const off of [.6, 1.2, 1.4, 1.6]) {
    let was: THREE.Vector3[] | undefined; const got = windows(entry(kind), UP, 0, false, { off });
    for await (const { s, points, parts } of frames(got, LOOKS.plain, 5, UP + 1.55, UP + 3.5, 1 / 60)) {
      const [most, part] = points.reduce<[number, string]>((m, p, i) => { const d = was ? p.distanceTo(was[i]) : 0; return d > m[0] ? [d, parts[i]] : m; }, [0, '']); was = points;
      assert.ok(most < .1, `${kind}, ${off} s off it: ${part} goes ${(most * 100).toFixed(0)} cm in one picture, ${(s - UP).toFixed(2)} s after they began to get up`);
    }
  }
});
for (const [what, from, to, limit, rates] of [['sitting still the hands lie still', IN + 2.5, UP - .1, .003, [60]], ['as one starts to get up the hands go with it, without a jump', UP - .1, UP + .1, .01, [60, 30]]] as const) test(`#11395: ${what}`, async () => {
  for (const [seat, who, look] of SITTERS) { const thing = JSON.parse(readFileSync(new URL(`../../../content/kinds/seating/${seat}.json`, import.meta.url), 'utf8')), got = windows(thing, UP, 0, false, { move: 'souls:sit' });
    for (const rate of rates) { let was: THREE.Vector3[] = [], most = 0, when = 0; for await (const { s, points, parts } of frames(got, look, 5, from, to, 1 / rate)) { points.forEach((p, i) => { if (parts[i] === 'hand' && was[i] && p.distanceTo(was[i]) > most) [most, when] = [p.distanceTo(was[i]), s]; }); was = points; }
      const say = `${who} on a ${seat}: ${(most * 1000).toFixed(1)} mm in one picture of 1/${rate} s at ${when.toFixed(2)} s`; console.log('HANDS', say); assert.ok(was.length > 0 && most < limit, say); } }
});
